//! Shared helpers for the pipeline fault-injection tests.
//!
//! The helpers build providers that return the baseline source's AST JSON with
//! one mutation, and assert the stage, code, disposition, basis, and span of
//! the rejection the pipeline returns.

use serde_json::Value as Json;

use crate::{
    frontend::{
        diagnostic::{Disposition, ReasonCode, Rejection, Stage},
        regorus::{AstProvider, FrontendFault, Pinned},
        span::SpanBasis,
        tenant_write::{Admitted, admit_with},
    },
    source::PolicySource,
};

/// The admitted baseline source, embedded so the tests need no filesystem.
pub(super) const BASELINE: &str = include_str!("../../../../examples/tenant-write/policy.rego");

/// Ingest `text`, which the tests expect to satisfy ingestion bounds.
pub(super) fn ingest(text: &str) -> PolicySource {
    match PolicySource::from_bytes(text.as_bytes().to_vec()) {
        Ok(source) => source,
        Err(error) => panic!("the test source must ingest: {error}"),
    }
}

/// The baseline source as an ingested policy source.
pub(super) fn baseline_source() -> PolicySource { ingest(BASELINE) }

/// A provider that refuses every source with one injected frontend fault.
pub(super) struct Refusing {
    /// The fault the provider returns for every source.
    pub(super) fault: FrontendFault,
}

impl AstProvider for Refusing {
    fn ast_json(&self, _source: &PolicySource) -> Result<String, FrontendFault> { Err(self.fault) }
}

/// A provider that returns one fixed AST JSON string for every source.
pub(super) struct Fixed {
    /// The AST JSON the provider returns.
    pub(super) json: String,
}

impl AstProvider for Fixed {
    fn ast_json(&self, _source: &PolicySource) -> Result<String, FrontendFault> {
        Ok(self.json.clone())
    }
}

/// The baseline source's AST JSON from the pinned provider.
pub(super) fn baseline_ast() -> String {
    match Pinned.ast_json(&baseline_source()) {
        Ok(json) => json,
        Err(fault) => panic!("the baseline must serialize: {fault:?}"),
    }
}

/// Parse `text` as JSON, or fail the test.
pub(super) fn json_of(text: &str) -> Json {
    match serde_json::from_str(text) {
        Ok(value) => value,
        Err(error) => panic!("the AST JSON must parse: {error}"),
    }
}

/// Serialize `root`, or fail the test.
pub(super) fn serialized(root: &Json) -> String {
    match serde_json::to_string(root) {
        Ok(text) => text,
        Err(error) => panic!("the mutated AST must serialize: {error}"),
    }
}

/// Mutate the baseline AST JSON and serialize it.
pub(super) fn mutated(change: impl FnOnce(&mut Json)) -> String {
    let mut root = json_of(&baseline_ast());
    change(&mut root);
    serialized(&root)
}

/// A mutable node at `pointer` in the baseline AST.
pub(super) fn at<'a>(root: &'a mut Json, pointer: &str) -> &'a mut Json {
    let Some(value) = root.pointer_mut(pointer) else {
        panic!("the baseline AST lacks {pointer}");
    };
    value
}

/// Rename the single tag key of `value` from `from` to `to`.
pub(super) fn rename_tag(value: &mut Json, from: &str, to: &str) {
    let map = value.as_object_mut().expect("the value must be an object");
    let payload = map.remove(from).expect("the tag must be present");
    map.insert(to.to_owned(), payload);
}

/// The disposition the test expects for `stage`, stated independently.
pub(super) const fn disposition(stage: Stage) -> Disposition {
    match stage {
        Stage::Parse => Disposition::InvalidInput,
        Stage::Serialize | Stage::Decode | Stage::Internal => Disposition::ToolError,
        Stage::Profile | Stage::Recognizer => Disposition::Unsupported,
    }
}

/// Require `json` to be rejected with `code` on the expected basis.
pub(super) fn expect_code(json: String, code: ReasonCode, basis: SpanBasis) {
    let provider = Fixed { json };
    match admit_with(&provider, &baseline_source()) {
        Ok(admitted) => panic!("the pipeline must reject {code:?}, admitted {admitted:?}"),
        Err(rejection) => {
            assert_eq!(rejection.code(), code, "the rejection code");
            assert_eq!(
                rejection.stage(),
                code.stage(),
                "the stage follows the code"
            );
            assert_eq!(
                rejection.disposition(),
                disposition(code.stage()),
                "the disposition follows the stage"
            );
            assert_eq!(rejection.basis(), basis, "the span basis");
            let source = baseline_source();
            let span = rejection.span();
            assert!(span.start() <= span.end(), "the span is ordered");
            assert!(
                usize::try_from(span.end()).is_ok_and(|end| end <= source.as_str().len()),
                "the span lies inside the source"
            );
        }
    }
}

/// Patch the AST JSON's echoed source to `source` and return a fixed provider.
pub(super) fn patched_provider(ast_json: &str, source: &str) -> Fixed {
    let mut root = json_of(ast_json);
    *at(&mut root, "/0/source/contents") = Json::from(source);
    Fixed {
        json: serialized(&root),
    }
}

/// Admit `source` with the baseline AST JSON whose echo claims `source`.
pub(super) fn admit_baseline_ast_for(source: &str) -> Result<Admitted, Rejection> {
    let provider = patched_provider(&baseline_ast(), source);
    admit_with(&provider, &ingest(source))
}
