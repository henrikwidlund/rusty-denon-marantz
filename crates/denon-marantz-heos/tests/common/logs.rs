//! The log output of a test. The test helpers of `denon-marantz` include
//! this file too.

use std::sync::{Arc, Mutex};

/// Collects the log output of a test.
#[derive(Clone, Default)]
pub(crate) struct LogBuffer(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for LogBuffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl LogBuffer {
    /// Collects the logs that `filter` lets through, until the guard is
    /// dropped. Only for a test runtime with one thread: the subscriber is
    /// set for this thread, so tasks on other threads do not use it.
    pub(crate) fn capture(filter: &str) -> (Self, impl Sized) {
        use tracing_subscriber::util::SubscriberInitExt;
        // With only one dispatcher, `tracing` asks the dispatcher of the
        // thread that first logs at a place in the code (a callsite) if that
        // place is on. A test thread without a dispatcher then turns the place
        // off for all threads. A second dispatcher that stays alive stops this.
        static SECOND: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
        SECOND.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::new()));
        let logs = Self::default();
        let writer = logs.clone();
        let guard = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .without_time()
            .with_writer(move || writer.clone())
            .finish()
            .set_default();
        // A thread that starts to register a callsite before the first fmt
        // dispatcher exists can store "off" after the rebuild that the new
        // dispatcher runs. A second rebuild turns such callsites on again.
        tracing::callsite::rebuild_interest_cache();
        (logs, guard)
    }

    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }

    /// The span `name{...}` of the first line, after line `after`, with the
    /// message `message`. `message` can end with fields. A message with more
    /// words after `message` does not match.
    pub(crate) fn span_of(&self, message: &str, after: usize, name: &str) -> String {
        let text = self.text();
        let line = text
            .lines()
            .skip(after)
            .find(|line| has_message(line, message))
            .unwrap_or_else(|| panic!("no line with message {message:?} in:\n{text}"));
        span_in(line, name)
            .unwrap_or_else(|| panic!("no {name} span in: {line}"))
            .to_owned()
    }

    /// Checks that each line after line `after` is in one of `spans`
    /// (values from [`Self::span_of`]).
    pub(crate) fn assert_all_in(&self, after: usize, spans: &[&str]) {
        let text = self.text();
        for line in text.lines().skip(after) {
            assert!(
                spans.iter().any(|span| line.contains(span)),
                "line not in {spans:?}: {line}"
            );
        }
    }

    pub(crate) fn line_count(&self) -> usize {
        self.text().lines().count()
    }
}

/// Splits a log line into its level with spans, and its message with fields.
/// The line is `LEVEL spans: target: message fields`, or
/// `LEVEL target: message fields` without a span. Spans must have fields: a
/// span without fields is not found. `None` if the line has another layout.
fn split_line(line: &str) -> Option<(Option<&str>, &str)> {
    let (spans, after) = match line.find("}: ") {
        Some(end) if !line[..end].contains(": ") => (Some(&line[..=end]), &line[end + 3..]),
        _ => (None, line.trim_start().split_once(' ')?.1),
    };
    let (_, message) = after.split_once(": ")?;
    Some((spans, message))
}

/// Whether the message of a log line is `message`, maybe followed by fields.
fn has_message(line: &str, message: &str) -> bool {
    split_line(line).is_some_and(|(_, line_message)| {
        line_message.strip_prefix(message).is_some_and(|rest| {
            rest.is_empty()
                || rest.strip_prefix(' ').is_some_and(|rest| {
                    rest.split(' ')
                        .next()
                        .is_some_and(|field| field.contains('='))
                })
        })
    })
}

/// The `name{...}` span of a log line. With nested spans of the same name,
/// the outer one.
fn span_in<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let spans = split_line(line)?.0?;
    let open = format!("{name}{{");
    // The name starts after the level or after the span before it.
    let (start, _) = spans.match_indices(&open).find(|&(start, _)| {
        matches!(
            spans.as_bytes().get(start.wrapping_sub(1)),
            Some(b' ' | b':')
        )
    })?;
    let end = start + spans[start..].find('}')?;
    Some(&spans[start..=end])
}
