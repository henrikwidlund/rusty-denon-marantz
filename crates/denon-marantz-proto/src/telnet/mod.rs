//! Telnet protocol on port 23, without IO.
//!
//! The client writes lines made with [`Command::write_line`]. Bytes from the
//! receiver go through a [`LineDecoder`], and each line through
//! [`Message::parse`].

mod answers;
mod command;
mod decoder;
mod event;
mod probe;
mod query;
mod query_set;
mod speaker;

pub use answers::{AnswerLine, AnswerTracker, Oldest, answer_prefix, answered_query};
pub use command::{Command, MAX_LINE_LEN};
pub use decoder::LineDecoder;
pub use event::{DuplicateFilter, Event, EventZone, Message};
pub use probe::{ProbeConditions, SignalMisses};
pub(crate) use query::is_end;
pub use query::{
    AnswerShape, DEVICE_POWER_QUERY, MAIN_ZONE_POWER_QUERY, PresetStore, Query, QueryGroup,
    SignalPart, after_appcommand_queries, answer_shape, group_queries, has_on_off_line,
    is_list_end, is_list_query, is_query_line, preset_store, queries, query_for_command,
    query_for_text, signal_queries, state_queries,
};
pub use query_set::QuerySet;
pub use speaker::{
    changes_speaker_setting, selects_dirac_slot, selects_main_source, selects_speaker_preset,
    turns_main_zone_on,
};
