//! A set of [`Query`] values that is cheap to copy and to check.

use std::fmt;

use super::query::Query;
#[cfg(any(feature = "serde", test))]
use super::query::query_for_text;
#[cfg(any(feature = "serde", test))]
use crate::brand::Brand;

/// Number of `u64` words in a [`QuerySet`].
const WORDS: usize = Query::ALL.len().div_ceil(64);

/// A set of [`Query`] values, for example the values that a receiver does not
/// have. A bit for each value, so it is `Copy` and a check needs no
/// allocation.
///
/// With the `serde` feature it is stored as a list of query texts, for
/// example `["VSVST ?", "PSDEL ?"]`: the Denon text of each value, or the
/// Marantz text if Denon has none. Texts that are not known (for example
/// from a newer version of this library) are skipped when the set is read.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct QuerySet([u64; WORDS]);

impl QuerySet {
    /// The empty set.
    pub const EMPTY: Self = Self([0; WORDS]);

    /// Returns true if the set has the value.
    #[must_use]
    pub const fn contains(self, query: Query) -> bool {
        let (word, bit) = position(query);
        self.0[word] & bit != 0
    }

    /// The set with the value added.
    #[must_use]
    pub const fn with(mut self, query: Query) -> Self {
        let (word, bit) = position(query);
        self.0[word] |= bit;
        self
    }

    /// Adds the value.
    pub const fn insert(&mut self, query: Query) {
        *self = self.with(query);
    }

    /// Removes the value.
    pub const fn remove(&mut self, query: Query) {
        let (word, bit) = position(query);
        self.0[word] &= !bit;
    }

    /// Returns true if the set has no value.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        let mut i = 0;
        while i < WORDS {
            if self.0[i] != 0 {
                return false;
            }
            i += 1;
        }
        true
    }

    /// The number of values in the set.
    #[must_use]
    pub const fn len(self) -> usize {
        let mut count = 0;
        let mut i = 0;
        while i < WORDS {
            count += self.0[i].count_ones() as usize;
            i += 1;
        }
        count
    }

    /// The values of the set, in the order of [`Query::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Query> {
        Query::ALL
            .iter()
            .copied()
            .filter(move |&query| self.contains(query))
    }

    /// The text that stores the value: the Denon query text, or the Marantz
    /// text if Denon has none.
    #[cfg(any(feature = "serde", test))]
    fn stored_text(query: Query) -> Option<&'static str> {
        query
            .text(Brand::Denon)
            .or_else(|| query.text(Brand::Marantz))
    }
}

/// The word and the bit of the value.
const fn position(query: Query) -> (usize, u64) {
    let index = query as usize;
    (index / 64, 1 << (index % 64))
}

impl FromIterator<Query> for QuerySet {
    fn from_iter<I: IntoIterator<Item = Query>>(iter: I) -> Self {
        let mut set = Self::EMPTY;
        set.extend(iter);
        set
    }
}

impl Extend<Query> for QuerySet {
    fn extend<I: IntoIterator<Item = Query>>(&mut self, iter: I) {
        for query in iter {
            self.insert(query);
        }
    }
}

impl fmt::Debug for QuerySet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_set().entries(self.iter()).finish()
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for QuerySet {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.len()))?;
        for query in self.iter() {
            // Each value has a text, see the tests.
            if let Some(text) = Self::stored_text(query) {
                seq.serialize_element(text)?;
            }
        }
        seq.end()
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for QuerySet {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = QuerySet;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a list of telnet query texts")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<QuerySet, A::Error> {
                let mut set = QuerySet::EMPTY;
                while let Some(StoredQuery(query)) = seq.next_element()? {
                    if let Some(query) = query {
                        set.insert(query);
                    }
                }
                Ok(set)
            }
        }

        deserializer.deserialize_seq(Visitor)
    }
}

/// One stored query text of a [`QuerySet`], read without a `String`. `None`
/// for a text that is not known.
#[cfg(feature = "serde")]
struct StoredQuery(Option<Query>);

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for StoredQuery {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl serde::de::Visitor<'_> for Visitor {
            type Value = StoredQuery;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a telnet query text")
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<StoredQuery, E> {
                Ok(StoredQuery(query_for_text(text)))
            }
        }

        deserializer.deserialize_str(Visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_has_its_own_bit() {
        let mut set = QuerySet::EMPTY;
        for (count, &query) in Query::ALL.iter().enumerate() {
            assert!(!set.contains(query), "{query:?}");
            set.insert(query);
            assert!(set.contains(query));
            assert_eq!(set.len(), count + 1);
        }
        assert!(set.iter().eq(Query::ALL.iter().copied()));
        for &query in Query::ALL {
            set.remove(query);
            assert!(!set.contains(query));
        }
        assert!(set.is_empty());
    }

    #[test]
    fn every_value_has_a_stored_text_that_reads_back() {
        for &query in Query::ALL {
            let text = QuerySet::stored_text(query).unwrap();
            assert_eq!(query_for_text(text), Some(query), "{text}");
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn sets_are_stored_as_query_texts() {
        let set: QuerySet = [Query::DelayTime, Query::Mdax, Query::QuickSelect]
            .into_iter()
            .collect();
        let text = serde_json::to_string(&set).unwrap();
        assert_eq!(text, r#"["MSQUICK ?","PSMDAX ?","PSDEL ?"]"#);
        assert_eq!(serde_json::from_str::<QuerySet>(&text).unwrap(), set);
        // Marantz texts and unknown texts.
        let read: QuerySet =
            serde_json::from_str(r#"["MSSMART ?","PSNOTHING ?","PSDEL ?"]"#).unwrap();
        assert_eq!(
            read,
            [Query::QuickSelect, Query::DelayTime].into_iter().collect()
        );
        assert!(serde_json::from_str::<QuerySet>("\"PSDEL ?\"").is_err());
        assert!(serde_json::from_str::<QuerySet>("[1]").is_err());
        // An escaped text is read too.
        let escaped: QuerySet = serde_json::from_str(r#"["PSDEL \u003f"]"#).unwrap();
        assert_eq!(escaped, QuerySet::EMPTY.with(Query::DelayTime));
    }
}
