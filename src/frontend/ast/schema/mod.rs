//! The closed object and variant readers every decoded node goes through.
//!
//! Two tables drive decoding. A [`Field`] names one member of a fixed JSON
//! object, the JSON kind it must have, and whether the frontend always emits
//! it. A [`Variant`] names one tag of an externally tagged object and the
//! fields that tag's body must have. [`object`] and [`variant`] are the only
//! entry points, so every object in the tree is checked for unknown keys,
//! missing required keys, wrong JSON kinds, and tags outside the table in one
//! place.
//!
//! [`Ctx`] carries the submitted source and the innermost validated enclosing
//! span, so every fault reports the narrowest span that is known to be a
//! range inside the source, on the [`SpanBasis::Frontend`] basis, or the whole
//! source on [`SpanBasis::WholeSource`] when no node span encloses the fault.
//!
//! [`scalars`] reads a value of one expected kind, and [`spans`] validates a
//! reported range against the submitted text: a range that is reversed, past
//! the end of the source, or off a UTF-8 boundary is a decoding fault rather
//! than a position a later stage might trust.

mod scalars;
mod spans;

pub use scalars::{as_array, as_boolean, as_number, as_number_text, as_string};
use serde_json::{Map, Value as Json};
pub use spans::{nullable_span, span};

use crate::frontend::{
    diagnostic::ReasonCode,
    span::{ByteSpan, SpanBasis},
};

/// A decoding fault: the reason code, its span, and what that span rests on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fault {
    /// The reason code the decoder reports.
    code: ReasonCode,
    /// The narrowest validated span that encloses the failed check.
    span: ByteSpan,
    /// What the span rests on.
    basis: SpanBasis,
}

impl Fault {
    /// Build a fault from its reason code, span, and basis.
    pub(super) const fn new(code: ReasonCode, span: ByteSpan, basis: SpanBasis) -> Self {
        Self { code, span, basis }
    }

    /// The reason code the decoder reports.
    #[must_use]
    pub const fn code(self) -> ReasonCode { self.code }

    /// The narrowest validated span that encloses the failed check.
    #[must_use]
    pub const fn span(self) -> ByteSpan { self.span }

    /// What the span rests on.
    #[must_use]
    pub const fn basis(self) -> SpanBasis { self.basis }
}

/// The decoding context: the submitted source and the enclosing node span.
///
/// The root context has no enclosing span, so a fault before any node span is
/// validated reports the whole source. Decoding a node's children after that
/// node's own span has been validated passes a context narrowed with
/// [`Ctx::within`], so a fault in a child reports that node's span.
#[derive(Clone, Copy)]
pub(super) struct Ctx<'a> {
    /// The submitted source text every span is checked against.
    source: &'a str,
    /// The innermost validated node span, when one encloses the check.
    enclosing: Option<ByteSpan>,
}

impl<'a> Ctx<'a> {
    /// The root context for `source`, with no enclosing span.
    pub(super) const fn new(source: &'a str) -> Self {
        Self {
            source,
            enclosing: None,
        }
    }

    /// The submitted source text.
    pub(super) const fn source(self) -> &'a str { self.source }

    /// A context that narrows the enclosing span to `span`.
    pub(super) const fn within(self, span: ByteSpan) -> Self {
        Self {
            source: self.source,
            enclosing: Some(span),
        }
    }

    /// Build a fault for `code` at the innermost enclosing span.
    pub(super) fn fault(self, code: ReasonCode) -> Fault {
        self.enclosing.map_or_else(
            || Fault::new(code, ByteSpan::whole(self.source), SpanBasis::WholeSource),
            |span| Fault::new(code, span, SpanBasis::Frontend),
        )
    }
}

/// The JSON kind a field must have.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// JSON null.
    Null,
    /// A boolean.
    Bool,
    /// A number.
    Number,
    /// A string.
    String,
    /// An array.
    Array,
    /// An object.
    Object,
    /// JSON null or an object.
    NullOrObject,
}

impl Kind {
    /// Whether `value` has this kind.
    #[must_use]
    fn accepts(self, value: &Json) -> bool {
        match self {
            Self::Null => value.is_null(),
            Self::Bool => value.is_boolean(),
            Self::Number => value.is_number(),
            Self::String => value.is_string(),
            Self::Array => value.is_array(),
            Self::Object => value.is_object(),
            Self::NullOrObject => value.is_null() || value.is_object(),
        }
    }
}

/// Whether a field may be absent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Presence {
    /// The frontend always emits the field.
    Required,
    /// The frontend omits the field when it has nothing to say.
    Optional,
}

/// One member of a fixed JSON object shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Field {
    /// The member's name, as the frontend spells it.
    pub name: &'static str,
    /// The JSON kind the member must have.
    pub kind: Kind,
    /// Whether the member may be absent.
    pub presence: Presence,
}

/// One tag of an externally tagged object and the fields its body must have.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Variant {
    /// The variant's serialized tag.
    pub tag: &'static str,
    /// The fields of the variant's body.
    pub fields: &'static [Field],
}

/// Declare a required field.
#[must_use]
pub const fn req(name: &'static str, kind: Kind) -> Field {
    Field {
        name,
        kind,
        presence: Presence::Required,
    }
}

/// Declare a field the frontend may omit.
#[must_use]
pub const fn opt(name: &'static str, kind: Kind) -> Field {
    Field {
        name,
        kind,
        presence: Presence::Optional,
    }
}

/// Declare a variant.
#[must_use]
pub const fn variant_of(tag: &'static str, fields: &'static [Field]) -> Variant {
    Variant { tag, fields }
}

/// An object whose keys and value kinds have been checked.
#[derive(Clone, Copy)]
pub struct Fields<'a> {
    /// The matched tag, when the object was externally tagged.
    tag: Option<&'static str>,
    /// The checked object.
    map: &'a Map<String, Json>,
    /// The context the object was checked in.
    ctx: Ctx<'a>,
}

impl<'a> Fields<'a> {
    /// The matched tag, when the object was externally tagged.
    #[must_use]
    pub const fn tag(self) -> Option<&'static str> { self.tag }

    /// A member the table declared required.
    ///
    /// The table has already accepted the object, so a failure here means the
    /// decoder's own tables disagree; it is reported as a decoding fault so the
    /// failure is closed rather than a panic.
    ///
    /// # Errors
    ///
    /// Returns a fault when the table and the caller disagree about the shape.
    pub fn value(self, name: &str) -> Result<&'a Json, Fault> {
        self.map
            .get(name)
            .ok_or_else(|| self.ctx.fault(ReasonCode::AstMissingKey))
    }

    /// A member the table declared optional, whether or not it is present.
    #[must_use]
    pub fn optional(self, name: &str) -> Option<&'a Json> { self.map.get(name) }
}

/// Read a JSON object against a fixed field table.
///
/// # Errors
///
/// Returns a fault for a non-object value, an unknown member, a missing
/// required member, or a member of the wrong JSON kind.
pub fn object<'a>(
    value: &'a Json,
    fields: &'static [Field],
    ctx: Ctx<'a>,
) -> Result<Fields<'a>, Fault> {
    let map = as_object(value, ctx)?;
    check(map, fields, ctx)?;
    Ok(Fields {
        tag: None,
        map,
        ctx,
    })
}

/// Read an externally tagged object against a fixed variant table.
///
/// The frontend's enums are externally tagged, so the object must hold exactly
/// one key: the matched variant's tag, whose value is the body object. The body
/// is checked against the variant's field table and returned as the [`Fields`],
/// so callers read the body's members, not the tag's siblings.
///
/// # Errors
///
/// Returns a fault for a non-object value, no variant tag, more than one
/// variant tag, a key beside the tag, a body that is not an object, or a body
/// member that is unknown, missing, or of the wrong JSON kind.
pub fn variant<'a>(
    value: &'a Json,
    variants: &'static [Variant],
    ctx: Ctx<'a>,
) -> Result<Fields<'a>, Fault> {
    let map = as_object(value, ctx)?;
    let mut matched = variants
        .iter()
        .filter(|candidate| map.contains_key(candidate.tag));
    let Some(found) = matched.next() else {
        return Err(ctx.fault(ReasonCode::AstUnknownTag));
    };
    if matched.next().is_some() {
        return Err(ctx.fault(ReasonCode::AstUnknownTag));
    }
    if map.len() != 1 {
        return Err(ctx.fault(ReasonCode::AstUnknownKey));
    }
    let raw = map
        .get(found.tag)
        .map_or_else(|| Err(ctx.fault(ReasonCode::AstUnknownTag)), Ok)?;
    let body = as_object(raw, ctx)?;
    check(body, found.fields, ctx)?;
    Ok(Fields {
        tag: Some(found.tag),
        map: body,
        ctx,
    })
}

/// Check one object's members against a field table.
fn check(map: &Map<String, Json>, fields: &'static [Field], ctx: Ctx<'_>) -> Result<(), Fault> {
    check_keys(map, fields, ctx)?;
    fields
        .iter()
        .try_for_each(|field| check_field(map, *field, ctx))
}

/// Reject any object member the field table does not declare.
fn check_keys(
    map: &Map<String, Json>,
    fields: &'static [Field],
    ctx: Ctx<'_>,
) -> Result<(), Fault> {
    if map
        .keys()
        .all(|key| fields.iter().any(|field| field.name == key))
    {
        return Ok(());
    }
    Err(ctx.fault(ReasonCode::AstUnknownKey))
}

/// Check one declared field is present when required and has its kind.
fn check_field(map: &Map<String, Json>, field: Field, ctx: Ctx<'_>) -> Result<(), Fault> {
    match map.get(field.name) {
        Some(value) if field.kind.accepts(value) => Ok(()),
        Some(_) => Err(ctx.fault(ReasonCode::AstType)),
        None if field.presence == Presence::Required => Err(ctx.fault(ReasonCode::AstMissingKey)),
        None => Ok(()),
    }
}

/// Read a JSON object without a field table.
///
/// # Errors
///
/// Returns a fault when the value is not an object.
fn as_object<'a>(value: &'a Json, ctx: Ctx<'_>) -> Result<&'a Map<String, Json>, Fault> {
    value
        .as_object()
        .ok_or_else(|| ctx.fault(ReasonCode::AstType))
}
