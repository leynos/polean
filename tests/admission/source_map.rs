//! The source-map observation of the admitted baseline and its spacing variant.
//!
//! The source map is a sidecar: it aligns with the policy's rules and atoms by
//! position and carries no source text. This test snapshots the baseline's map
//! so that a change in the derivation is reviewed.

use polean::{
    frontend::{
        span::ByteSpan,
        tenant_write::{Admitted, RuleMap, SourceMap, admit},
    },
    source::PolicySource,
};

/// The baseline source, read through the corpus.
fn baseline() -> String {
    match crate::corpus::read_text("examples/tenant-write/policy.rego") {
        Ok(source) => source,
        Err(error) => panic!("{error}"),
    }
}

/// Admit `source` through production admission.
fn admitted(source: &str) -> Admitted {
    let ingested = match PolicySource::from_bytes(source.as_bytes().to_vec()) {
        Ok(ingested) => ingested,
        Err(error) => panic!("the source must ingest: {error}"),
    };
    match admit(&ingested) {
        Ok(admitted) => admitted,
        Err(rejection) => panic!("the source must be admitted: {rejection}"),
    }
}

/// Render `span` as a reviewable pair.
fn pair(span: ByteSpan) -> (u32, u32) { (span.start(), span.end()) }

/// Render one rule entry of the map.
fn rule_text(rule: &RuleMap) -> String {
    let atoms: Vec<(u32, u32)> = rule.atoms().iter().copied().map(pair).collect();
    format!("rule {:?} atoms {:?}", pair(rule.span()), atoms)
}

/// Render the whole source map as one reviewable block.
fn describe(map: &SourceMap) -> String {
    let mut lines = vec![
        format!("package {:?}", pair(map.package())),
        format!("import {:?}", pair(map.import())),
        format!("default {:?}", pair(map.default_rule())),
    ];
    for rule in map.rules() {
        lines.push(rule_text(rule));
    }
    lines.join("\n")
}

#[test]
fn the_baseline_source_map_is_snapshotted() {
    let admitted = admitted(&baseline());
    let rendered = describe(admitted.source_map());
    insta::with_settings!(
        {prepend_module_to_snapshot => false, snapshot_path => "snapshots"},
        {
            insta::assert_snapshot!("admission__source_map__baseline", rendered);
        }
    );
}

#[test]
fn spacing_moves_the_spans_without_changing_the_policy() {
    let base = baseline();
    let spaced = base.replacen(
        "import rego.v1\n",
        "\n# a spacing comment\nimport rego.v1\n\n\n",
        1,
    );
    let left = admitted(&base);
    let right = admitted(&spaced);
    assert_eq!(left.policy(), right.policy(), "spacing keeps the policy");
    assert_eq!(
        left.policy().to_canonical_bytes().as_bytes(),
        right.policy().to_canonical_bytes().as_bytes(),
        "spacing keeps the canonical bytes"
    );
    assert_ne!(
        left.source_map(),
        right.source_map(),
        "spacing moves the source map"
    );
}
