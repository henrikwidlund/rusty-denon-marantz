//! Which written queries the receiver has answered.
//!
//! Telnet has no request ids, and the receiver sends every answer to every
//! connection. So a line answers the open query whose text it starts with. If
//! several match, the longest text wins, also among the queries that are not
//! open: `MSQUICK0` answers `MSQUICK ?`, not `MS?`. A picture mode line such
//! as `PVSTD` answers only `PV?`. A list answer is open until its `END` line.
//!
//! The receiver answers queries in the order that they were written. So when
//! a query is answered, the open queries that were written before it are
//! passed: the receiver has handled them and sent no answer.

use std::borrow::Cow;
use std::time::Instant;

use super::query::{answer_prefix_limit, is_end, is_list_query, known_answer_prefixes};
use crate::brand::Brand;

/// What a line from the receiver means for the written queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AnswerLine {
    /// The line answers an open query, or is a line of an open list.
    Answer,
    /// The line belongs to a query that was answered before, for example the
    /// second line of `TR?`.
    Related,
    /// The line has nothing to do with the written queries.
    Other,
}

/// Keeps the queries that are written and not answered yet.
#[derive(Debug, Clone)]
pub struct AnswerTracker {
    brand: Brand,
    /// Oldest first.
    open: Vec<Open>,
    /// The number of open queries at the start of `open` that are passed.
    passed: usize,
    /// Queries answered since the last [`AnswerTracker::forget_answered`].
    answered: Vec<Cow<'static, str>>,
}

/// The oldest open query, see [`AnswerTracker::oldest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Oldest {
    /// When it was written.
    pub written: Instant,
    /// A line came for an open query that was written after it.
    pub passed: bool,
}

#[derive(Debug, Clone)]
struct Open {
    query: Cow<'static, str>,
    list: bool,
    written: Instant,
}

impl AnswerTracker {
    /// A tracker for the queries of this brand.
    #[must_use]
    pub const fn new(brand: Brand) -> Self {
        Self {
            brand,
            open: Vec::new(),
            passed: 0,
            answered: Vec::new(),
        }
    }

    /// The query was written at `at`. It is open until a line answers it.
    /// Write times must not go back. A query that is only `?` asks nothing
    /// and is not kept.
    pub fn written(&mut self, query: Cow<'static, str>, at: Instant) {
        if answer_prefix(&query).is_empty() {
            return;
        }
        debug_assert!(self.open.last().is_none_or(|last| last.written <= at));
        let list = is_list_query(&query);
        self.open.push(Open {
            query,
            list,
            written: at,
        });
    }

    /// Checks a line from the receiver. It closes the open query that it
    /// answers. A list closes on its `END` line. A line of a longer query
    /// that was answered since the last [`AnswerTracker::forget_answered`]
    /// closes nothing. If several open queries have the same answer prefix,
    /// the line answers the oldest. The open queries that were written before
    /// the query that the line belongs to are passed.
    pub fn line(&mut self, line: &str) -> AnswerLine {
        let open = self.open.iter().map(|open| open.query.as_ref());
        if let Some(index) = best_match(line, open, Some(self.brand)) {
            let prefix = answer_prefix(&self.open[index].query);
            let len = prefix.len();
            if !self.longer_answered(line, len) {
                // The oldest query with the same answer prefix.
                let index = self.open[..index]
                    .iter()
                    .position(|other| answer_prefix(&other.query) == prefix)
                    .unwrap_or(index);
                let open = &self.open[index];
                self.passed = self.passed.max(index);
                if !open.list || is_end(&line[len..]) {
                    let open = self.open.remove(index);
                    if index < self.passed {
                        self.passed -= 1;
                    }
                    self.note_answered(open.query);
                }
                return AnswerLine::Answer;
            }
        }
        let related = self.answered.iter().any(|query| {
            let prefix = answer_prefix(query);
            belongs_to(line, prefix) && !self.longer_known(line, prefix.len())
        });
        if related {
            AnswerLine::Related
        } else {
            AnswerLine::Other
        }
    }

    /// True if `line` answers `query`, also when the query is not open. The
    /// line must start with the answer prefix of the query. A picture mode
    /// line such as `PVSTD` answers only `PV?`. It must not match a known
    /// query with a longer answer prefix, or one of the longer tuner line
    /// starts `TFANNAME`, `TPANNAME`, `DADRC` and `DAODR`, which count for
    /// both brands. It must not match an open query, or a query answered
    /// since the last [`AnswerTracker::forget_answered`], with a longer
    /// answer prefix. A query without text answers nothing. A list is
    /// answered by its `END` line only.
    #[must_use]
    pub fn answers(&self, query: &str, line: &str) -> bool {
        let prefix = answer_prefix(query);
        if !belongs_to(line, prefix) {
            return false;
        }
        let rest = &line[prefix.len()..];
        !prefix.is_empty()
            && !self.longer_known(line, prefix.len())
            && !self
                .open
                .iter()
                .map(|open| &open.query)
                .chain(&self.answered)
                .any(|other| {
                    let other = answer_prefix(other);
                    other.len() > prefix.len() && belongs_to(line, other)
                })
            && (!is_list_query(query) || is_end(rest))
    }

    /// Notes that a line answered `query` after it stopped being open. Call
    /// it before [`AnswerTracker::line`] for the same line. Until
    /// [`AnswerTracker::forget_answered`], the lines of `query` are
    /// [`AnswerLine::Related`] and do not answer a shorter query. A query that
    /// is only `?` is not kept.
    pub fn late_answer(&mut self, query: Cow<'static, str>) {
        if !answer_prefix(&query).is_empty() {
            self.note_answered(query);
        }
    }

    /// Keeps an answered query once, so the list does not grow while the
    /// same queries are asked again and again.
    fn note_answered(&mut self, query: Cow<'static, str>) {
        if !self.answered.contains(&query) {
            self.answered.push(query);
        }
    }

    /// True if no written query waits for its answer.
    #[must_use]
    pub const fn is_idle(&self) -> bool {
        self.open.is_empty()
    }

    /// True if some queries were answered since the last
    /// [`AnswerTracker::forget_answered`].
    #[must_use]
    pub const fn has_answered(&self) -> bool {
        !self.answered.is_empty()
    }

    /// The open queries, oldest first. They stay open.
    pub fn open(&self) -> impl Iterator<Item = &Cow<'static, str>> {
        self.open.iter().map(|open| &open.query)
    }

    /// The oldest open query. `None` if no query is open. If any open query
    /// is passed, the oldest one is.
    #[must_use]
    pub fn oldest(&self) -> Option<Oldest> {
        self.open.first().map(|open| Oldest {
            written: open.written,
            passed: self.passed > 0,
        })
    }

    /// The number of open queries, oldest first, that are passed: a line
    /// came for an open query that was written after them.
    #[must_use]
    pub const fn passed(&self) -> usize {
        self.passed
    }

    /// Removes the open queries and gives them, oldest first. Use it when the
    /// receiver was quiet for so long that they are not answered.
    pub fn take_open(&mut self) -> impl Iterator<Item = Cow<'static, str>> + '_ {
        self.passed = 0;
        self.open.drain(..).map(|open| open.query)
    }

    /// Removes the passed queries that were written at or before `until` and
    /// gives them, oldest first. Use it when they are not answered.
    pub fn take_passed_until(
        &mut self,
        until: Instant,
    ) -> impl Iterator<Item = Cow<'static, str>> + '_ {
        self.take_until(until, self.passed)
    }

    /// Removes the open queries that were written at or before `until` and
    /// gives them, oldest first. Use it when they are not answered.
    pub fn take_written_until(
        &mut self,
        until: Instant,
    ) -> impl Iterator<Item = Cow<'static, str>> + '_ {
        self.take_until(until, self.open.len())
    }

    /// Removes the queries among the first `limit` open ones that were
    /// written at or before `until`.
    fn take_until(
        &mut self,
        until: Instant,
        limit: usize,
    ) -> impl Iterator<Item = Cow<'static, str>> + '_ {
        let count = self.open[..limit]
            .iter()
            .take_while(|open| open.written <= until)
            .count();
        self.passed = self.passed.saturating_sub(count);
        self.open.drain(..count).map(|open| open.query)
    }

    /// Forgets the answered queries, so that their lines are
    /// [`AnswerLine::Other`] again.
    pub fn forget_answered(&mut self) {
        self.answered.clear();
    }

    /// Forgets everything, for a new connection.
    pub fn clear(&mut self) {
        self.open.clear();
        self.passed = 0;
        self.answered.clear();
    }

    /// True if a query that was answered, with a longer answer prefix than
    /// `len`, matches the line.
    fn longer_answered(&self, line: &str, len: usize) -> bool {
        self.answered.iter().any(|query| {
            let prefix = answer_prefix(query);
            prefix.len() > len && belongs_to(line, prefix)
        })
    }

    /// True if a known query with a longer text than `len` matches the line.
    fn longer_known(&self, line: &str, len: usize) -> bool {
        longer_known(line, len, Some(self.brand))
    }
}

/// Finds the query that `line` answers among `candidates`: the one with the
/// longest answer prefix (see [`answer_prefix`]) that the line starts with.
/// `MSQUICK0` answers `MSQUICK ?`, not `MS?`.
///
/// Gives `None` if no candidate matches, or if a known query that is not a
/// candidate matches the line with a longer answer prefix: `MSQUICK0`
/// answers none of `["MS?"]` for a Denon receiver or with `None`. The known
/// queries are those of `brand`, or of both brands if it is `None`. The
/// longer tuner line starts `TFANNAME`, `TPANNAME`, `DADRC` and `DAODR` count
/// as known for both brands. A candidate without text, such as `?`, matches
/// nothing. Each line of a list matches its query; see
/// [`is_list_end`](super::is_list_end) for the end line. If several
/// candidates have the same answer prefix, the last one is given. A picture
/// mode line such as `PVSTD` answers `PV?`, not `PVST ?`, as in
/// [`query_for_command`](super::query_for_command).
#[must_use]
pub fn answered_query<'a, S: AsRef<str>>(
    line: &str,
    candidates: &'a [S],
    brand: Option<Brand>,
) -> Option<&'a str> {
    best_match(line, candidates.iter().map(AsRef::as_ref), brand)
        .map(|index| candidates[index].as_ref())
}

/// The index of the query that `line` answers, see [`answered_query`].
fn best_match<'a>(
    line: &str,
    candidates: impl Iterator<Item = &'a str>,
    brand: Option<Brand>,
) -> Option<usize> {
    let (index, len) = candidates
        .map(answer_prefix)
        .enumerate()
        .filter(|(_, prefix)| !prefix.is_empty() && belongs_to(line, prefix))
        .map(|(index, prefix)| (index, prefix.len()))
        .max_by_key(|(_, len)| *len)?;
    (!longer_known(line, len, brand)).then_some(index)
}

/// True if a known query of `brand`, or of both brands if it is `None`, with
/// an answer prefix longer than `len` matches the line.
fn longer_known(line: &str, len: usize, brand: Option<Brand>) -> bool {
    known_answer_prefixes(brand).any(|prefix| prefix.len() > len && belongs_to(line, prefix))
}

/// True if `line` starts with the answer prefix `prefix` and can belong to
/// it. A picture mode line such as `PVSTD` belongs to `PV`, not to `PVST`.
fn belongs_to(line: &str, prefix: &str) -> bool {
    line.starts_with(prefix) && prefix.len() <= answer_prefix_limit(line)
}

/// The text that the answer to a query starts with: the query without its
/// `?` and the space before it.
#[must_use]
pub fn answer_prefix(query: &str) -> &str {
    query.trim_end().trim_end_matches('?').trim_end()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telnet::{Query, query_for_command, query_for_text};

    fn tracker(queries: &[&'static str]) -> AnswerTracker {
        let mut tracker = AnswerTracker::new(Brand::Denon);
        for query in queries {
            tracker.written(Cow::Borrowed(query), Instant::now());
        }
        tracker
    }

    #[test]
    fn a_line_answers_its_query() {
        let mut tracker = tracker(&["MNMEN?", "PSCINEMA EQ. ?"]);
        assert_eq!(tracker.line("PSCINEMA EQ.OFF"), AnswerLine::Answer);
        assert_eq!(tracker.line("MVMAX 98"), AnswerLine::Other);
        assert!(!tracker.is_idle());
        assert_eq!(tracker.line("MNMEN OFF"), AnswerLine::Answer);
        assert!(tracker.is_idle());
    }

    #[test]
    fn the_longest_known_query_wins() {
        let mut tracker = tracker(&["MS?", "PSIMAX ?", "Z2?"]);
        // Lines of other known queries do not answer the short ones.
        for line in ["MSQUICK0", "PSIMAXSWM AUTO", "Z2MUOFF", "Z2CVFL 50"] {
            assert_eq!(tracker.line(line), AnswerLine::Other, "{line}");
        }
        assert_eq!(tracker.line("MSDOLBY ATMOS"), AnswerLine::Answer);
        assert_eq!(tracker.line("PSIMAX AUTO"), AnswerLine::Answer);
        assert_eq!(tracker.line("Z2ON"), AnswerLine::Answer);
        assert!(tracker.is_idle());
    }

    #[test]
    fn a_tuner_line_with_a_longer_text_does_not_answer_the_short_query() {
        let mut tracker = tracker(&["TFAN?", "TPAN?", "DA ?"]);
        for line in ["TFANNAME BBC R4", "TPANNAME BBC R4", "DADRC HLF", "DAODR 1"] {
            assert_eq!(tracker.line(line), AnswerLine::Other, "{line}");
        }
        assert_eq!(tracker.line("TFAN009040"), AnswerLine::Answer);
        assert_eq!(tracker.line("TPAN01"), AnswerLine::Answer);
        assert_eq!(tracker.line("DAST 1"), AnswerLine::Answer);
        assert!(tracker.is_idle());
    }

    #[test]
    fn a_query_answered_again_is_kept_once() {
        let mut tracker = tracker(&[]);
        for _ in 0..3 {
            tracker.written(Cow::Borrowed("MV?"), Instant::now());
            assert_eq!(tracker.line("MV50"), AnswerLine::Answer);
            tracker.late_answer(Cow::Borrowed("MU?"));
        }
        assert_eq!(tracker.answered, ["MV?", "MU?"]);
    }

    #[test]
    fn the_longest_open_query_wins() {
        let mut tracker = tracker(&["PSDEL ?", "PSDELAY ?"]);
        assert_eq!(tracker.line("PSDELAY 000"), AnswerLine::Answer);
        assert_eq!(tracker.take_open().collect::<Vec<_>>(), ["PSDEL ?"]);
    }

    #[test]
    fn a_list_is_open_until_its_end_line() {
        let mut tracker = tracker(&["OPSMLALL ?", "SSAEQLRS ?", "CV?", "Z2CV?"]);
        // `Z2CV?` has no end line.
        assert_eq!(tracker.line("Z2CVFL 50"), AnswerLine::Answer);
        assert_eq!(tracker.line("OPSMLALL MOV011Stereo"), AnswerLine::Answer);
        assert_eq!(tracker.line("OPSMLALL MOV020LEGEND"), AnswerLine::Answer);
        assert_eq!(tracker.line("CVFL 50"), AnswerLine::Answer);
        assert_eq!(tracker.line("CVEND"), AnswerLine::Answer);
        assert_eq!(tracker.line("SSAEQLRSEND"), AnswerLine::Answer);
        assert!(!tracker.is_idle());
        assert_eq!(tracker.line("OPSMLALL END"), AnswerLine::Answer);
        assert!(tracker.is_idle());
    }

    #[test]
    fn later_lines_of_an_answer_are_related() {
        let mut tracker = tracker(&["TR?"]);
        assert_eq!(tracker.line("TR3 ON"), AnswerLine::Answer);
        assert_eq!(tracker.line("TR1 OFF"), AnswerLine::Related);
        tracker.forget_answered();
        assert_eq!(tracker.line("TR2 ON"), AnswerLine::Other);
    }

    #[test]
    fn a_late_answer_keeps_its_lines_from_a_shorter_query() {
        let mut tracker = tracker(&["MS?"]);
        tracker.late_answer(Cow::Borrowed("MSABC ?"));
        assert_eq!(tracker.line("MSABC 2"), AnswerLine::Related);
        assert!(!tracker.answers("MS?", "MSABC 2"));
        assert!(!tracker.is_idle());
        tracker.forget_answered();
        assert_eq!(tracker.line("MSABC 3"), AnswerLine::Answer);
        assert!(tracker.is_idle());
    }

    #[test]
    fn a_line_before_the_write_answers_nothing() {
        let mut tracker = tracker(&[]);
        assert_eq!(tracker.line("MNMEN OFF"), AnswerLine::Other);
        tracker.written(Cow::Borrowed("MNMEN?"), Instant::now());
        assert!(!tracker.is_idle());
    }

    #[test]
    fn a_query_written_twice_needs_two_answers() {
        let mut tracker = tracker(&["SI?", "SI?"]);
        assert_eq!(tracker.line("SIGAME"), AnswerLine::Answer);
        assert!(!tracker.is_idle());
        assert_eq!(tracker.line("SIGAME"), AnswerLine::Answer);
        assert!(tracker.is_idle());
    }

    #[test]
    fn an_answer_passes_the_older_open_queries() {
        let start = Instant::now();
        let ms = std::time::Duration::from_millis;
        let mut tracker = tracker(&[]);
        tracker.written(Cow::Borrowed("CV?"), start);
        tracker.written(Cow::Borrowed("SI?"), start + ms(10));
        tracker.written(Cow::Borrowed("MU?"), start + ms(20));
        tracker.written(Cow::Borrowed("SI?"), start + ms(30));
        tracker.written(Cow::Borrowed("MV?"), start + ms(40));
        assert_eq!(
            tracker.oldest(),
            Some(Oldest {
                written: start,
                passed: false
            })
        );
        // Not passed: nothing is taken.
        assert_eq!(tracker.take_passed_until(start + ms(40)).count(), 0);
        // The oldest `SI?` is answered: `CV?` is passed.
        assert_eq!(tracker.line("SIGAME"), AnswerLine::Answer);
        assert_eq!(
            tracker.oldest(),
            Some(Oldest {
                written: start,
                passed: true
            })
        );
        // `MV?` passes `MU?` and the second `SI?` too.
        assert_eq!(tracker.line("MV50"), AnswerLine::Answer);
        // Only the passed queries written until then are taken.
        let taken: Vec<_> = tracker.take_passed_until(start + ms(20)).collect();
        assert_eq!(taken, ["CV?", "MU?"]);
        assert_eq!(
            tracker.oldest(),
            Some(Oldest {
                written: start + ms(30),
                passed: true
            })
        );
        assert_eq!(tracker.line("SIGAME"), AnswerLine::Answer);
        assert!(tracker.is_idle());
        assert_eq!(tracker.oldest(), None);
    }

    #[test]
    fn a_line_answers_the_oldest_query_with_its_prefix() {
        let mut tracker = tracker(&["MS?", "MS ?", "MU?"]);
        // `MS?` and `MS ?` have the same answer prefix: the oldest is
        // answered, and no query is passed.
        assert_eq!(tracker.line("MSSTEREO"), AnswerLine::Answer);
        assert!(tracker.oldest().is_some_and(|oldest| !oldest.passed));
        assert_eq!(tracker.take_open().collect::<Vec<_>>(), ["MS ?", "MU?"]);
    }

    #[test]
    fn all_queries_written_until_a_time_can_be_taken() {
        let start = Instant::now();
        let ms = std::time::Duration::from_millis;
        let mut tracker = tracker(&[]);
        tracker.written(Cow::Borrowed("CV?"), start);
        tracker.written(Cow::Borrowed("MU?"), start + ms(10));
        tracker.written(Cow::Borrowed("MV?"), start + ms(20));
        assert_eq!(tracker.line("MUOFF"), AnswerLine::Answer);
        let taken: Vec<_> = tracker.take_written_until(start + ms(20)).collect();
        assert_eq!(taken, ["CV?", "MV?"]);
        assert!(tracker.is_idle());
        // The passed count starts again from zero.
        tracker.written(Cow::Borrowed("MU?"), start + ms(30));
        assert_eq!(
            tracker.oldest(),
            Some(Oldest {
                written: start + ms(30),
                passed: false
            })
        );
        tracker.written(Cow::Borrowed("SI?"), start + ms(40));
        assert_eq!(tracker.line("SIGAME"), AnswerLine::Answer);
        assert_eq!(tracker.take_open().collect::<Vec<_>>(), ["MU?"]);
        tracker.written(Cow::Borrowed("MU?"), start + ms(50));
        assert_eq!(
            tracker.oldest(),
            Some(Oldest {
                written: start + ms(50),
                passed: false
            })
        );
    }

    #[test]
    fn an_unknown_query_uses_its_own_text() {
        let mut tracker = tracker(&[]);
        tracker.written(Cow::Owned("SSQSN1 ?".to_owned()), Instant::now());
        assert_eq!(tracker.line("SSQSN1 Movie"), AnswerLine::Answer);
        assert!(tracker.is_idle());
    }

    #[test]
    fn a_query_without_text_is_not_kept() {
        let mut tracker = tracker(&["?", " ?"]);
        assert!(tracker.is_idle());
        assert_eq!(tracker.line("XYZ"), AnswerLine::Other);
    }

    #[test]
    fn open_queries_can_be_read_taken_and_cleared() {
        let mut tracker = tracker(&["PSIMAXSWM ?", "MV?", "OPSMLALL ?"]);
        assert_eq!(tracker.line("MV50"), AnswerLine::Answer);
        assert_eq!(tracker.line("OPSMLALL MOV011Stereo"), AnswerLine::Answer);
        let open = ["PSIMAXSWM ?", "OPSMLALL ?"];
        assert_eq!(tracker.open().collect::<Vec<_>>(), open);
        assert_eq!(tracker.take_open().collect::<Vec<_>>(), open);
        assert!(tracker.is_idle());
        tracker.written(Cow::Borrowed("MU?"), Instant::now());
        tracker.clear();
        assert!(tracker.is_idle());
        assert_eq!(tracker.line("MV51"), AnswerLine::Other);
    }

    #[test]
    fn answers_checks_a_line_without_an_open_query() {
        let empty = tracker(&[]);
        for (query, line, expected) in [
            ("MNMEN?", "MNMEN OFF", true),
            ("PSIMAXSWM ?", "PSIMAXSWM AUTO", true),
            ("MS?", "MSDOLBY ATMOS", true),
            // A longer known query matches the line.
            ("MS?", "MSQUICK0", false),
            ("PSIMAX ?", "PSIMAXSWM AUTO", false),
            ("MNMEN?", "MVMAX 98", false),
            // A list is answered by its end line only.
            ("SSQSNZMA ?", "SSQSNZMAQS1 Night", false),
            ("SSQSNZMA ?", "SSQSNZMA END", true),
            ("CV?", "CVFL 50", false),
            ("CV?", "CVEND", true),
            // A query without text answers nothing.
            ("?", "MV50", false),
            (" ?", "MV50", false),
        ] {
            assert_eq!(empty.answers(query, line), expected, "{query} {line}");
        }
        // It does not close an open query.
        let open = tracker(&["MNMEN?"]);
        assert!(open.answers("MNMEN?", "MNMEN OFF"));
        assert!(!open.is_idle());
        // A longer open query that is not known matches the line.
        let mut raw = tracker(&["MSXYZ ?"]);
        assert!(!raw.answers("MS?", "MSXYZ 1"));
        assert!(raw.answers("MS?", "MSDOLBY ATMOS"));
        // Also after it was answered, for its later lines.
        assert_eq!(raw.line("MSXYZ 1"), AnswerLine::Answer);
        assert!(!raw.answers("MS?", "MSXYZ 2"));
    }

    #[test]
    fn answered_query_takes_the_longest_known_prefix() {
        let candidates = ["MS?", "MSQUICK ?", "PSIMAX ?", "SSQSN1 ?", "?"];
        for (line, brand, expected) in [
            ("MSDOLBY ATMOS", Some(Brand::Denon), Some("MS?")),
            ("MSQUICK0", Some(Brand::Denon), Some("MSQUICK ?")),
            ("PSIMAX AUTO", None, Some("PSIMAX ?")),
            // A longer known query that is not a candidate.
            ("PSIMAXSWM AUTO", Some(Brand::Denon), None),
            ("PSIMAXSWM AUTO", None, None),
            // `MSSMART ?` is a Marantz query only.
            ("MSSMART1", Some(Brand::Denon), Some("MS?")),
            ("MSSMART1", Some(Brand::Marantz), None),
            ("MSSMART1", None, None),
            // An unknown candidate uses its own text.
            ("SSQSN1 Movie", None, Some("SSQSN1 ?")),
            // No candidate, and a candidate without text matches nothing.
            ("MVMAX 98", None, None),
            ("", None, None),
        ] {
            assert_eq!(
                answered_query(line, &candidates, brand),
                expected,
                "{line} {brand:?}"
            );
        }
        let owned = vec![String::from("CV?")];
        assert_eq!(answered_query("CVEND", &owned, None), Some("CV?"));
        // The same answer prefix: the last one is given.
        assert_eq!(
            answered_query("CVFL 50", &["CV?", "CV ?"], None),
            Some("CV ?")
        );
        let none: [&str; 0] = [];
        assert_eq!(answered_query("MV50", &none, None), None);
    }

    #[test]
    fn picture_mode_lines_answer_the_picture_mode_query() {
        let candidates = ["PV?", "PVST ?", "PVBR ?", "PVCN ?"];
        for mode in crate::PictureMode::ALL
            .iter()
            .map(|mode| mode.telnet_code())
            .chain(["CSTM"])
        {
            let line = format!("PV{mode}");
            for brand in [None, Some(Brand::Denon), Some(Brand::Marantz)] {
                assert_eq!(
                    answered_query(&line, &["PV?"], brand),
                    Some("PV?"),
                    "{line}"
                );
                assert_eq!(
                    answered_query(&line, &candidates, brand),
                    Some("PV?"),
                    "{line}"
                );
            }
            let mut tracker = tracker(&["PVST ?", "PV?"]);
            assert!(tracker.answers("PV?", &line), "{line}");
            assert!(!tracker.answers("PVST ?", &line), "{line}");
            assert_eq!(tracker.line(&line), AnswerLine::Answer, "{line}");
            assert_eq!(tracker.open().collect::<Vec<_>>(), ["PVST ?"], "{line}");
            assert_eq!(tracker.line(&line), AnswerLine::Related, "{line}");
        }
        assert_eq!(answered_query("PVST 50", &candidates, None), Some("PVST ?"));
        assert_eq!(answered_query("PVST 50", &["PV?"], None), None);
    }

    #[test]
    fn answered_query_agrees_with_query_for_command() {
        let texts: Vec<_> = Query::ALL
            .iter()
            .flat_map(|query| [query.text(Brand::Denon), query.text(Brand::Marantz)])
            .flatten()
            .collect();
        for line in [
            "Z2PSBAS 50",
            "Z250",
            "PSDELAY 100",
            "PSDEL 100",
            "MSQUICK1",
            "MSDOLBY DIGITAL",
            "MSSMART1",
            "PVSTD",
            "PVSTM",
            "PVBRL",
            "PVCSTM",
            "PVST 50",
            "PVBR 50",
            "CVTTR UP",
            "VSSCHAUTO",
            "VSSC48P",
            "PSIMAXAUD AUTO",
            "SICD",
            "Z2CD",
        ] {
            let query = query_for_command(line).unwrap();
            let answered = answered_query(line, &texts, None).unwrap();
            assert_eq!(query_for_text(answered), Some(query), "{line}");
        }
    }

    #[test]
    fn answer_prefixes() {
        for (query, prefix) in [
            ("MV?", "MV"),
            ("PSTONE CTRL ?", "PSTONE CTRL"),
            ("PSMULTEQ: ?", "PSMULTEQ:"),
            ("NSFRN ?", "NSFRN"),
        ] {
            assert_eq!(answer_prefix(query), prefix);
        }
    }
}
