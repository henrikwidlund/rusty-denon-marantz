//! Errors of this crate.

/// The value that [`Error::ValueOutOfRange`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Argument {
    /// A range of items.
    Range,
    /// A list of queue ids.
    QueueIds,
    /// The number of a quick select.
    QuickSelect,
    /// The number of a preset.
    Preset,
    /// A volume level.
    Volume,
    /// A volume step.
    VolumeStep,
}

impl Argument {
    /// The name in words, for example `volume step`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Range => "range",
            Self::QueueIds => "queue ids",
            Self::QuickSelect => "quick select",
            Self::Preset => "preset",
            Self::Volume => "volume",
            Self::VolumeStep => "volume step",
        }
    }
}

impl std::fmt::Display for Argument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error of this crate.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Text for a command is empty or has a control character. A line break
    /// would end the command and start a new one.
    #[error("command text is empty or contains a control character")]
    InvalidCommandText,
    /// A value for a command is not valid: a number outside the range that
    /// the CLI accepts, a range that ends before it starts, or an empty list
    /// of queue ids.
    #[error("{what} is out of range")]
    ValueOutOfRange {
        /// The value.
        what: Argument,
    },
    /// A line is not valid JSON or does not have the expected fields.
    ///
    /// The text of the error shows only the line and column: `what` can
    /// quote a part of the line, for example a title or a player name.
    /// `Debug` shows `what`.
    #[error("invalid JSON at line {line}, column {column}")]
    InvalidJson {
        /// What is wrong. It can quote a part of the line.
        what: String,
        /// Line of the problem, starting at 1. It is 0 if not known. For an
        /// error in the payload, it counts from the start of the payload.
        line: usize,
        /// Column of the problem, starting at 1. It is 0 if not known. For an
        /// error in the payload, it counts from the start of the payload.
        column: usize,
    },
    /// The message has no such field.
    #[error("the message has no {field} field")]
    MissingField {
        /// Name of the field.
        field: &'static str,
    },
    /// A field of the message has a value that is not valid.
    #[error("the {field} field has a value that is not valid")]
    InvalidValue {
        /// Name of the field.
        field: &'static str,
    },
    /// The answer has no payload.
    #[error("the answer has no payload")]
    NoPayload,
}

impl Error {
    /// Returns true if the error comes from a value that the caller gave.
    #[must_use]
    pub const fn is_invalid_input(&self) -> bool {
        matches!(
            self,
            Self::InvalidCommandText | Self::ValueOutOfRange { .. }
        )
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::InvalidJson {
            what: error.to_string(),
            line: error.line(),
            column: error.column(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_names_the_value() {
        assert_eq!(Argument::QueueIds.to_string(), "queue ids");
        assert_eq!(
            Error::ValueOutOfRange {
                what: Argument::VolumeStep
            }
            .to_string(),
            "volume step is out of range"
        );
    }

    #[test]
    fn a_json_error_hides_the_line() {
        let error = Error::from(
            serde_json::from_str::<Vec<u8>>(r#""Private Song""#).expect_err("not a list"),
        );
        let Error::InvalidJson { what, .. } = &error else {
            panic!("not a JSON error: {error:?}");
        };
        assert!(what.contains("Private Song"), "{what}");
        assert_eq!(error.to_string(), "invalid JSON at line 1, column 14");
    }
}
