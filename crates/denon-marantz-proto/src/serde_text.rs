//! Serialize and Deserialize for values that are stored as their receiver
//! text, so that stored data does not depend on Rust names.

use crate::{ListedQuery, Source};
use std::fmt;

/// Implements `Serialize` with `$text` and `Deserialize` with `$read`, which
/// gives `None` for a text that is not a value.
macro_rules! serde_as_text {
    ($type:ty, $expecting:literal, $text:expr, $read:expr) => {
        impl serde::Serialize for $type {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str($text(self))
            }
        }

        impl<'de> serde::Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Visitor;

                impl serde::de::Visitor<'_> for Visitor {
                    type Value = $type;

                    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                        formatter.write_str($expecting)
                    }

                    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<$type, E> {
                        $read(text).ok_or_else(|| {
                            E::invalid_value(serde::de::Unexpected::Str(text), &self)
                        })
                    }
                }

                deserializer.deserialize_str(Visitor)
            }
        }
    };
}

serde_as_text!(
    Source,
    "a source name",
    Source::display_name,
    Source::from_name
);
serde_as_text!(
    ListedQuery,
    "an AppCommand query name",
    |query: &ListedQuery| query.name(),
    ListedQuery::from_name
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SamplingRate;

    #[test]
    fn sources_are_stored_as_their_names() {
        for source in Source::KNOWN
            .iter()
            .cloned()
            .chain([Source::from_name("Apple TV").unwrap()])
        {
            let text = serde_json::to_string(&source).unwrap();
            assert_eq!(text, format!("\"{}\"", source.display_name()));
            let back: Source = serde_json::from_str(&text).unwrap();
            assert!(back.is_same(&source), "{source:?}");
        }
        assert!(serde_json::from_str::<Source>("\" \"").is_err());
        assert!(serde_json::from_str::<Source>("1").is_err());
    }

    #[test]
    fn listed_queries_and_rates_round_trip() {
        for &query in ListedQuery::ALL {
            let text = serde_json::to_string(&query).unwrap();
            assert_eq!(text, format!("\"{}\"", query.name()));
            assert_eq!(serde_json::from_str::<ListedQuery>(&text).unwrap(), query);
        }
        assert!(serde_json::from_str::<ListedQuery>("\"GetNothing\"").is_err());
        let rate = SamplingRate::from_hz(44_100);
        assert_eq!(serde_json::to_string(&rate).unwrap(), "44100");
        assert_eq!(serde_json::from_str::<SamplingRate>("44100").unwrap(), rate);
    }
}
