//! Written queries and lines from the receiver into the answer tracker.
#![no_main]

use std::borrow::Cow;
use std::sync::LazyLock;

use denon_marantz_proto::Brand;
use denon_marantz_proto::telnet::{
    AnswerLine, AnswerTracker, Query, answer_prefix, answered_query, is_list_end,
    query_for_command, query_for_text,
};
use libfuzzer_sys::fuzz_target;

/// The query texts of both brands.
static KNOWN: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    Query::ALL
        .iter()
        .flat_map(|query| [query.text(Brand::Denon), query.text(Brand::Marantz)])
        .flatten()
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
    let mut written = 0_usize;
    let mut last_query = String::new();
    // A line that starts with `>` is a written query, one that starts with `!`
    // a query with a late answer, others come from the receiver.
    for line in text.split(['\r', '\n']) {
        if let Some(query) = line.strip_prefix('>') {
            tracker.written(Cow::Owned(query.to_owned()));
            query.clone_into(&mut last_query);
            written += 1;
        } else if let Some(query) = line.strip_prefix('!') {
            tracker.late_answer(Cow::Owned(query.to_owned()));
            assert!(tracker.has_answered() || answer_prefix(query).is_empty());
        } else {
            // A query without text answers nothing.
            assert!(!tracker.answers("?", line));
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
            let kind = tracker.line(line);
            // A closed query is the one that the stateless match picks.
            let open_after: Vec<&str> = tracker.open().map(AsRef::as_ref).collect();
            if open_after.len() < open_before.len() {
                let closed = open_before
                    .iter()
                    .zip(open_after.iter().map(Some).chain([None]))
                    .find(|(was, is)| is.is_none_or(|is| *is != was.as_str()))
                    .map(|(was, _)| was.as_str());
                assert_eq!(closed, pick.as_deref());
            }
            if closes {
                assert_eq!(tracker.open().count(), open_before.len() - 1);
            }
            if answered {
                assert_eq!(kind, AnswerLine::Answer);
            }
        }
    }
    let still_open = tracker.open().count();
    let open = tracker.take_open().count();
    assert_eq!(open, still_open);
    assert!(open <= written);
    assert!(tracker.is_idle());
    tracker.forget_answered();
    assert!(!tracker.has_answered());
});
