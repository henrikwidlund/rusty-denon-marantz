//! Small helpers that several modules use.

use std::collections::BTreeMap;

/// Replaces the value. Returns true if it was different.
pub(crate) fn set<T: PartialEq>(slot: &mut T, value: T) -> bool {
    if *slot == value {
        false
    } else {
        *slot = value;
        true
    }
}

/// Sets the value if there is one. `None` if there is none. Otherwise returns
/// true if the value was different.
pub(crate) fn put<T: PartialEq>(slot: &mut Option<T>, value: Option<T>) -> Option<bool> {
    let value = value?;
    let changed = slot.as_ref() != Some(&value);
    *slot = Some(value);
    Some(changed)
}

/// Sets the value if there is one, else keeps the known value. Returns true
/// if the value was different.
pub(crate) fn keep_or_set<T: PartialEq>(slot: &mut Option<T>, value: Option<T>) -> bool {
    put(slot, value).unwrap_or(false)
}

/// Replaces the text. Returns true if it was different. The buffer is reused.
pub(crate) fn replace_text(current: &mut String, value: &str) -> bool {
    if current == value {
        return false;
    }
    current.clear();
    current.push_str(value);
    true
}

/// Replaces the text. Returns true if it was different. The buffer of the old
/// text is reused, and the same text does not allocate.
pub(crate) fn set_text<V>(slot: &mut Option<String>, value: Option<V>) -> bool
where
    V: AsRef<str> + Into<String>,
{
    match (slot.as_mut(), value) {
        (Some(current), Some(value)) => replace_text(current, value.as_ref()),
        (None, Some(value)) => {
            *slot = Some(value.into());
            true
        }
        (Some(_), None) => {
            *slot = None;
            true
        }
        (None, None) => false,
    }
}

/// Sets the text of a key in a map. A new key is not added to a map that
/// has `max` entries. Returns true if the map changed. The buffer of the old
/// text is reused.
pub(crate) fn insert_text(
    map: &mut BTreeMap<String, String>,
    key: &str,
    value: &str,
    max: usize,
) -> bool {
    if let Some(current) = map.get_mut(key) {
        return replace_text(current, value);
    }
    if map.len() >= max {
        return false;
    }
    map.insert(key.to_owned(), value.to_owned());
    true
}

/// `1` is on and `0` is off. Spaces around the text are ignored.
pub(crate) fn one_zero(text: &str) -> Option<bool> {
    match text.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// `ON` and `OFF`, as telnet events have them.
pub(crate) fn on_off(text: &str) -> Option<bool> {
    match text {
        "ON" => Some(true),
        "OFF" => Some(false),
        _ => None,
    }
}

/// Returns true if `text` has `word`, ignoring ASCII case.
pub(crate) fn contains_ignore_case(text: &str, word: &str) -> bool {
    word.is_empty()
        || text
            .as_bytes()
            .windows(word.len())
            .any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

/// `ON` or `OFF`, as telnet commands have them.
pub(crate) const fn on_off_code(on: bool) -> &'static str {
    if on { "ON" } else { "OFF" }
}

/// A number written with digits only, not more than `max`.
pub(crate) fn number<T: TryFrom<u16>>(text: &str, max: u16) -> Option<T> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: u16 = text.parse().ok().filter(|value| *value <= max)?;
    T::try_from(value).ok()
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    #[test]
    fn set_tells_a_change() {
        let mut slot = Some(1);
        assert!(!set(&mut slot, Some(1)));
        assert!(set(&mut slot, Some(2)));
        assert!(set(&mut slot, None));
        assert_eq!(slot, None);
    }

    #[test]
    fn put_keeps_the_value_when_there_is_none() {
        let mut slot = None;
        assert_eq!(put(&mut slot, Some(1)), Some(true));
        assert_eq!(put(&mut slot, Some(1)), Some(false));
        assert_eq!(put(&mut slot, None), None);
        assert_eq!(slot, Some(1));
    }

    #[test]
    fn set_text_replaces_and_clears() {
        let mut slot = None;
        assert!(!set_text(&mut slot, None::<&str>));
        assert!(set_text(&mut slot, Some("a")));
        assert!(!set_text(&mut slot, Some("a")));
        assert!(set_text(&mut slot, Some(Cow::Borrowed("b"))));
        assert_eq!(slot.as_deref(), Some("b"));
        assert!(set_text(&mut slot, None::<&str>));
        assert_eq!(slot, None);
    }

    #[test]
    fn contains_ignore_case_finds_a_word_in_any_case() {
        assert!(contains_ignore_case("Marantz SR7015", "marantz"));
        assert!(!contains_ignore_case("Denon", "marantz"));
        assert!(!contains_ignore_case("ma", "marantz"));
    }

    #[test]
    fn number_reads_digits_only() {
        assert_eq!(number::<u8>("07", 10), Some(7));
        assert_eq!(number::<u8>("11", 10), None);
        assert_eq!(number::<u8>("+7", 10), None);
        assert_eq!(number::<u8>(" 7", 10), None);
        assert_eq!(number::<u8>("", 10), None);
        assert_eq!(number::<u8>("300", 999), None);
    }

    #[test]
    fn on_off_reads_upper_case_only() {
        assert_eq!(on_off("ON"), Some(true));
        assert_eq!(on_off("OFF"), Some(false));
        assert_eq!(on_off("on"), None);
        assert_eq!(on_off(""), None);
    }
}
