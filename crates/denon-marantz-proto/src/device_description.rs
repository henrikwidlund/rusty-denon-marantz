//! UPnP device description of a receiver (`description.xml`).
//!
//! It names the manufacturer, the model and the serial number. Discovery and
//! setup both use it.

use std::borrow::Cow;

use crate::brand::Brand;
use crate::error::Error;
use crate::xml::{Child, Node, non_blank, root, trimmed};

/// Device types that carry the model and serial number of a receiver.
const DEVICE_TYPES: [&str; 2] = [
    "urn:schemas-upnp-org:device:MediaRenderer:1",
    "urn:schemas-upnp-org:device:MediaServer:1",
];

/// Manufacturer names of supported receivers. Case is ignored.
const MANUFACTURERS: [&str; 3] = ["Denon", "DENON PROFESSIONAL", "Marantz"];

/// Values of a device description that the library uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceDescription<'a> {
    /// Manufacturer, for example `Denon`.
    pub manufacturer: Cow<'a, str>,
    /// Model, for example `Denon AVR-X1600H`. Trimmed; `None` if blank.
    pub model_name: Option<Cow<'a, str>>,
    /// Serial number. Trimmed; `None` if the receiver gives none or only
    /// white space.
    pub serial_number: Option<Cow<'a, str>>,
    /// Name that the user sees, for example `Denon AVR-X1600H`. Trimmed;
    /// `None` if blank.
    pub friendly_name: Option<Cow<'a, str>>,
    /// URL of the web interface. Trimmed; `None` if blank.
    pub presentation_url: Option<Cow<'a, str>>,
    /// Firmware of the receiver: the first non-blank `firmware_version` of
    /// the device or of a device in its list, else the first non-blank
    /// `firmwareRevision`. Receivers with HEOS give it; others may not.
    /// Trimmed.
    pub firmware: Option<Cow<'a, str>>,
}

impl<'a> DeviceDescription<'a> {
    /// Reads a device description.
    ///
    /// # Errors
    ///
    /// Returns an error if the body is not valid XML or is an HTML page, or
    /// [`Error::UnsupportedDevice`] if the device is not from a supported
    /// manufacturer or has no media renderer or media server part.
    pub fn parse(body: &'a [u8]) -> Result<Self, Error> {
        let device = root(body)?
            .node()
            .child("device")
            .ok_or(Error::UnsupportedDevice)?;
        let manufacturer = text(&device, "manufacturer").ok_or(Error::UnsupportedDevice)?;
        if !MANUFACTURERS
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&manufacturer))
        {
            return Err(Error::UnsupportedDevice);
        }
        let firmware = find_firmware(device.node(), "firmware_version")
            .or_else(|| find_firmware(device.node(), "firmwareRevision"));
        let part = find_part(device).ok_or(Error::UnsupportedDevice)?;
        Ok(Self {
            manufacturer,
            model_name: text(&part, "modelName").and_then(non_blank),
            serial_number: text(&part, "serialNumber").and_then(non_blank),
            friendly_name: text(&part, "friendlyName").and_then(non_blank),
            presentation_url: text(&part, "presentationURL").and_then(non_blank),
            firmware,
        })
    }

    /// Brand of the receiver.
    #[must_use]
    pub fn brand(&self) -> Brand {
        Brand::from_manufacturer(Some(&self.manufacturer))
    }

    /// Copies the borrowed text, so the value can outlive the response body.
    #[must_use]
    pub fn into_owned(self) -> DeviceDescription<'static> {
        let own = |value: Option<Cow<'_, str>>| value.map(|v| Cow::Owned(v.into_owned()));
        DeviceDescription {
            manufacturer: Cow::Owned(self.manufacturer.into_owned()),
            model_name: own(self.model_name),
            serial_number: own(self.serial_number),
            friendly_name: own(self.friendly_name),
            presentation_url: own(self.presentation_url),
            firmware: own(self.firmware),
        }
    }
}

/// The device that has the model data: the device itself, or the first
/// device in its list that is a supported type and has a `serialNumber`
/// element.
fn find_part(device: Child<'_>) -> Option<Child<'_>> {
    if is_supported_type(&device) {
        return Some(device);
    }
    device
        .node()
        .child("deviceList")?
        .node()
        .children()
        .find(|part| is_supported_type(part) && part.node().child("serialNumber").is_some())
}

/// The first non-blank value of the element `name` in the device or in a
/// device of its list.
fn find_firmware<'a>(device: Node<'a>, name: &str) -> Option<Cow<'a, str>> {
    let listed = device
        .child("deviceList")
        .into_iter()
        .flat_map(|list| list.node().children().map(|part| part.node()));
    std::iter::once(device)
        .chain(listed)
        .find_map(|part| part.child(name)?.node().text().and_then(non_blank))
}

fn is_supported_type(device: &Child<'_>) -> bool {
    text(device, "deviceType").is_some_and(|kind| DEVICE_TYPES.contains(&kind.as_ref()))
}

/// Text of a child element, trimmed.
fn text<'a>(device: &Child<'a>, name: &str) -> Option<Cow<'a, str>> {
    device.node().child(name)?.node().text().map(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(device: &str) -> Vec<u8> {
        format!("<root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device>{device}</device></root>")
            .into_bytes()
    }

    #[test]
    fn device_itself_is_a_renderer() {
        let body = wrap(
            "<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
             <manufacturer>Marantz</manufacturer><modelName>Marantz NR1711</modelName>\
             <serialNumber> S1 </serialNumber><friendlyName>Living room</friendlyName>\
             <presentationURL>http://10.0.0.5/</presentationURL>",
        );
        let description = DeviceDescription::parse(&body).unwrap();
        assert_eq!(description.manufacturer, "Marantz");
        assert_eq!(description.model_name.as_deref(), Some("Marantz NR1711"));
        assert_eq!(description.serial_number.as_deref(), Some("S1"));
        assert_eq!(description.friendly_name.as_deref(), Some("Living room"));
        assert_eq!(
            description.presentation_url.as_deref(),
            Some("http://10.0.0.5/")
        );
        assert_eq!(description.brand(), Brand::Marantz);
    }

    #[test]
    fn blank_serial_number_is_none() {
        let body = wrap(
            "<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
             <manufacturer>Denon</manufacturer><serialNumber> </serialNumber>",
        );
        let description = DeviceDescription::parse(&body).unwrap();
        assert_eq!(description.serial_number, None);
    }

    #[test]
    fn blank_texts_are_none() {
        let body = wrap(
            "<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
             <manufacturer>Denon</manufacturer><modelName> </modelName>\
             <friendlyName></friendlyName><presentationURL>  </presentationURL>",
        );
        let description = DeviceDescription::parse(&body).unwrap();
        assert_eq!(description.model_name, None);
        assert_eq!(description.friendly_name, None);
        assert_eq!(description.presentation_url, None);
    }

    #[test]
    fn part_in_the_device_list_needs_a_serial_number() {
        let body = wrap(
            "<deviceType>urn:schemas-denon-com:device:AiosDevice:1</deviceType>\
             <manufacturer>Denon</manufacturer><modelName>Top</modelName>\
             <deviceList>\
             <device><deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
             <modelName>No serial</modelName></device>\
             <device><deviceType>urn:schemas-denon-com:device:AiosServices:1</deviceType>\
             <serialNumber>X</serialNumber><modelName>Wrong type</modelName></device>\
             <device><deviceType>urn:schemas-upnp-org:device:MediaServer:1</deviceType>\
             <serialNumber>S2</serialNumber><modelName>Server</modelName></device>\
             </deviceList>",
        );
        let description = DeviceDescription::parse(&body).unwrap();
        assert_eq!(description.model_name.as_deref(), Some("Server"));
        assert_eq!(description.serial_number.as_deref(), Some("S2"));
        assert_eq!(description.brand(), Brand::Denon);
        assert_eq!(description.firmware, None);
    }

    #[test]
    fn firmware_comes_from_any_part() {
        let body = |parts: &str| {
            wrap(&format!(
                "<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
                 <manufacturer>Denon</manufacturer><deviceList>{parts}</deviceList>"
            ))
        };
        let both = body(
            "<device><firmwareRevision>153951</firmwareRevision></device>\
             <device><firmware_version> </firmware_version></device>\
             <device><firmware_version> 3.139.175 </firmware_version></device>",
        );
        let description = DeviceDescription::parse(&both).unwrap();
        assert_eq!(description.firmware.as_deref(), Some("3.139.175"));
        let revision = body("<device><firmwareRevision>153951</firmwareRevision></device>");
        let description = DeviceDescription::parse(&revision).unwrap().into_owned();
        assert_eq!(description.firmware.as_deref(), Some("153951"));
    }

    #[test]
    fn manufacturer_names_ignore_case() {
        for name in [
            "Denon",
            "DENON",
            "denon",
            "DENON PROFESSIONAL",
            "Marantz",
            "MARANTZ",
        ] {
            let body = wrap(&format!(
                "<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
                 <manufacturer>{name}</manufacturer>"
            ));
            assert!(DeviceDescription::parse(&body).is_ok(), "{name}");
        }
    }

    #[test]
    fn other_devices_are_unsupported() {
        let cases = [
            wrap(
                "<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
                 <manufacturer>Sonos</manufacturer>",
            ),
            wrap("<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>"),
            wrap(
                "<deviceType>urn:schemas-denon-com:device:AiosDevice:1</deviceType>\
                 <manufacturer>Denon</manufacturer>",
            ),
            wrap(
                "<deviceType>urn:schemas-denon-com:device:AiosDevice:1</deviceType>\
                 <manufacturer>Denon</manufacturer><deviceList/>",
            ),
            b"<root></root>".to_vec(),
        ];
        for body in cases {
            assert_eq!(
                DeviceDescription::parse(&body).unwrap_err(),
                Error::UnsupportedDevice,
                "{}",
                String::from_utf8_lossy(&body)
            );
        }
    }

    #[test]
    fn rejects_html_and_bad_xml() {
        assert_eq!(
            DeviceDescription::parse(b"<html><body>no</body></html>").unwrap_err(),
            Error::HtmlResponse
        );
        assert!(matches!(
            DeviceDescription::parse(b"<root>"),
            Err(Error::InvalidXml { .. })
        ));
    }

    #[test]
    fn into_owned_keeps_the_values() {
        let body = wrap(
            "<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
             <manufacturer>Denon</manufacturer><modelName>A &amp; B</modelName>",
        );
        let owned = DeviceDescription::parse(&body).unwrap().into_owned();
        drop(body);
        assert_eq!(owned.model_name.as_deref(), Some("A & B"));
        assert_eq!(owned.manufacturer, "Denon");
    }
}
