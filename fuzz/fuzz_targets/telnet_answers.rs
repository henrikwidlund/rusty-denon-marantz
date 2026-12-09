//! Written queries and lines from the receiver into the answer tracker.
#![no_main]

use std::borrow::Cow;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use denon_marantz_proto::telnet::{
    AnswerLine, AnswerTracker, Query, answer_prefix, answered_query, is_list_end, is_list_query,
    query_for_command, query_for_text,
};
use denon_marantz_proto::{Brand, DAB_QUERIES, STATION_NAME_QUERY, TUNER_QUERIES};
use libfuzzer_sys::fuzz_target;

/// The query texts of both brands, and the tuner queries that have a longer
/// query or line with the same start.
static KNOWN: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    Query::ALL
        .iter()
        .flat_map(|query| [query.text(Brand::Denon), query.text(Brand::Marantz)])
        .flatten()
        .chain(TUNER_QUERIES)
        .chain(DAB_QUERIES)
        .chain([STATION_NAME_QUERY])
        .collect()
});

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let brand = if first & 1 == 0 {
        Brand::Denon
    } else {
        Brand::Marantz
    };
    let text = String::from_utf8_lossy(rest);
    let mut tracker = AnswerTracker::new(brand);
    let start = Instant::now();
    let mut written = 0_usize;
    let mut last_query = String::new();
    // A line that starts with `>` is a written query, one that starts with `!`
    // a query with a late answer, others come from the receiver. Query `n` is
    // written `n` ms after the start, and a line from the receiver comes at
    // the time of the next write. A line that starts with `<` takes the
    // passed queries that were written in the first half of the time so far,
    // with one of two limits for the pass time. One that starts with `<<`
    // takes all open queries written in that time.
    for line in text.split(['\r', '\n']) {
        let now = start + Duration::from_millis(written as u64);
        if let Some(query) = line.strip_prefix('>') {
            tracker.written(Cow::Owned(query.to_owned()), now);
            query.clone_into(&mut last_query);
            written += 1;
        } else if let Some(rest) = line.strip_prefix('<') {
            let until = start + Duration::from_millis(written as u64 / 2);
            let before = tracker.open().count();
            let oldest = tracker.oldest();
            let passed = tracker.passed();
            assert!(passed <= before);
            assert_eq!(
                oldest.is_some_and(|oldest| oldest.passed.is_some()),
                passed > 0
            );
            if rest.starts_with('<') {
                let taken = tracker.take_written_until(until).count();
                assert!(taken <= before);
                // The passed queries are the first ones that are taken.
                assert_eq!(tracker.passed(), passed.saturating_sub(taken));
                if taken > 0 {
                    assert!(oldest.is_some_and(|oldest| oldest.written <= until));
                }
                // The rest is written after `until`.
                assert!(tracker.oldest().is_none_or(|oldest| oldest.written > until));
            } else {
                // Two limits for the pass time: one never stops a take.
                let limit = if written.is_multiple_of(2) {
                    now
                } else {
                    until
                };
                let taken = tracker.take_passed_until(until, limit).count();
                // Only passed queries are taken, oldest first.
                assert!(taken <= passed);
                assert_eq!(tracker.passed(), passed - taken);
                if taken > 0 {
                    assert!(oldest.is_some_and(|oldest| {
                        oldest.passed.is_some_and(|passed| passed <= limit)
                            && oldest.written <= until
                    }));
                }
                // The rest is not passed, or written after `until`, or passed
                // after `limit`.
                assert!(tracker.oldest().is_none_or(|oldest| {
                    oldest.passed.is_none_or(|passed| passed > limit) || oldest.written > until
                }));
            }
        } else if let Some(query) = line.strip_prefix('!') {
            let passed = tracker.passed();
            tracker.late_answer(Cow::Owned(query.to_owned()));
            assert!(tracker.has_answered() || answer_prefix(query).is_empty());
            // A late answer leaves no query passed.
            let kept = if answer_prefix(query).is_empty() {
                passed
            } else {
                0
            };
            assert_eq!(tracker.passed(), kept);
        } else {
            // A query without text answers nothing.
            assert!(!tracker.answers("?", line));
            // A tuner line with a longer text does not answer the short query.
            for (short, long) in [
                ("TFAN?", "TFANNAME"),
                ("TPAN?", "TPANNAME"),
                ("DA ?", "DADRC"),
                ("DA ?", "DAODR"),
            ] {
                if line.starts_with(long) {
                    assert!(!tracker.answers(short, line), "{line}");
                }
            }
            // With all known queries as candidates, the match is the query
            // that a command line sets.
            assert_eq!(
                answered_query(line, &KNOWN, None).and_then(query_for_text),
                query_for_command(line),
                "{line}"
            );
            if tracker.answers(&last_query, line) {
                let prefix = answer_prefix(&last_query);
                assert!(!prefix.is_empty() && line.starts_with(prefix));
            }
            // The open query with the longest matching prefix: if it answers
            // the line, `line` must take the line as an answer.
            let longest = tracker
                .open()
                .filter(|query| answered_query(line, &[query.as_ref()], Some(brand)).is_some())
                .max_by_key(|query| answer_prefix(query).len());
            let answered = longest.is_some_and(|query| tracker.answers(query, line));
            // The stateless match picks a candidate whose prefix starts the
            // line.
            let open: Vec<&str> = tracker.open().map(AsRef::as_ref).collect();
            // Also candidates without text, which match nothing.
            let mut candidates = open.clone();
            candidates.extend(["?", " ?", last_query.as_str()]);
            for known in [Some(brand), None] {
                if let Some(query) = answered_query(line, &candidates, known) {
                    let prefix = answer_prefix(query);
                    assert!(!prefix.is_empty() && line.starts_with(prefix));
                }
            }
            let pick = answered_query(line, &open, Some(brand)).map(str::to_owned);
            // More known queries can only remove a match, not change it.
            if let Some(query) = answered_query(line, &open, None) {
                assert_eq!(pick.as_deref(), Some(query));
            }
            let open_before: Vec<String> = open.iter().map(|query| (*query).to_owned()).collect();
            // The tracker and the stateless match use one rule.
            if answered {
                assert_eq!(
                    pick.as_deref().map(answer_prefix),
                    longest.map(|query| answer_prefix(query))
                );
            }
            // The end line of an open list that the line answers closes one
            // open query: that list, or another one with the same prefix.
            let closes = tracker
                .open()
                .any(|query| is_list_end(query, line) && tracker.answers(query, line));
            let passed_before = tracker.passed();
            let oldest_before = tracker.oldest();
            let kind = tracker.line(line, now);
            // A passed query was passed at the time of a line, after its
            // write.
            let oldest = tracker.oldest();
            assert!(oldest.is_none_or(|oldest| {
                oldest
                    .passed
                    .is_none_or(|passed| oldest.written <= passed && passed <= now)
            }));
            // An oldest query that stays passed keeps its time. Each write
            // has its own time.
            if let (Some(before), Some(after)) = (oldest_before, oldest)
                && before.written == after.written
                && let (Some(before), Some(after)) = (before.passed, after.passed)
            {
                assert_eq!(before, after);
            }
            // A closed query has the answer prefix of the stateless match.
            let open_after: Vec<&str> = tracker.open().map(AsRef::as_ref).collect();
            if open_after.len() < open_before.len() {
                // The closed query is the oldest open query with the answer
                // prefix of the pick.
                let prefix = pick.as_deref().map(answer_prefix);
                let oldest = open_before
                    .iter()
                    .position(|query| Some(answer_prefix(query)) == prefix);
                let mut expected = open_before.clone();
                expected.remove(oldest.expect("a query with the prefix of the pick"));
                assert_eq!(open_after, expected);
            }
            if closes {
                assert_eq!(tracker.open().count(), open_before.len() - 1);
            }
            // An answer passes the open queries that are older than the
            // answered one, and only those. A line of a list also keeps the
            // queries that were passed before. Other lines keep the count.
            if kind == AnswerLine::Answer {
                let prefix = pick.as_deref().map(answer_prefix);
                let index = open_before
                    .iter()
                    .position(|query| Some(answer_prefix(query)) == prefix)
                    .expect("a query with the prefix of the pick");
                let mut expected = if is_list_query(&open_before[index]) {
                    passed_before.max(index)
                } else {
                    index
                };
                // A closed query that was passed leaves the count.
                if open_after.len() < open_before.len() && index < expected {
                    expected -= 1;
                }
                assert_eq!(tracker.passed(), expected);
            } else {
                assert_eq!(tracker.passed(), passed_before);
            }
            if answered {
                assert_eq!(kind, AnswerLine::Answer);
            }
        }
    }
    let still_open = tracker.open().count();
    assert_eq!(tracker.oldest().is_some(), still_open > 0);
    let open = tracker.take_open().count();
    assert_eq!(open, still_open);
    assert!(open <= written);
    assert!(tracker.is_idle());
    assert_eq!(tracker.oldest(), None);
    tracker.forget_answered();
    assert!(!tracker.has_answered());
});
