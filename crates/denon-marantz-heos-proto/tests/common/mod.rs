//! Test data shared by the tests of this crate.

use denon_marantz_heos_proto::PlayerId;

/// Lines that an AVC-A10H sent, one JSON answer or event per line.
pub(crate) const DATA: &str = include_str!("../data/a10h.jsonl");

/// The player id in [`DATA`].
pub(crate) const PID: PlayerId = PlayerId(1_234_567);
