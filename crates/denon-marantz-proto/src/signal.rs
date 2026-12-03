//! Signal information: the video and audio signal that the receiver gets and
//! sends. Telnet reports it.

use std::fmt;

use crate::appcommand::{Field, Item};
use crate::reading::Sides;
use crate::shared::{set, set_text};
use crate::signal_pages::{AudioChannelsPage, VideoSignalPage};
use crate::values::{ColorSpace, MaxHdmiResolution, PixelDepth};

/// The channels of an audio signal, as they are usually written: `5.1` or
/// `7.1.4`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChannelLayout {
    /// Channels around the listener, without the subwoofer.
    pub bed: u8,
    /// Subwoofer (LFE) channels.
    pub lfe: u8,
    /// Height and other overhead channels.
    pub immersive: u8,
}

/// Number of channel positions of the telnet text and of the web interface
/// page. A position after these is not a channel.
const CHANNEL_POSITIONS: usize = 64;

impl ChannelLayout {
    /// Reads the channel text of the receiver. Each position of the text is a
    /// channel, and a `2` means that the channel is active. Returns `None` if
    /// no channel is active.
    #[must_use]
    pub fn from_status(text: &str) -> Option<Self> {
        Self::from_active(
            text.trim()
                .bytes()
                .enumerate()
                .filter(|&(_, status)| status == b'2')
                .map(|(index, _)| index),
            true,
        )
    }

    /// Counts the active channels of a grid of `AppCommand0300.xml`. `cells`
    /// has the name of the channel (for example `FL` or `LFE`) and the
    /// `control` number of each cell: `2` is an active channel. The names tell
    /// the kind: the front, surround and back channels are the bed, `LFE` and
    /// `SW` are the subwoofer, and the others (height, top and wide) are
    /// immersive. `EXT` and empty names are not channels. Returns `None` if no
    /// channel is active.
    #[must_use]
    pub fn from_grid<'a>(cells: impl Iterator<Item = (&'a str, Option<u8>)>) -> Option<Self> {
        let mut layout = Self::default();
        for (name, control) in cells {
            layout.add_cell(name, control);
        }
        layout.non_empty()
    }

    /// Counts the active channels of the answer to `GetInputSignal` or
    /// `GetActiveSpeaker`, as [`ChannelLayout::from_grid`] does. The text of
    /// each `param` is the name of the channel. An item with an error gives
    /// `None`, as an item with no active channel does. To store an item, use
    /// [`State::apply_channel_item`](crate::State::apply_channel_item): it keeps
    /// the values of the state on an error.
    #[must_use]
    pub fn from_appcommand(item: &Item<'_>) -> Option<Self> {
        let mut layout = Self::default();
        item.params(|_, control, text| layout.add_cell(text, control));
        layout.non_empty()
    }

    fn add_cell(&mut self, name: &str, control: Option<u8>) {
        if control != Some(2) {
            return;
        }
        match name {
            "" | "EXT" => {}
            "LFE" | "SW" => self.lfe = self.lfe.saturating_add(1),
            "FL" | "FR" | "C" | "SL" | "SR" | "SBL" | "SBR" | "SB" => {
                self.bed = self.bed.saturating_add(1);
            }
            _ => self.immersive = self.immersive.saturating_add(1),
        }
    }

    fn non_empty(self) -> Option<Self> {
        (u16::from(self.bed) + u16::from(self.lfe) + u16::from(self.immersive) > 0).then_some(self)
    }

    /// Counts the channels at these positions. Returns `None` if there are
    /// none. The positions of the telnet text and the indexes of the web
    /// interface page are the same up to the surround back channels. Above
    /// that, position 13 of the telnet text is two channels (`telnet` is
    /// true), and index 13 of the page is one.
    pub(crate) fn from_active(
        positions: impl Iterator<Item = usize>,
        telnet: bool,
    ) -> Option<Self> {
        let mut layout = Self {
            bed: 0,
            lfe: 0,
            immersive: 0,
        };
        // Receiver data decides the positions: count each one once, and
        // ignore the ones after the last known position.
        let mut seen = 0_u64;
        for index in positions {
            if index >= CHANNEL_POSITIONS || seen & (1_u64 << index) != 0 {
                continue;
            }
            seen |= 1_u64 << index;
            match index {
                0..=2 | 4..=8 => layout.bed += 1,
                3 => layout.lfe += 1,
                13 if telnet => layout.immersive += 2,
                _ => layout.immersive += 1,
            }
        }
        (layout.bed + layout.lfe + layout.immersive > 0).then_some(layout)
    }
}

impl fmt::Display for ChannelLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.bed, self.lfe)?;
        if self.immersive > 0 {
            write!(f, ".{}", self.immersive)?;
        }
        Ok(())
    }
}

/// Color of a video signal: the color space and if it uses BT.2020.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoColor {
    /// Color space.
    pub space: ColorSpace,
    /// The signal uses the BT.2020 color range.
    pub bt2020: bool,
}

impl fmt::Display for VideoColor {
    /// For example `4:4:4` or `4:4:4/BT.2020`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.space.label())?;
        if self.bt2020 {
            f.write_str("/BT.2020")?;
        }
        Ok(())
    }
}

/// A value for the input and one for the output of the receiver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InOut<T> {
    /// Value of the signal that the receiver gets.
    pub input: Option<T>,
    /// Value of the signal that the receiver sends to the TV.
    pub output: Option<T>,
}

// Not derived: a derive would need `T: Default`.
impl<T> Default for InOut<T> {
    fn default() -> Self {
        Self {
            input: None,
            output: None,
        }
    }
}

impl<T: Copy + PartialEq> InOut<T> {
    /// Sets the sides that the page has.
    fn set_page(&mut self, page: &Sides<T>) -> bool {
        page.input.store(&mut self.input) | page.output.store(&mut self.output)
    }
}

impl<T: PartialEq> InOut<T> {
    /// Sets the input or the output. Returns true if the value was different.
    pub(crate) fn set(&mut self, is_input: bool, value: Option<T>) -> bool {
        let slot = if is_input {
            &mut self.input
        } else {
            &mut self.output
        };
        set(slot, value)
    }
}

/// The video and audio signal. A value is `None` until the receiver reports
/// it, and when the receiver reports that there is none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignalState {
    /// Video resolution and frame rate, for example `4K50`.
    pub video: InOut<String>,
    /// HDR format.
    pub hdr: InOut<String>,
    /// Highest HDMI FRL rate.
    pub max_frl: InOut<String>,
    /// Bits for each color, as the receiver sends them. See
    /// [`SignalState::effective_pixel_depth`].
    pub pixel_depth: InOut<PixelDepth>,
    /// Color space. See [`SignalState::video_color`].
    pub color_space: InOut<ColorSpace>,
    /// The signal uses the BT.2020 color range. See
    /// [`SignalState::video_color`].
    pub bt2020: InOut<bool>,
    /// Highest resolution that the TV and the cables allow.
    pub max_hdmi_resolution: Option<MaxHdmiResolution>,
    /// Kind of audio signal that the receiver gets, for example `PCM`.
    pub audio_signal: Option<String>,
    /// Kind of audio that the receiver plays, for example `Stereo`.
    pub audio_sound: Option<String>,
    /// Audio sampling rate.
    pub sampling_rate: Option<SamplingRate>,
    /// Active channels of the audio that the receiver gets and plays.
    pub channels: InOut<ChannelLayout>,
    /// Auto low latency mode is on. Only the web interface reports it.
    pub allm: Option<bool>,
    /// Quick frame transport is on. Only the web interface reports it.
    pub qft: Option<bool>,
    /// Telnet `SSINFSIGECI` was seen. Some receivers do not answer it.
    eci_seen: bool,
    /// The `Colorimetry` element of the page was seen.
    colorimetry_seen: bool,
}

impl SignalState {
    /// Bits for each color. Some receivers send `0` (unknown) for the input
    /// while there is an input signal. Then the input takes the output value.
    /// A side without a video signal has no value, as on the web page.
    #[must_use]
    pub fn effective_pixel_depth(&self) -> InOut<PixelDepth> {
        let InOut { input, output } = self.pixel_depth;
        let output = match output {
            Some(PixelDepth::Unknown) if self.video.output.is_none() => None,
            _ => output,
        };
        let input = match (input, output) {
            (Some(PixelDepth::Unknown), _) if self.video.input.is_none() => None,
            (Some(PixelDepth::Unknown), Some(known)) if known != PixelDepth::Unknown => Some(known),
            _ => input,
        };
        InOut { input, output }
    }

    /// Color space and BT.2020 of each side. If `bt2020` is not known, it is
    /// off on a receiver that reports BT.2020. On other receivers an HDR
    /// format means BT.2020.
    #[must_use]
    pub fn video_color(&self) -> InOut<VideoColor> {
        let reported = self.reports_bt2020();
        let side = |space: Option<ColorSpace>, bt2020: Option<bool>, hdr: Option<&String>| {
            space.map(|space| VideoColor {
                space,
                bt2020: bt2020.unwrap_or_else(|| !reported && hdr.is_some()),
            })
        };
        InOut {
            input: side(
                self.color_space.input,
                self.bt2020.input,
                self.hdr.input.as_ref(),
            ),
            output: side(
                self.color_space.output,
                self.bt2020.output,
                self.hdr.output.as_ref(),
            ),
        }
    }

    /// True if `SSINFSIGECI ?` should be asked: the receiver answers it, and
    /// BT.2020 of a side with a color space is not known.
    #[must_use]
    pub const fn needs_colorimetry_query(&self) -> bool {
        self.eci_seen
            && ((self.color_space.input.is_some() && self.bt2020.input.is_none())
                || (self.color_space.output.is_some() && self.bt2020.output.is_none()))
    }

    const fn reports_bt2020(&self) -> bool {
        self.eci_seen || self.colorimetry_seen
    }

    /// Call when the resolution, the HDR format or the color space of a side
    /// changed. BT.2020 is not known until the receiver reports it again.
    fn signal_changed(&mut self, is_input: bool, changed: bool) -> bool {
        if changed {
            self.bt2020.set(is_input, None);
        }
        changed
    }

    /// Applies the text of an `SS` event, for example `INFSIGRES I4K50`.
    /// Returns true if a value changed. Other events and text that is not a
    /// value change nothing.
    pub(crate) fn apply_ss(&mut self, parameter: &str) -> bool {
        if let Some(rest) = parameter.strip_prefix("INFSIGRES") {
            self.set_video(rest)
        } else if let Some(rest) = parameter.strip_prefix("INFSIGHDR") {
            let Some((side, value)) = split_side(rest) else {
                return false;
            };
            let changed = self.hdr.set_text(side, video(value));
            self.signal_changed(side, changed)
        } else if let Some(rest) = parameter.strip_prefix("INFSIGFRL") {
            set_side_text(&mut self.max_frl, rest)
        } else if let Some(rest) = parameter.strip_prefix("INFSIGPIX") {
            let Some((input, output)) = digit_pair(rest) else {
                return false;
            };
            let (input, output) = (PixelDepth::from_code(input), PixelDepth::from_code(output));
            self.pixel_depth.set(true, input) | self.pixel_depth.set(false, output)
        } else if let Some(rest) = parameter.strip_prefix("INFSIGCOS") {
            let Some((input, output)) = digit_pair(rest) else {
                return false;
            };
            self.set_color_space(true, input) | self.set_color_space(false, output)
        } else if let Some(rest) = parameter.strip_prefix("INFSIGECI") {
            // A digit that is not 0 means BT.2020.
            let Some((input, output)) = digit_pair(rest) else {
                return false;
            };
            self.eci_seen = true;
            self.bt2020.set(true, Some(input != "0")) | self.bt2020.set(false, Some(output != "0"))
        } else if let Some(rate) = parameter.strip_prefix("INFAISFSV") {
            set(&mut self.sampling_rate, SamplingRate::from_telnet(rate))
        } else {
            false
        }
    }

    /// Applies the text of an `OP` event, for example `INFINS 22000000`.
    /// Returns true if a value changed. Other events change nothing.
    pub(crate) fn apply_op(&mut self, parameter: &str) -> bool {
        if let Some(rest) = parameter.strip_prefix("INFINS") {
            self.channels.set(true, ChannelLayout::from_status(rest))
        } else if let Some(rest) = parameter.strip_prefix("INFASP") {
            self.channels.set(false, ChannelLayout::from_status(rest))
        } else {
            false
        }
    }

    /// Applies the text of a `SY` event, for example `SDA PCM`. Returns true
    /// if a value changed.
    pub(crate) fn apply_sy(&mut self, parameter: &str) -> bool {
        if let Some(rest) = parameter.strip_prefix("SDVIN") {
            self.set_video_side(true, video(rest))
        } else if let Some(rest) = parameter.strip_prefix("SDVOUT") {
            self.set_video_side(false, video(rest))
        } else if let Some(rest) = parameter.strip_prefix("SDA") {
            set_text(&mut self.audio_signal, audio_text(rest))
        } else if let Some(rest) = parameter.strip_prefix("SMI") {
            set_text(&mut self.audio_sound, audio_text(rest))
        } else if let Some(rest) = parameter.strip_prefix("HDMIDIAGMAXRES") {
            let value = MaxHdmiResolution::from_code(rest.trim());
            set(&mut self.max_hdmi_resolution, value)
        } else {
            false
        }
    }

    /// Applies a value of the answer to `GetVideoInfo` or `GetAudioInfo`.
    /// Returns true if a value changed. A blank text has no signal. The video
    /// text also has none for `---`, the audio text for `Unknown` and the
    /// sampling rate for `NON`.
    pub(crate) fn apply_appcommand(&mut self, field: Field, value: Option<&str>) -> bool {
        let value = value.map(str::trim);
        match field {
            Field::VideoSignalIn => self.set_video_side(true, value.and_then(video)),
            Field::VideoSignalOut => self.set_video_side(false, value.and_then(video)),
            Field::AudioSignal => set_text(&mut self.audio_signal, value.and_then(audio_text)),
            Field::AudioSound => set_text(&mut self.audio_sound, value.and_then(audio_text)),
            Field::SamplingRate => set(
                &mut self.sampling_rate,
                value.and_then(SamplingRate::from_answer),
            ),
            _ => false,
        }
    }

    /// Applies the video page of the web interface. Returns true if a value
    /// changed. A value that the page has and that has no signal clears the
    /// state. A value that the page does not have keeps it.
    pub(crate) fn apply_video_page(&mut self, page: &VideoSignalPage) -> bool {
        let input = page.resolution.input.store_text(&mut self.video.input)
            | page.hdr.input.store_text(&mut self.hdr.input)
            | page.color_space.input.store(&mut self.color_space.input);
        let output = page.resolution.output.store_text(&mut self.video.output)
            | page.hdr.output.store_text(&mut self.hdr.output)
            | page.color_space.output.store(&mut self.color_space.output);
        let mut changed = self.signal_changed(true, input) | self.signal_changed(false, output);
        if page.bt2020.input.as_value().is_some() || page.bt2020.output.as_value().is_some() {
            self.colorimetry_seen = true;
        }
        changed |= self.bt2020.set_page(&page.bt2020);
        changed |= self.max_frl.set_text_page(&page.frl_rate);
        changed |= self.pixel_depth.set_page(&page.pixel_depth);
        changed |= page.allm.store(&mut self.allm);
        changed |= page.qft.store(&mut self.qft);
        changed
    }

    /// Applies the channel page of the web interface. Returns true if a value
    /// changed. A side that the page does not have keeps its value.
    pub(crate) fn apply_channels_page(&mut self, page: &AudioChannelsPage) -> bool {
        self.channels.set_page(&page.channels)
    }

    fn set_video(&mut self, rest: &str) -> bool {
        let Some((side, value)) = split_side(rest) else {
            return false;
        };
        self.set_video_side(side, video(value))
    }

    /// Sets the color space of a side from its `SSINFSIGCOS` digit. `9` is
    /// 4:2:2 with BT.2020. If neither telnet `SSINFSIGECI` nor the page
    /// reports BT.2020, only `9` says it, so other digits make it not known.
    fn set_color_space(&mut self, is_input: bool, digit: &str) -> bool {
        let (space, bt2020) = match digit {
            "9" => (Some(ColorSpace::Yuv422), true),
            digit => (ColorSpace::from_code(digit), false),
        };
        let changed = self.color_space.set(is_input, space);
        let changed = self.signal_changed(is_input, changed);
        if bt2020 {
            self.bt2020.set(is_input, Some(true)) | changed
        } else if !self.reports_bt2020() {
            self.bt2020.set(is_input, None) | changed
        } else {
            changed
        }
    }

    fn set_video_side(&mut self, is_input: bool, value: Option<&str>) -> bool {
        let changed = self.video.set_text(is_input, value);
        self.signal_changed(is_input, changed)
    }
}

impl InOut<String> {
    /// Sets the sides that the page has. Returns true if a value changed.
    fn set_text_page(&mut self, page: &Sides<String>) -> bool {
        page.input.store_text(&mut self.input) | page.output.store_text(&mut self.output)
    }

    pub(crate) fn set_text(&mut self, is_input: bool, value: Option<&str>) -> bool {
        let slot = if is_input {
            &mut self.input
        } else {
            &mut self.output
        };
        set_text(slot, value)
    }
}

/// The text after `I` or `O`. Some receivers write a space after the letter.
fn split_side(rest: &str) -> Option<(bool, &str)> {
    let rest = rest.trim_start();
    let is_input = match rest.as_bytes().first()? {
        b'I' => true,
        b'O' => false,
        _ => return None,
    };
    Some((is_input, &rest[1..]))
}

fn set_side_text(slot: &mut InOut<String>, rest: &str) -> bool {
    let Some((side, value)) = split_side(rest) else {
        return false;
    };
    slot.set_text(side, video(value))
}

/// A video value. `---` means that there is no signal.
fn video(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|value| !matches!(*value, "" | "---"))
}

/// Two digits, one for the input and one for the output.
fn digit_pair(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    (text.len() == 2 && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.split_at(1))
}

/// Text of an audio event: it can be padded, and `Unknown` means none.
fn audio_text(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|value| !matches!(*value, "" | "Unknown"))
}

/// An audio sampling rate. With the `serde` feature it is stored as Hz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct SamplingRate {
    hz: u32,
}

impl SamplingRate {
    /// A rate in Hz. A rate of zero is not read by the parse functions.
    #[must_use]
    pub const fn from_hz(hz: u32) -> Self {
        Self { hz }
    }

    /// The rate in Hz, for example `44100`.
    #[must_use]
    pub const fn hz(self) -> u32 {
        self.hz
    }

    /// The rate in kHz as text without the unit, for example `44.1` or `48`.
    /// [`Display`](fmt::Display) of the rate adds ` kHz` to it.
    #[must_use]
    pub const fn khz_text(self) -> KhzText {
        KhzText(self)
    }

    /// Reads the code of a telnet event in kHz: `441` is 44.1 kHz, `176` is
    /// 176.4 kHz, and `48K` is 48 kHz. Other codes are read as kHz; no spec
    /// gives the codes of 88.2 and 352.8 kHz. `None` for `NON`, an empty
    /// text and a text that is not a rate.
    #[must_use]
    pub fn from_telnet(code: &str) -> Option<Self> {
        let code = code.trim();
        let code = code.strip_suffix('K').unwrap_or(code);
        match code {
            "441" => Some(Self::from_hz(44_100)),
            "176" => Some(Self::from_hz(176_400)),
            _ => Self::from_khz(code),
        }
    }

    /// Reads the text of an `AppCommand` answer, for example `44.1 kHz`.
    /// `None` for a text that is not a rate.
    #[must_use]
    pub fn from_answer(text: &str) -> Option<Self> {
        let text = text.trim();
        Self::from_khz(text.strip_suffix("kHz").unwrap_or(text).trim_end())
    }

    /// Reads a rate in kHz with up to three digits after the point, for
    /// example `44.1`. `None` for zero, for text that is not digits with at
    /// most one point, and for a point without digits on both sides.
    fn from_khz(text: &str) -> Option<Self> {
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        if whole.is_empty()
            || text.ends_with('.')
            || fraction.len() > 3
            || !text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            return None;
        }
        let mut hz = whole.parse::<u32>().ok()?.checked_mul(1000)?;
        let mut scale = 100;
        for digit in fraction.bytes() {
            if !digit.is_ascii_digit() {
                return None;
            }
            hz = hz.checked_add(u32::from(digit - b'0') * scale)?;
            scale /= 10;
        }
        (hz != 0).then_some(Self::from_hz(hz))
    }
}

impl fmt::Display for SamplingRate {
    /// Writes the rate in kHz, for example `44.1 kHz`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} kHz", self.khz_text())
    }
}

/// The number of a [`SamplingRate`] in kHz, without the unit. See
/// [`SamplingRate::khz_text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KhzText(SamplingRate);

impl fmt::Display for KhzText {
    /// Writes the number in kHz, for example `44.1`. Zeros at the end of
    /// the fraction are left out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = self.0.hz / 1000;
        let mut fraction = self.0.hz % 1000;
        if fraction == 0 {
            return write!(f, "{whole}");
        }
        let mut width = 3;
        while fraction.is_multiple_of(10) {
            fraction /= 10;
            width -= 1;
        }
        write!(f, "{whole}.{fraction:0width$}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::Reading;

    const SDR_PAGE: &[u8] = include_bytes!("../tests/data/xml/AVC-A10H-web-video-signal.xml");
    const HDR10_PAGE: &[u8] =
        include_bytes!("../tests/data/xml/AVC-A10H-web-video-signal-hdr10.xml");

    fn page(body: &[u8]) -> VideoSignalPage {
        VideoSignalPage::parse(body).unwrap()
    }

    fn ss(signal: &mut SignalState, text: &str) -> bool {
        signal.apply_ss(text)
    }

    #[test]
    fn a_grid_counts_the_active_channels_by_kind() {
        let cells = [
            ("FL", Some(2)),
            ("FR", Some(2)),
            ("C", Some(2)),
            ("SL", Some(2)),
            ("SR", Some(2)),
            ("SW", Some(2)),
            ("LFE", Some(2)),
            ("TFL", Some(2)),
            ("TFR", Some(2)),
            // Not active.
            ("SBL", Some(1)),
            ("SBR", None),
            // Not channels.
            ("EXT", Some(2)),
            ("", Some(2)),
        ];
        let layout = ChannelLayout::from_grid(cells.into_iter()).unwrap();
        assert_eq!((layout.bed, layout.lfe, layout.immersive), (5, 2, 2));
        assert_eq!(layout.to_string(), "5.2.2");
        assert_eq!(
            ChannelLayout::from_grid([("FL", Some(1)), ("EXT", Some(2))].into_iter()),
            None
        );
        assert_eq!(ChannelLayout::from_grid(std::iter::empty()), None);
    }

    #[test]
    fn video_events() {
        let mut signal = SignalState::default();
        assert!(ss(&mut signal, "INFSIGRES I4K50"));
        assert!(ss(&mut signal, "INFSIGRES O1080p60"));
        assert!(!ss(&mut signal, "INFSIGRES I4K50"));
        assert_eq!(signal.video.input.as_deref(), Some("4K50"));
        assert_eq!(signal.video.output.as_deref(), Some("1080p60"));
        // Some receivers write a space after the letter.
        assert!(ss(&mut signal, "INFSIGRES I 4K60"));
        assert_eq!(signal.video.input.as_deref(), Some("4K60"));
        // No signal.
        assert!(ss(&mut signal, "INFSIGRES I---"));
        assert_eq!(signal.video.input, None);
        // The other event has the same values.
        assert!(signal.apply_sy("SDVIN 4K50"));
        assert!(signal.apply_sy("SDVOUT 4K24"));
        assert_eq!(signal.video.input.as_deref(), Some("4K50"));
        assert_eq!(signal.video.output.as_deref(), Some("4K24"));
        assert!(!signal.apply_sy("SDVIN 4K50"));
    }

    #[test]
    fn hdr_and_frl_events() {
        let mut signal = SignalState::default();
        assert!(ss(&mut signal, "INFSIGHDR IHDR10"));
        assert!(ss(&mut signal, "INFSIGHDR OHDR10"));
        assert!(ss(&mut signal, "INFSIGHDR O---"));
        assert_eq!(signal.hdr.input.as_deref(), Some("HDR10"));
        assert_eq!(signal.hdr.output, None);
        assert!(ss(&mut signal, "INFSIGFRL I 24G"));
        assert!(ss(&mut signal, "INFSIGFRL O 24G"));
        assert!(ss(&mut signal, "INFSIGFRL O---"));
        assert_eq!(signal.max_frl.input.as_deref(), Some("24G"));
        assert_eq!(signal.max_frl.output, None);
    }

    #[test]
    fn pixel_depth_color_space_and_bt2020() {
        let mut signal = SignalState::default();
        assert!(ss(&mut signal, "INFSIGPIX 12"));
        assert_eq!(signal.pixel_depth.input, Some(PixelDepth::Bits8));
        assert_eq!(signal.pixel_depth.output, Some(PixelDepth::Bits10));
        assert!(ss(&mut signal, "INFSIGCOS 28"));
        assert_eq!(signal.color_space.input, Some(ColorSpace::Yuv444));
        assert_eq!(signal.color_space.output, Some(ColorSpace::Yuv420));
        assert!(ss(&mut signal, "INFSIGECI 01"));
        assert_eq!(signal.bt2020.input, Some(false));
        assert_eq!(signal.bt2020.output, Some(true));
        assert!(!ss(&mut signal, "INFSIGECI 01"));
        // A digit that is not known makes the value unknown.
        assert!(ss(&mut signal, "INFSIGCOS 47"));
        assert_eq!(signal.color_space.input, None);
        assert_eq!(signal.color_space.output, None);
        // Text that is not two digits changes nothing.
        let before = signal.clone();
        for text in [
            "INFSIGPIX",
            "INFSIGPIX 1",
            "INFSIGPIX 123",
            "INFSIGPIX ab",
            "INFSIGECI 0x",
        ] {
            assert!(!ss(&mut signal, text), "{text}");
        }
        assert_eq!(signal, before);
    }

    #[test]
    fn effective_pixel_depth_fills_or_clears_unknown() {
        use PixelDepth::{Bits8, Bits12, Unknown};
        let cases = [
            ("INFSIGRES I1080p25", "INFSIGPIX 03", Some(Bits12)),
            ("INFSIGRES I4K24", "INFSIGPIX 01", Some(Bits8)),
            ("INFSIGRES I1080p50", "INFSIGPIX 31", Some(Bits12)),
            // No input signal: no value, as on the web page.
            ("INFSIGRES I---", "INFSIGPIX 01", None),
            ("INFSIGRES I---", "INFSIGPIX 00", None),
            // Nothing to take: both are unknown.
            ("INFSIGRES I1080p25", "INFSIGPIX 00", Some(Unknown)),
        ];
        for (resolution, depth, expected) in cases {
            let mut signal = SignalState::default();
            ss(&mut signal, resolution);
            ss(&mut signal, "INFSIGRES O1080p60");
            ss(&mut signal, depth);
            let effective = signal.effective_pixel_depth();
            assert_eq!(effective.input, expected, "{resolution} {depth}");
            assert_eq!(
                effective.output, signal.pixel_depth.output,
                "{resolution} {depth}"
            );
        }
        // No output signal: no output value.
        let mut signal = SignalState::default();
        ss(&mut signal, "INFSIGRES I1080p25");
        ss(&mut signal, "INFSIGPIX 30");
        assert_eq!(
            signal.effective_pixel_depth(),
            InOut {
                input: Some(Bits12),
                output: None
            }
        );
        // The raw value is kept.
        let mut signal = SignalState::default();
        ss(&mut signal, "INFSIGRES I1080p25");
        ss(&mut signal, "INFSIGPIX 03");
        assert_eq!(signal.pixel_depth.input, Some(Unknown));
        assert_eq!(
            SignalState::default().effective_pixel_depth(),
            InOut::default()
        );
    }

    #[test]
    fn video_color_adds_bt2020() {
        let cases: [(&[&str], Option<&str>, Option<&str>); 14] = [
            (&["INFSIGCOS 22"], Some("4:4:4"), Some("4:4:4")),
            // A receiver without `SSINFSIGECI`: HDR means BT.2020.
            (
                &["INFSIGCOS 22", "INFSIGHDR IHDR10"],
                Some("4:4:4/BT.2020"),
                Some("4:4:4"),
            ),
            (
                &["INFSIGCOS 11", "INFSIGHDR IDolby Vision"],
                Some("4:2:2/BT.2020"),
                Some("4:2:2"),
            ),
            // A receiver with `SSINFSIGECI`: HDR alone does not mean BT.2020.
            (
                &["INFSIGECI 00", "INFSIGCOS 33", "INFSIGHDR IDolby Vision"],
                Some("RGB"),
                Some("RGB"),
            ),
            (&["INFSIGCOS 03"], None, Some("RGB")),
            (
                &["INFSIGCOS 11", "INFSIGHDR IDolby Vision", "INFSIGECI 55"],
                Some("4:2:2/BT.2020"),
                Some("4:2:2/BT.2020"),
            ),
            (&["INFSIGCOS 33", "INFSIGECI 00"], Some("RGB"), Some("RGB")),
            // Each side follows its own digit.
            (
                &["INFSIGCOS 22", "INFSIGECI 50"],
                Some("4:4:4/BT.2020"),
                Some("4:4:4"),
            ),
            (
                &["INFSIGCOS 22", "INFSIGECI 05"],
                Some("4:4:4"),
                Some("4:4:4/BT.2020"),
            ),
            // `9` is 4:2:2 with BT.2020.
            (
                &["INFSIGCOS 99"],
                Some("4:2:2/BT.2020"),
                Some("4:2:2/BT.2020"),
            ),
            (
                &["INFSIGCOS 99", "INFSIGCOS 11"],
                Some("4:2:2"),
                Some("4:2:2"),
            ),
            (
                &["INFSIGCOS 99", "INFSIGHDR IDolby Vision", "INFSIGCOS 11"],
                Some("4:2:2/BT.2020"),
                Some("4:2:2"),
            ),
            // A new signal turns BT.2020 off until telnet says it again.
            (
                &["INFSIGCOS 22", "INFSIGECI 55", "INFSIGRES I1080p50"],
                Some("4:4:4"),
                Some("4:4:4/BT.2020"),
            ),
            (
                &[
                    "INFSIGCOS 22",
                    "INFSIGECI 55",
                    "INFSIGHDR O---",
                    "INFSIGHDR OHDR10",
                ],
                Some("4:4:4/BT.2020"),
                Some("4:4:4"),
            ),
        ];
        for (events, input, output) in cases {
            let mut signal = SignalState::default();
            for event in events {
                ss(&mut signal, event);
            }
            let color = signal.video_color();
            assert_eq!(
                color.input.map(|c| c.to_string()).as_deref(),
                input,
                "{events:?}"
            );
            assert_eq!(
                color.output.map(|c| c.to_string()).as_deref(),
                output,
                "{events:?}"
            );
        }
        assert_eq!(SignalState::default().video_color(), InOut::default());
    }

    #[test]
    fn bt2020_turns_off_when_the_signal_changes() {
        let both = |input, output| InOut { input, output };
        let off = |signal: &SignalState| {
            let color = signal.video_color();
            (
                color.input.map(|c| c.bt2020),
                color.output.map(|c| c.bt2020),
            )
        };
        let mut signal = SignalState::default();
        assert!(ss(&mut signal, "INFSIGRES I4K50"));
        assert_eq!(signal.bt2020.input, None);
        // Before the first `SSINFSIGECI`, nothing is asked.
        ss(&mut signal, "INFSIGCOS 11");
        assert!(!signal.needs_colorimetry_query());
        ss(&mut signal, "INFSIGECI 55");
        assert_eq!(signal.bt2020, both(Some(true), Some(true)));
        assert!(!signal.needs_colorimetry_query());
        // The same value again changes nothing.
        assert!(!ss(&mut signal, "INFSIGCOS 11"));
        assert_eq!(signal.bt2020.input, Some(true));
        // A change makes it not known: it reads as off and is asked again.
        assert!(signal.apply_sy("SDVOUT 4K24"));
        assert_eq!(signal.bt2020, both(Some(true), None));
        assert_eq!(off(&signal), (Some(true), Some(false)));
        assert!(signal.needs_colorimetry_query());
        ss(&mut signal, "INFSIGECI 55");
        assert!(!signal.needs_colorimetry_query());
        assert!(signal.apply_appcommand(Field::VideoSignalIn, Some("1080p60")));
        assert_eq!(signal.bt2020.input, None);
        assert!(signal.needs_colorimetry_query());
        // No color space: nothing to ask for that side.
        ss(&mut signal, "INFSIGCOS 01");
        assert_eq!(signal.color_space.input, None);
        assert!(!signal.needs_colorimetry_query());
        // The SDR page after the HDR10 page turns it off.
        let (hdr10, sdr) = (page(HDR10_PAGE), page(SDR_PAGE));
        assert!(signal.apply_video_page(&hdr10));
        assert_eq!(signal.bt2020, both(Some(true), Some(true)));
        assert!(signal.apply_video_page(&sdr));
        assert_eq!(signal.bt2020, both(None, None));
        assert_eq!(off(&signal), (Some(false), Some(false)));
        assert!(!signal.apply_video_page(&sdr));
    }

    #[test]
    fn a_page_alone_turns_bt2020_off_after_a_change() {
        let mut signal = SignalState::default();
        signal.apply_video_page(&page(HDR10_PAGE));
        signal.apply_video_page(&page(SDR_PAGE));
        let color = signal.video_color();
        assert_eq!(color.input.unwrap().to_string(), "4:4:4");
        // Telnet `SSINFSIGECI` was not seen, so it is not asked.
        assert!(!signal.needs_colorimetry_query());
    }

    #[test]
    fn audio_events() {
        let mut signal = SignalState::default();
        assert!(signal.apply_sy("SDA PCM                  "));
        assert!(signal.apply_sy("SMI Stereo"));
        assert_eq!(signal.audio_signal.as_deref(), Some("PCM"));
        assert_eq!(signal.audio_sound.as_deref(), Some("Stereo"));
        assert!(!signal.apply_sy("SDA PCM"));
        assert!(signal.apply_sy("SDA Unknown"));
        assert_eq!(signal.audio_signal, None);
        assert!(signal.apply_sy("HDMIDIAGMAXRES NO"));
        assert_eq!(signal.max_hdmi_resolution, Some(MaxHdmiResolution::NoLimit));
        assert!(!signal.apply_sy("HDMIDIAGMAXRES NO"));
        assert!(signal.apply_sy("HDMIDIAGMAXRES 4K18G"));
        assert_eq!(
            signal.max_hdmi_resolution,
            Some(MaxHdmiResolution::K4Gbps18)
        );
        assert!(signal.apply_sy("HDMIDIAGMAXRES 1080P"));
        assert_eq!(
            signal.max_hdmi_resolution.map(MaxHdmiResolution::label),
            Some("1080p")
        );
        // A code that this library does not know clears the value.
        assert!(signal.apply_sy("HDMIDIAGMAXRES 8K40G"));
        assert_eq!(signal.max_hdmi_resolution, None);
    }

    #[test]
    fn sampling_rates() {
        let mut signal = SignalState::default();
        for (text, expected) in [
            ("INFAISFSV 48K", Some(48_000)),
            ("INFAISFSV 441", Some(44_100)),
            ("INFAISFSV 176", Some(176_400)),
            ("INFAISFSV 192", Some(192_000)),
            ("INFAISFSV 96K", Some(96_000)),
            ("INFAISFSV NON", None),
            ("INFAISFSV ", None),
            ("INFAISFSV 4X", None),
            ("INFAISFSV 0", None),
        ] {
            ss(&mut signal, text);
            assert_eq!(
                signal.sampling_rate.map(SamplingRate::hz),
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn sampling_rate_answers_and_text() {
        for (text, expected) in [
            ("48 kHz", Some(48_000)),
            ("44.1kHz", Some(44_100)),
            ("176.4 kHz", Some(176_400)),
            (" 96 ", Some(96_000)),
            ("Unknown", None),
            ("", None),
            ("1.2345", None),
            (".5", None),
            ("4294968 kHz", None),
            ("48. kHz", None),
        ] {
            assert_eq!(
                SamplingRate::from_answer(text).map(SamplingRate::hz),
                expected,
                "{text}"
            );
        }
        assert_eq!(SamplingRate::from_hz(44_100).to_string(), "44.1 kHz");
        assert_eq!(SamplingRate::from_hz(48_000).to_string(), "48 kHz");
        assert_eq!(SamplingRate::from_hz(176_400).to_string(), "176.4 kHz");
        assert_eq!(SamplingRate::from_hz(8_005).to_string(), "8.005 kHz");
        assert_eq!(SamplingRate::from_hz(44_100).khz_text().to_string(), "44.1");
        assert_eq!(SamplingRate::from_hz(192_000).khz_text().to_string(), "192");
        assert_eq!(SamplingRate::from_hz(88_200).khz_text().to_string(), "88.2");
    }

    #[test]
    fn a_long_text_does_not_overflow() {
        // A line can have thousands of positions. Only the first 64 count.
        let long = "2".repeat(8000);
        let layout = |text: &str| ChannelLayout::from_status(text).map(|l| l.to_string());
        assert_eq!(layout(&long).as_deref(), Some("8.1.56"));
        assert_eq!(layout(&long[..64]), layout(&long));
        // The 65th position is not a channel.
        let after = format!("{}2", "0".repeat(64));
        assert_eq!(layout(&after), None);
    }

    #[test]
    fn a_page_index_above_31_is_a_channel() {
        // The web page of a receiver has the index 35 in `InputSignal`.
        let layout = |index: usize| ChannelLayout::from_active([index].into_iter(), false);
        assert_eq!(layout(35).map(|l| l.immersive), Some(1));
        assert_eq!(layout(63).map(|l| l.immersive), Some(1));
        assert_eq!(layout(64), None);
    }

    #[test]
    fn channel_layouts() {
        let layout = |text: &str| ChannelLayout::from_status(text).map(|l| l.to_string());
        assert_eq!(layout("22111111111111000000").as_deref(), Some("2.0"));
        assert_eq!(layout("22222222000000000000").as_deref(), Some("7.1"));
        assert_eq!(layout("22222222022000000000").as_deref(), Some("7.1.2"));
        assert_eq!(layout("22222222000022000000").as_deref(), Some("7.1.3"));
        assert_eq!(layout("22000000000002").as_deref(), Some("2.0.2"));
        assert_eq!(layout("00000000"), None);
        assert_eq!(layout(""), None);
    }

    #[test]
    fn example_status_texts_give_the_channel_layout() {
        // Example texts, padded to 32 positions. Position 13 counts as two
        // channels.
        for (text, expected) in [
            ("00200000", "1.0"),
            ("22000000", "2.0"),
            ("22020000", "2.1"),
            ("22211111111111000000", "3.0"),
            ("20222000", "3.1"),
            ("22112211111111000000", "4.0"),
            ("22022200", "4.1"),
            ("22212211111111000000", "5.0"),
            ("22222211111111000000", "5.1"),
            ("22202220", "6.0"),
            ("22222211211111000000", "6.1"),
            ("22202222", "7.0"),
            ("22222222", "7.1"),
            ("22222211122111000000", "5.1.2"),
            ("22222211111112000000", "5.1.2"),
            ("22222211111112202000", "5.1.4"),
            ("22222222111111000000", "7.1"),
            ("22222222111111220000", "7.1.2"),
            ("22222222122112000000", "7.1.4"),
            ("22222222022000000000000002200000", "7.1.4"),
            ("22222222122112220000", "7.1.6"),
        ] {
            let padded = format!("{text:0<32}");
            let layout = ChannelLayout::from_status(&padded).map(|l| l.to_string());
            assert_eq!(layout.as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn the_web_page_and_the_appcommand_answer_agree_on_the_channels_that_the_page_has() {
        let page = AudioChannelsPage::parse(include_bytes!(
            "../tests/data/xml/AVC-A10H-web-audio-channels-atmos.xml"
        ))
        .unwrap();
        let mut state = crate::State::new(false);
        apply_answer(
            &mut state,
            include_bytes!("../tests/data/xml/AVC-A10H-AppCommand0300-answer-atmos.xml"),
        );
        let channels = &state.device().signal.channels;
        assert_eq!(page.channels.output.as_value(), channels.output.as_ref());
        // The page of an object based stream has a text for the input, and
        // no channels. The answer has the channels of the base layer.
        assert_eq!(page.channels.input, Reading::Empty);
        assert_eq!(channels.input.as_ref().unwrap().to_string(), "7.1");
    }

    #[test]
    fn video_color_from_the_hdr10_page() {
        let mut signal = SignalState::default();
        assert!(signal.apply_video_page(&page(HDR10_PAGE)));
        assert_eq!(signal.bt2020.input, Some(true));
        let color = signal.video_color();
        assert_eq!(color.input.unwrap().to_string(), "4:2:2/BT.2020");
        assert_eq!(color.output.unwrap().to_string(), "4:2:2/BT.2020");
    }

    #[test]
    fn a_partial_video_page_keeps_the_other_values() {
        let mut signal = SignalState::default();
        assert!(signal.apply_video_page(&page(SDR_PAGE)));
        let partial = VideoSignalPage::parse(
            b"<Video><Resolution><Input>1080p60</Input></Resolution></Video>",
        )
        .unwrap();
        assert!(signal.apply_video_page(&partial));
        assert_eq!(signal.video.input.as_deref(), Some("1080p60"));
        assert_eq!(signal.video.output.as_deref(), Some("4K50"));
        assert_eq!(signal.color_space.input, Some(ColorSpace::Yuv444));
        assert_eq!(signal.pixel_depth.output, Some(PixelDepth::Bits8));
        assert_eq!(signal.allm, Some(false));
        assert!(!signal.apply_video_page(&partial));
        // A value that the page has and that has no signal clears it.
        let none = VideoSignalPage::parse(
            b"<Video><Resolution><Output>---</Output></Resolution><ALLM>9</ALLM></Video>",
        )
        .unwrap();
        assert!(signal.apply_video_page(&none));
        assert_eq!(signal.video.input.as_deref(), Some("1080p60"));
        assert_eq!(signal.video.output, None);
        assert_eq!(signal.allm, None);
    }

    #[test]
    fn a_partial_channels_page_keeps_the_other_side() {
        let mut signal = SignalState::default();
        signal.apply_op("INFINS 22000000");
        signal.apply_op("INFASP 22222222");
        let page =
            AudioChannelsPage::parse(b"<Audio><InputSignal>DOLBY</InputSignal></Audio>").unwrap();
        assert!(signal.apply_channels_page(&page));
        assert_eq!(signal.channels.input, None);
        assert_eq!(signal.channels.output.unwrap().to_string(), "7.1");
    }

    #[test]
    fn an_item_with_an_error_does_not_clear_the_channels() {
        use crate::appcommand::Response;
        let mut state = crate::State::new(false);
        apply_answer(
            &mut state,
            include_bytes!("../tests/data/xml/AVC-A10H-AppCommand0300-answer-atmos.xml"),
        );
        let before = state.device().signal.channels.clone();
        assert!(before.input.is_some() && before.output.is_some());
        let response = Response::parse(b"<rx><error>2</error><error>2</error></rx>", 2).unwrap();
        for (is_input, item) in [true, false].into_iter().zip(response.items()) {
            assert!(item.is_error());
            assert_eq!(state.apply_channel_item(is_input, &item), None);
        }
        assert_eq!(state.device().signal.channels, before);
    }

    #[test]
    fn channel_events() {
        let mut signal = SignalState::default();
        assert!(signal.apply_op("INFINS 22000000000000000000"));
        assert!(signal.apply_op("INFASP 22222222000000000000"));
        assert!(!signal.apply_op("INFASP 22222222000000000000"));
        assert_eq!(
            signal.channels.input.map(|l| l.to_string()).as_deref(),
            Some("2.0")
        );
        assert_eq!(
            signal.channels.output.map(|l| l.to_string()).as_deref(),
            Some("7.1")
        );
        // No channel is active.
        assert!(signal.apply_op("INFINS 00000000"));
        assert_eq!(signal.channels.input, None);
        for text in ["", "ALSSET ON", "INFAISFSV 48K"] {
            assert!(!signal.apply_op(text), "{text}");
        }
    }

    #[test]
    fn other_events_change_nothing() {
        let mut signal = SignalState::default();
        for text in ["", "TTR OFF", "INFAISSIG 02", "INFSIGRES", "INFSIGRES X4K"] {
            assert!(!ss(&mut signal, text), "{text}");
        }
        for text in ["", "SVOUT", "HDMIDIAGERR NO", "SMX"] {
            assert!(!signal.apply_sy(text), "{text}");
        }
    }

    /// Applies an answer of `AppCommand0300.xml` in the order of the app
    /// request: input signal, active speakers, video info, audio info.
    fn apply_answer(state: &mut crate::State, body: &[u8]) {
        use crate::Zone;
        use crate::appcommand::{
            GET_ACTIVE_SPEAKER, GET_AUDIO_INFO, GET_AUDYSSEY, GET_INPUT_SIGNAL, GET_VIDEO_INFO,
            Response,
        };
        let commands = [
            GET_INPUT_SIGNAL,
            GET_ACTIVE_SPEAKER,
            GET_VIDEO_INFO,
            GET_AUDIO_INFO,
            GET_AUDYSSEY,
        ];
        let response = Response::parse(body, commands.len()).unwrap();
        for (definition, item) in commands.iter().zip(response.items()) {
            definition.extract(&item, Zone::Main, &mut |field, value| {
                state.apply_field(Zone::Main, field, value);
            });
            if *definition == GET_INPUT_SIGNAL || *definition == GET_ACTIVE_SPEAKER {
                state.apply_channel_item(*definition == GET_INPUT_SIGNAL, &item);
            }
        }
    }

    #[test]
    fn the_appcommand_answer_with_a_dolby_atmos_signal() {
        let mut state = crate::State::new(false);
        apply_answer(
            &mut state,
            include_bytes!("../tests/data/xml/AVC-A10H-AppCommand0300-answer-atmos.xml"),
        );
        let signal = &state.device().signal;
        assert_eq!(signal.video.input.as_deref(), Some("4K50"));
        assert_eq!(signal.video.output.as_deref(), Some("4K50"));
        assert_eq!(signal.audio_signal.as_deref(), Some("Dolby Atmos"));
        assert_eq!(signal.audio_sound.as_deref(), Some("Dolby Atmos"));
        assert_eq!(signal.sampling_rate, Some(SamplingRate::from_hz(48_000)));
        assert_eq!(signal.channels.input.unwrap().to_string(), "7.1");
        assert_eq!(signal.channels.output.unwrap().to_string(), "7.1.4");
    }

    #[test]
    fn the_appcommand_answer_without_a_signal_has_no_values() {
        let mut state = crate::State::new(false);
        apply_answer(
            &mut state,
            include_bytes!("../tests/data/xml/AVC-A10H-AppCommand0300-answer-atmos.xml"),
        );
        apply_answer(
            &mut state,
            include_bytes!("../tests/data/xml/AVC-A10H-AppCommand0300-answer-nosignal.xml"),
        );
        // The second answer clears what the first one set.
        let signal = &state.device().signal;
        assert_eq!(signal.video.input, None);
        assert_eq!(signal.audio_signal, None);
        assert_eq!(signal.sampling_rate, None);
        assert_eq!(signal.channels.input, None);
        assert_eq!(signal.channels.output, None);
    }
}
