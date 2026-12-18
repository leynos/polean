//! The closed diagnostic vocabulary of `polean.tenant-write.v0` admission.
//!
//! A refusal is a [`ReasonCode`], the [`Stage`] that refused, a [`ByteSpan`],
//! and the [`SpanBasis`] that says what the span rests on. The message is a
//! static string chosen by the code, so no diagnostic can echo bytes from the
//! source, from the AST JSON, or from a frontend error message.
//!
//! [`ReasonCode`] is deliberately not `#[non_exhaustive]`, matching the crate's
//! other error types: adding a code is a contract change a caller has to
//! handle. The vocabulary belongs to the frozen `polean.tenant-write.v0`
//! adapter; a later language contract defines its own versioned codes instead
//! of extending this enumeration.

use std::{error::Error, fmt};

use super::span::{ByteSpan, SpanBasis};

/// The stage of admission that refused a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// The pinned frontend refused to parse the source.
    Parse,
    /// The frontend parsed the source but could not serialize its AST.
    Serialize,
    /// The AST JSON did not match the closed decoder.
    Decode,
    /// The module parsed but does not belong to the profile.
    Profile,
    /// The AST walk admitted the module but the canonical-token recognizer did
    /// not.
    Recognizer,
    /// A check that should hold inside Polean failed, which is a defect in
    /// Polean rather than a property of the source.
    Internal,
}

impl Stage {
    /// Every stage, in declaration order.
    pub const ALL: [Self; 6] = [
        Self::Parse,
        Self::Serialize,
        Self::Decode,
        Self::Profile,
        Self::Recognizer,
        Self::Internal,
    ];

    /// The lowercase wire name of the stage.
    #[must_use]
    pub const fn as_wire(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Serialize => "serialize",
            Self::Decode => "decode",
            Self::Profile => "profile",
            Self::Recognizer => "recognizer",
            Self::Internal => "internal",
        }
    }

    /// The stage named by `wire`, if there is one.
    #[must_use]
    pub fn from_wire(wire: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|stage| stage.as_wire() == wire)
    }

    /// How a caller should classify a rejection from this stage.
    ///
    /// The disposition is a function of the stage alone. Exit codes and the
    /// result JSON belong to the CLI and are not chosen here.
    #[must_use]
    pub const fn disposition(self) -> Disposition {
        match self {
            Self::Parse => Disposition::InvalidInput,
            Self::Serialize | Self::Decode | Self::Internal => Disposition::ToolError,
            Self::Profile | Self::Recognizer => Disposition::Unsupported,
        }
    }
}

/// What a rejection means for the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    /// The source parsed, but its policy is outside the profile.
    Unsupported,
    /// The pinned frontend refused to parse the source.
    ///
    /// This does not say the source is invalid Rego: the pinned frontend may
    /// refuse a form another Rego implementation accepts.
    InvalidInput,
    /// A tool-side step failed: serialization, decoding, or an internal check.
    ToolError,
}

/// The closed set of reasons a source may be refused.
///
/// The first 28 codes carry the wire names of the 1.2.2 admission spike;
/// [`Self::InternalInconsistency`] is the one added in 2.1.2 so that a defect
/// in Polean is not reported as a property of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReasonCode {
    /// The package is not the profile's package.
    PackageShape,
    /// The module does not import exactly the profile's import.
    ImportShape,
    /// The default rule is not the profile's default.
    DefaultShape,
    /// A rule head is not the profile's rule head.
    RuleHead,
    /// A rule body is not the profile's single body.
    RuleBody,
    /// A body literal is not an expression statement.
    LiteralKind,
    /// A statement carries a `with` modifier.
    WithModifier,
    /// A statement is not an atom comparison.
    ExprKind,
    /// A comparison uses an operator the profile does not admit.
    OperatorKind,
    /// A well-formed comparison matches no registered atom.
    AtomUnknown,
    /// The module has more rules than the profile permits.
    RuleLimit,
    /// A rule body has a literal count the profile does not permit.
    BodyLimit,
    /// The module sets the reserved target rule.
    ModuleTarget,
    /// The rules are not in an order the profile permits.
    OrderShape,
    /// A comment contains the reserved metadata marker.
    TriviaMetadata,
    /// Trivia contains a byte the profile does not permit.
    TriviaByte,
    /// The source bytes are not the canonical tokens of the admitted policy.
    TokenMismatch,
    /// The pinned frontend refused the source's syntax.
    ParseSyntax,
    /// The pinned frontend refused a number literal.
    ParseNumber,
    /// The AST JSON has an unknown variant tag.
    AstUnknownTag,
    /// The AST JSON has an unknown key.
    AstUnknownKey,
    /// The AST JSON lacks a key the frontend always emits.
    AstMissingKey,
    /// The AST JSON has a value of the wrong type.
    AstType,
    /// The AST JSON has the wrong arity for a tuple array.
    AstArity,
    /// The AST JSON has a span outside the source or off a UTF-8 boundary.
    AstSpan,
    /// The AST JSON holds a number of modules other than one.
    AstModuleCount,
    /// The AST JSON's source contents differ from the submitted text.
    AstSourceMismatch,
    /// The frontend parsed the source but could not serialize its AST.
    AstSerialize,
    /// A check that should hold inside Polean failed.
    InternalInconsistency,
}

impl ReasonCode {
    /// Every reason code, in declaration order.
    pub const ALL: [Self; 29] = [
        Self::PackageShape,
        Self::ImportShape,
        Self::DefaultShape,
        Self::RuleHead,
        Self::RuleBody,
        Self::LiteralKind,
        Self::WithModifier,
        Self::ExprKind,
        Self::OperatorKind,
        Self::AtomUnknown,
        Self::RuleLimit,
        Self::BodyLimit,
        Self::ModuleTarget,
        Self::OrderShape,
        Self::TriviaMetadata,
        Self::TriviaByte,
        Self::TokenMismatch,
        Self::ParseSyntax,
        Self::ParseNumber,
        Self::AstUnknownTag,
        Self::AstUnknownKey,
        Self::AstMissingKey,
        Self::AstType,
        Self::AstArity,
        Self::AstSpan,
        Self::AstModuleCount,
        Self::AstSourceMismatch,
        Self::AstSerialize,
        Self::InternalInconsistency,
    ];

    /// The dotted wire name of the code.
    #[must_use]
    pub const fn as_wire(self) -> &'static str {
        match self {
            Self::PackageShape => "package.shape",
            Self::ImportShape => "import.shape",
            Self::DefaultShape => "default.shape",
            Self::RuleHead => "rule.head",
            Self::RuleBody => "rule.body",
            Self::LiteralKind => "literal.kind",
            Self::WithModifier => "with.modifier",
            Self::ExprKind => "expr.kind",
            Self::OperatorKind => "operator.kind",
            Self::AtomUnknown => "atom.unknown",
            Self::RuleLimit => "rule.limit",
            Self::BodyLimit => "body.limit",
            Self::ModuleTarget => "module.target",
            Self::OrderShape => "order.shape",
            Self::TriviaMetadata => "trivia.metadata",
            Self::TriviaByte => "trivia.byte",
            Self::TokenMismatch => "token.mismatch",
            Self::ParseSyntax => "parse.syntax",
            Self::ParseNumber => "parse.number",
            Self::AstUnknownTag => "ast.unknown_tag",
            Self::AstUnknownKey => "ast.unknown_key",
            Self::AstMissingKey => "ast.missing_key",
            Self::AstType => "ast.type",
            Self::AstArity => "ast.arity",
            Self::AstSpan => "ast.span",
            Self::AstModuleCount => "ast.module_count",
            Self::AstSourceMismatch => "ast.source_mismatch",
            Self::AstSerialize => "ast.serialize",
            Self::InternalInconsistency => "internal.inconsistency",
        }
    }

    /// The code named by `wire`, if there is one.
    #[must_use]
    pub fn from_wire(wire: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|code| code.as_wire() == wire)
    }

    /// The stage that reports this code.
    #[must_use]
    pub const fn stage(self) -> Stage {
        match self {
            Self::PackageShape
            | Self::ImportShape
            | Self::DefaultShape
            | Self::RuleHead
            | Self::RuleBody
            | Self::LiteralKind
            | Self::WithModifier
            | Self::ExprKind
            | Self::OperatorKind
            | Self::AtomUnknown
            | Self::RuleLimit
            | Self::BodyLimit
            | Self::ModuleTarget
            | Self::OrderShape => Stage::Profile,
            Self::TriviaMetadata | Self::TriviaByte | Self::TokenMismatch => Stage::Recognizer,
            Self::ParseSyntax | Self::ParseNumber => Stage::Parse,
            Self::AstUnknownTag
            | Self::AstUnknownKey
            | Self::AstMissingKey
            | Self::AstType
            | Self::AstArity
            | Self::AstSpan
            | Self::AstModuleCount
            | Self::AstSourceMismatch => Stage::Decode,
            Self::AstSerialize => Stage::Serialize,
            Self::InternalInconsistency => Stage::Internal,
        }
    }

    /// The static message describing this code.
    ///
    /// The text is chosen by the code alone, so it never quotes the source,
    /// the AST JSON, or a frontend error message.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::PackageShape => "the package is not the profile's package",
            Self::ImportShape => "the module does not import exactly the profile's import",
            Self::DefaultShape => "the default rule is not the profile's default",
            Self::RuleHead => "a rule head is not the profile's rule head",
            Self::RuleBody => "a rule body is not the profile's single body",
            Self::LiteralKind => "a body literal is not an expression statement",
            Self::WithModifier => "a statement carries a with modifier",
            Self::ExprKind => "a statement is not an atom comparison",
            Self::OperatorKind => "a comparison uses an operator the profile does not admit",
            Self::AtomUnknown => "a comparison matches no atom of the profile",
            Self::RuleLimit => "the module has more rules than the profile permits",
            Self::BodyLimit => "a rule body has a literal count the profile does not permit",
            Self::ModuleTarget => "the module sets the reserved target rule",
            Self::OrderShape => "the rules are not in an order the profile permits",
            Self::TriviaMetadata => "a comment contains the reserved metadata marker",
            Self::TriviaByte => "trivia contains a byte the profile does not permit",
            Self::TokenMismatch => {
                "the source bytes are not the canonical tokens of the admitted policy"
            }
            Self::ParseSyntax => "the pinned frontend refused to parse the source",
            Self::ParseNumber => "the pinned frontend refused a number literal",
            Self::AstUnknownTag => "the AST JSON holds an unknown variant tag",
            Self::AstUnknownKey => "the AST JSON holds an unknown key",
            Self::AstMissingKey => "the AST JSON lacks a key the frontend always emits",
            Self::AstType => "the AST JSON holds a value of the wrong type",
            Self::AstArity => "the AST JSON holds a tuple of the wrong arity",
            Self::AstSpan => "the AST JSON holds a span outside the source or off a UTF-8 boundary",
            Self::AstModuleCount => "the AST JSON holds a number of modules other than one",
            Self::AstSourceMismatch => {
                "the AST JSON's source contents differ from the submitted text"
            }
            Self::AstSerialize => "the pinned frontend could not serialize the AST",
            Self::InternalInconsistency => "an internal check failed, which is a defect in Polean",
        }
    }
}

/// Why a source was not admitted. Holds no text.
///
/// A rejection is a closed code, the span it points at, and the basis of that
/// span. It cannot own source text, and its `Display` output is a function of
/// those three values and the code's static message alone.
///
/// # Examples
///
/// A rejection displays its wire code, its byte range, its span basis, and the
/// static message of its code:
///
/// ```text
/// profile.atom.unknown at bytes 171..192 (frontend): a comparison matches no atom of the profile
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rejection {
    /// The reason code that classifies the refusal.
    code: ReasonCode,
    /// The byte range the refusal points at.
    span: ByteSpan,
    /// What the span rests on.
    basis: SpanBasis,
}

impl Rejection {
    /// Build a rejection from its code, span, and basis.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the frontend pipeline constructs rejections from EP-M2"
        )
    )]
    #[must_use]
    pub(crate) const fn new(code: ReasonCode, span: ByteSpan, basis: SpanBasis) -> Self {
        Self { code, span, basis }
    }

    /// The reason code that classifies the refusal.
    #[must_use]
    pub const fn code(self) -> ReasonCode { self.code }

    /// The stage that refused the source.
    #[must_use]
    pub const fn stage(self) -> Stage { self.code.stage() }

    /// How a caller should classify the refusal.
    #[must_use]
    pub const fn disposition(self) -> Disposition { self.code.stage().disposition() }

    /// The byte range the refusal points at.
    #[must_use]
    pub const fn span(self) -> ByteSpan { self.span }

    /// What the span rests on.
    #[must_use]
    pub const fn basis(self) -> SpanBasis { self.basis }
}

impl fmt::Display for Rejection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} at bytes {}..{} ({}): {}",
            self.code.as_wire(),
            self.span.start(),
            self.span.end(),
            basis_name(self.basis),
            self.code.message()
        )
    }
}

impl Error for Rejection {}

/// The lowercase display name of a span basis.
const fn basis_name(basis: SpanBasis) -> &'static str {
    match basis {
        SpanBasis::Recognizer => "recognizer",
        SpanBasis::Frontend => "frontend",
        SpanBasis::WholeSource => "whole source",
    }
}
