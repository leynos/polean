//! Span construction and accessor checks.

use super::span::ByteSpan;

#[test]
fn an_ordered_range_inside_the_source_is_accepted() {
    let span = ByteSpan::checked("package authz\n", 0, 7).expect("the range is valid");

    assert_eq!(span.start(), 0, "the start offset is kept");
    assert_eq!(span.end(), 7, "the end offset is kept");
    assert!(!span.is_empty(), "a non-empty range is not empty");
}

#[test]
fn an_empty_range_at_end_of_input_is_accepted() {
    let source = "package authz\n";
    let end = source.len();
    let span = ByteSpan::checked(source, end, end).expect("an empty range at the end is valid");

    let reported = u32::try_from(end).expect("the source fits a span");
    assert_eq!(span.start(), reported, "the start is the end of the source");
    assert_eq!(span.end(), reported, "the end is the end of the source");
    assert!(span.is_empty(), "a range with equal offsets is empty");
}

#[test]
fn an_unordered_range_is_refused() {
    assert!(
        ByteSpan::checked("abc", 2, 1).is_none(),
        "a range whose start follows its end is refused"
    );
}

#[test]
fn a_range_outside_the_source_is_refused() {
    assert!(
        ByteSpan::checked("abc", 0, 4).is_none(),
        "a range ending past the source is refused"
    );
    assert!(
        ByteSpan::checked("abc", 4, 4).is_none(),
        "an empty range past the source is refused"
    );
}

#[test]
fn a_range_that_splits_a_character_is_refused() {
    // `é` occupies bytes 1 and 2, so offset 2 is not a character boundary.
    assert!(
        ByteSpan::checked("aé", 0, 2).is_none(),
        "a range that ends inside a character is refused"
    );
    assert!(
        ByteSpan::checked("aé", 1, 3).is_some(),
        "a range on character boundaries is accepted"
    );
}

#[test]
fn an_offset_above_u32_max_is_refused() {
    let above = usize::try_from(u32::MAX).expect("u32::MAX fits in usize") + 1;

    assert!(
        ByteSpan::checked("abc", 0, above).is_none(),
        "an end offset that does not fit in u32 is refused"
    );
    assert!(
        ByteSpan::checked("abc", above, above).is_none(),
        "a start offset that does not fit in u32 is refused"
    );
}
