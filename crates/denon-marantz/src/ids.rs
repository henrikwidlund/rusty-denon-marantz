//! Tells if two receivers are the same one.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

/// A MAC address.
///
/// It reads 12 hexadecimal digits. Upper and lower case are the same, and `:`
/// and `-` are ignored. It shows as 12 uppercase digits without separators.
///
/// ```
/// use denon_marantz::MacAddress;
///
/// let mac: MacAddress = "01:23:45:67:89:ab".parse()?;
/// assert_eq!(mac.to_string(), "0123456789AB");
/// # Ok::<(), denon_marantz::InvalidMacAddress>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct MacAddress([u8; 6]);

impl MacAddress {
    /// Reads a MAC address. `None` if the text is not one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut bytes = [0; 6];
        let mut count = 0;
        for b in text.bytes() {
            if matches!(b, b':' | b'-') {
                continue;
            }
            let digit = u8::try_from(char::from(b).to_digit(16)?).ok()?;
            let byte = bytes.get_mut(count / 2)?;
            *byte = (*byte << 4) | digit;
            count += 1;
        }
        (count == 12).then_some(Self(bytes))
    }
}

impl FromStr for MacAddress {
    type Err = InvalidMacAddress;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text).ok_or(InvalidMacAddress)
    }
}

impl fmt::Display for MacAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let mut text = [0; 12];
        for ([high, low], byte) in text.as_chunks_mut::<2>().0.iter_mut().zip(self.0) {
            *high = HEX[usize::from(byte >> 4)];
            *low = HEX[usize::from(byte & 0xF)];
        }
        // The text is ASCII, so it is always valid UTF-8.
        f.pad(std::str::from_utf8(&text).unwrap_or_default())
    }
}

impl fmt::Debug for MacAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MacAddress")
            .field(&format_args!("{self}"))
            .finish()
    }
}

/// With the `serde` feature, the MAC address is stored as its text.
#[cfg(feature = "serde")]
impl serde::Serialize for MacAddress {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for MacAddress {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Text;
        impl serde::de::Visitor<'_> for Text {
            type Value = MacAddress;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a MAC address")
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<MacAddress, E> {
                MacAddress::parse(text).ok_or_else(|| E::custom(InvalidMacAddress))
            }
        }
        deserializer.deserialize_str(Text)
    }
}

/// The text is not a MAC address. See [`MacAddress`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a MAC address")]
pub struct InvalidMacAddress;

/// The ids of a receiver: its MAC address and its serial number.
///
/// Get them with `Info::ids` or `DiscoveredReceiver::ids`, or build them from
/// stored values. Compare them with [`ReceiverIds::same`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ReceiverIds<'a> {
    /// MAC address, in a form that [`MacAddress`] reads.
    pub mac_address: Option<&'a str>,
    /// Serial number. White space at the start and the end is ignored.
    pub serial_number: Option<&'a str>,
}

impl ReceiverIds<'_> {
    /// Whether both ids are of the same receiver.
    ///
    /// If both have a valid MAC address, the MAC addresses are compared.
    /// Else, if both have a serial number that is not blank, the serial
    /// numbers are compared. Else the result is `None`.
    ///
    /// ```
    /// use denon_marantz::ReceiverIds;
    ///
    /// let stored = ReceiverIds {
    ///     mac_address: Some("01:23:45:67:89:ab"),
    ///     serial_number: None,
    /// };
    /// let found = ReceiverIds {
    ///     mac_address: Some("0123456789AB"),
    ///     serial_number: Some("ABC0123456789"),
    /// };
    /// assert_eq!(stored.same(found), Some(true));
    /// ```
    #[must_use]
    pub fn same(self, other: ReceiverIds<'_>) -> Option<bool> {
        let macs = (
            self.mac_address.and_then(MacAddress::parse),
            other.mac_address.and_then(MacAddress::parse),
        );
        if let (Some(a), Some(b)) = macs {
            return Some(a == b);
        }
        match (
            self.serial_number.and_then(non_blank),
            other.serial_number.and_then(non_blank),
        ) {
            (Some(a), Some(b)) => Some(a == b),
            _ => None,
        }
    }
}

/// The id to store for a receiver, see `Info::stable_id`.
///
/// Its text form is the MAC address as 12 uppercase digits, or the serial
/// number. The text does not tell the kind: store the kind too, or use the
/// `serde` feature, which stores `{"mac": "0123456789AB"}` or
/// `{"serial": "..."}`.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StableId<'a> {
    /// The MAC address.
    Mac(MacAddress),
    /// The serial number. `Info::stable_id` gives it without white space at
    /// the start and the end. [`StableId::same`] ignores that white space.
    Serial(Cow<'a, str>),
}

impl StableId<'_> {
    /// The id without a borrow, to keep it.
    #[must_use]
    pub fn into_owned(self) -> StableId<'static> {
        match self {
            Self::Mac(mac) => StableId::Mac(mac),
            Self::Serial(serial) => StableId::Serial(Cow::Owned(serial.into_owned())),
        }
    }

    /// Whether the ids are of this receiver. A MAC address is compared with
    /// the MAC address of `ids`, a serial number with the serial number.
    /// `None` if `ids` has no valid value of that kind, or if the serial
    /// number of this id is blank.
    #[must_use]
    pub fn same(&self, ids: ReceiverIds<'_>) -> Option<bool> {
        match self {
            Self::Mac(mac) => ids
                .mac_address
                .and_then(MacAddress::parse)
                .map(|m| m == *mac),
            Self::Serial(serial) => ReceiverIds {
                mac_address: None,
                serial_number: Some(serial),
            }
            .same(ids),
        }
    }
}

impl fmt::Display for StableId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mac(mac) => fmt::Display::fmt(mac, f),
            Self::Serial(serial) => f.pad(serial),
        }
    }
}

/// True if both have the same serial number that is not blank.
#[cfg(any(feature = "mdns", feature = "heos"))]
pub(crate) fn same_serial(first: Option<&str>, second: Option<&str>) -> bool {
    matches!(
        (first.and_then(non_blank), second.and_then(non_blank)),
        (Some(a), Some(b)) if a == b
    )
}

/// The text without white space at the start and the end. `None` if it is
/// blank.
pub(crate) fn non_blank(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ids<'a>(
        mac_address: Option<&'a str>,
        serial_number: Option<&'a str>,
    ) -> ReceiverIds<'a> {
        ReceiverIds {
            mac_address,
            serial_number,
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn stable_id_is_stored_with_its_kind() {
        let mac = StableId::Mac(MacAddress::parse("01:23:45:67:89:ab").unwrap());
        let text = serde_json::to_string(&mac).unwrap();
        assert_eq!(text, r#"{"mac":"0123456789AB"}"#);
        assert_eq!(serde_json::from_str::<StableId<'_>>(&text).unwrap(), mac);
        // A serial number of 12 hexadecimal digits stays a serial number.
        let serial = StableId::Serial("0123456789AB".into());
        let text = serde_json::to_string(&serial).unwrap();
        assert_eq!(text, r#"{"serial":"0123456789AB"}"#);
        assert_eq!(serde_json::from_str::<StableId<'_>>(&text).unwrap(), serial);
        assert!(serde_json::from_str::<StableId<'_>>(r#"{"mac":"bad"}"#).is_err());
    }

    #[test]
    fn mac_addresses_in_other_forms_are_the_same() {
        let a = ids(Some("01:23:45:67:89:ab"), None);
        assert_eq!(a.same(ids(Some("0123456789AB"), None)), Some(true));
        assert_eq!(a.same(ids(Some("01-23-45-67-89-AB"), None)), Some(true));
        assert_eq!(a.same(ids(Some("0123456789AC"), None)), Some(false));
    }

    #[test]
    fn mac_addresses_decide_before_serial_numbers() {
        let a = ids(Some("0123456789AB"), Some("S1"));
        assert_eq!(a.same(ids(Some("0123456789AB"), Some("S2"))), Some(true));
        assert_eq!(a.same(ids(Some("0123456789AC"), Some("S1"))), Some(false));
    }

    #[test]
    fn serial_numbers_decide_without_two_valid_mac_addresses() {
        let a = ids(Some("0123456789AB"), Some(" S1 "));
        assert_eq!(a.same(ids(None, Some("S1"))), Some(true));
        assert_eq!(a.same(ids(Some("not a MAC"), Some("S2"))), Some(false));
    }

    #[test]
    fn without_ids_to_compare_the_result_is_none() {
        assert_eq!(ids(None, None).same(ids(None, None)), None);
        assert_eq!(
            ids(Some("0123456789AB"), None).same(ids(None, Some("S1"))),
            None
        );
        assert_eq!(ids(None, Some(" ")).same(ids(None, Some(" "))), None);
    }

    #[test]
    fn mac_address_reads_only_12_hex_digits() {
        assert_eq!(
            MacAddress::parse("01:23:45:67:89:aB"),
            Some(MacAddress([0x01, 0x23, 0x45, 0x67, 0x89, 0xAB]))
        );
        assert_eq!(
            MacAddress::parse("0:123456789AB-"),
            MacAddress::parse("0123456789AB")
        );
        for text in [
            "",
            ":::",
            "01:23:45:67:89:AB:C",
            "0123456789A",
            "0123456789ABC",
            "0123456789AG",
            "01 23 45 67 89 AB",
            "０0123456789AB",
        ] {
            assert_eq!(MacAddress::parse(text), None, "{text:?}");
            assert_eq!(text.parse::<MacAddress>(), Err(InvalidMacAddress));
        }
    }

    #[test]
    fn mac_address_shows_as_uppercase_digits() {
        let mac = MacAddress([0x01, 0x23, 0x45, 0x67, 0x89, 0xAB]);
        assert_eq!(mac.to_string(), "0123456789AB");
        assert_eq!(format!("{mac:>14}"), "  0123456789AB");
        assert_eq!(format!("{mac:?}"), "MacAddress(0123456789AB)");
        assert_eq!("0123456789ab".parse(), Ok(mac));
    }
}
