//! The state of the players, and where its changes are published.

use std::sync::Arc;

use denon_marantz_heos_proto::{
    Controls, Event, NowPlaying, PlayMode, PlayState, Player, PlayerId, Progress, RepeatMode,
};
use denon_marantz_shared::task::set_if_changed;
use tokio::sync::{broadcast, watch};
use tokio::time::Instant;

/// Changes that a slow subscriber can fall behind before it loses some.
const CHANGE_CAPACITY: usize = 256;

/// Events that a slow subscriber can fall behind before it loses some.
const EVENT_CAPACITY: usize = 256;

/// State of the HEOS connection.
///
/// While there is no connection, the state of the players keeps the last
/// values. After a connect, they are read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HeosStatus {
    /// There is no connection. A task that is running tries to connect again.
    Disconnected,
    /// The connections are open.
    Connected,
}

/// State of one player.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PlayerState {
    /// The player, from `get_players`.
    pub player: Arc<Player<'static>>,
    /// Play state. `None` until it is read, and while the device reports it
    /// as not known.
    pub play_state: Option<PlayState>,
    /// What plays. `None` until it is read, when the device reports no item,
    /// and while the item has no text: `AirPlay` sends such an item when it
    /// starts, before the title.
    ///
    /// A stopped player keeps its last item, also after the receiver changed
    /// to a source that is not HEOS. [`PlayerState::current_media`] hides it.
    /// While the play state is not known, the item is shown, but it can be
    /// old: the device also reports this state for a station that plays.
    pub now_playing: Option<Arc<NowPlaying<'static>>>,
    /// Position in what plays, from the last progress event, or from the
    /// time that the player started or ended playing. `None` until the first
    /// event, after an event that says that what plays changed, after a stop,
    /// and when the play state becomes not known. The device sends the
    /// position of a new item right after that event. New media that is found
    /// after the connection was opened again also clears a position from the
    /// connection before.
    ///
    /// In the first seconds after `AirPlay` starts, the position can jump.
    /// A progress event with a position or length that is not valid (a
    /// negative number that the device sends without a sign) is skipped.
    pub progress: Option<Progress>,
    /// When [`PlayerState::progress`] last changed, or when the player started
    /// or ended playing. The device sends the position every few seconds:
    /// while the player plays, add the time since then to the position, as
    /// [`PlayerState::position_ms_at`] does.
    pub progress_at: Option<Instant>,
    /// Repeat mode. `None` until it is read.
    pub repeat: Option<RepeatMode>,
    /// Shuffle is on. `None` until it is read.
    pub shuffle: Option<bool>,
}

/// The position of a player at one time, from
/// [`PlayerState::position_at`]. It moves forward by itself while the
/// player plays, so it can be kept without the state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    /// Position in milliseconds at the time `at`.
    pub position_ms: u64,
    /// Length in milliseconds. It is 0 if it is not known, for example for a
    /// live station.
    pub duration_ms: u64,
    /// The player plays: the position moves forward from `at`.
    pub playing: bool,
    /// The time of `position_ms`.
    pub at: Instant,
}

impl Position {
    /// The position in milliseconds at the time `now`: `position_ms`, plus
    /// the time since `at` while the player plays. It is not more than the
    /// length, if the length is known. A time before `at` adds nothing.
    #[must_use]
    pub fn ms_at(&self, now: Instant) -> u64 {
        let elapsed = if self.playing {
            u64::try_from(now.saturating_duration_since(self.at).as_millis()).unwrap_or(u64::MAX)
        } else {
            0
        };
        let position = self.position_ms.saturating_add(elapsed);
        if self.duration_ms > 0 {
            position.min(self.duration_ms)
        } else {
            position
        }
    }

    /// [`Position::ms_at`] in seconds, rounded to the nearest second. It is
    /// not more than [`Position::duration_secs`], if that is not 0.
    #[must_use]
    pub fn secs_at(&self, now: Instant) -> u64 {
        let secs = self.ms_at(now).saturating_add(500) / 1000;
        match self.duration_secs() {
            0 => secs,
            duration => secs.min(duration),
        }
    }

    /// The length in whole seconds, rounded down. 0 if it is not known or
    /// is under 1 second.
    #[must_use]
    pub const fn duration_secs(&self) -> u64 {
        self.duration_ms / 1000
    }
}

impl PlayerState {
    fn new(player: Player<'static>) -> Self {
        Self {
            player: Arc::new(player),
            play_state: None,
            now_playing: None,
            progress: None,
            progress_at: None,
            repeat: None,
            shuffle: None,
        }
    }

    /// Clears the progress and its time. Returns true if there was one.
    const fn clear_progress(&mut self) -> bool {
        self.progress_at = None;
        self.progress.take().is_some()
    }

    /// Player id.
    #[must_use]
    pub fn pid(&self) -> PlayerId {
        self.player.pid
    }

    /// The position in milliseconds at the time `now`:
    /// [`PlayerState::progress`], plus the time since
    /// [`PlayerState::progress_at`] while the player plays.
    /// It is not more than the length, if the length is known. `None` while
    /// there is no position, see [`PlayerState::progress`].
    #[must_use]
    pub fn position_ms_at(&self, now: Instant) -> Option<u64> {
        self.position_at(now).map(|position| position.position_ms)
    }

    /// The position at the time `now`, as [`PlayerState::position_ms_at`]
    /// gives it, with the length and the play state. Keep it to read the
    /// position later without the state. `None` while there is no position.
    #[must_use]
    pub fn position_at(&self, now: Instant) -> Option<Position> {
        let progress = self.progress?;
        let playing = self.play_state == Some(PlayState::Play);
        let from = Position {
            position_ms: progress.position_ms,
            duration_ms: progress.duration_ms,
            playing: playing && self.progress_at.is_some(),
            at: self.progress_at.unwrap_or(now),
        };
        Some(Position {
            position_ms: from.ms_at(now),
            duration_ms: progress.duration_ms,
            playing,
            at: now,
        })
    }

    /// Repeat and shuffle modes, or `None` until both are read.
    #[must_use]
    pub fn play_mode(&self) -> Option<PlayMode> {
        Some(PlayMode {
            repeat: self.repeat?,
            shuffle: self.shuffle?,
        })
    }

    /// What plays, or `None` while the player is stopped. While the play
    /// state is not known, the item is shown.
    #[must_use]
    pub fn current_media(&self) -> Option<&NowPlaying<'static>> {
        if self.play_state == Some(PlayState::Stop) {
            None
        } else {
            self.now_playing.as_deref()
        }
    }

    /// Transport controls that work for [`PlayerState::now_playing`]. All
    /// controls if there is no item.
    ///
    /// While the player is stopped, they are the controls of the item that
    /// play would start, which can be another item than the one that played
    /// last. For example, after `AirPlay` stops, the item is the last queue
    /// item, such as a radio station.
    #[must_use]
    pub fn controls(&self) -> Controls {
        self.now_playing.as_deref().map_or(Controls::ALL, |media| {
            Controls::for_media(media.sid, media.media_type)
        })
    }
}

/// A change of the state.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Change {
    /// Players were added or removed, or their details changed.
    Players,
    /// The players could not be read. The list of players stays as it was.
    /// The reason is in the debug log. The client reads them again after a
    /// wait: first `HeosConfig::reconnect_min`, then twice as long after
    /// each read that did not work, up to 30 seconds. A longer
    /// `HeosConfig::reconnect_min` stays as it is.
    PlayersNotRead,
    /// The play state of a player changed.
    PlayState(PlayerId),
    /// What a player plays changed.
    NowPlaying(PlayerId),
    /// The position in what a player plays changed, or the time that it
    /// counts from, see [`PlayerState::progress_at`].
    Progress(PlayerId),
    /// The repeat or shuffle mode of a player changed.
    PlayMode(PlayerId),
    /// The queue of a player changed, or may have changed while there was no
    /// connection. The state does not keep the queue: read it again with
    /// [`Heos::queue`](crate::Heos::queue).
    Queue(PlayerId),
    /// Playback failed. The state does not keep this.
    PlaybackError {
        /// Player.
        pid: PlayerId,
        /// Error text that can be shown to the user.
        error: Box<str>,
    },
}

impl Change {
    /// The player that the change is about. `None` for a change of the list
    /// of players.
    #[must_use]
    pub const fn player(&self) -> Option<PlayerId> {
        match self {
            Self::Players | Self::PlayersNotRead => None,
            Self::PlayState(pid)
            | Self::NowPlaying(pid)
            | Self::Progress(pid)
            | Self::PlayMode(pid)
            | Self::Queue(pid)
            | Self::PlaybackError { pid, .. } => Some(*pid),
        }
    }

    /// Returns true if the change can concern this player: it is about this
    /// player, or about the list of players.
    #[must_use]
    pub fn concerns_player(&self, pid: PlayerId) -> bool {
        self.player().is_none_or(|player| player == pid)
    }
}

/// The state, its changes, the events and the connection status.
#[derive(Debug, Clone)]
pub(crate) struct Shared {
    players: watch::Sender<Vec<PlayerState>>,
    changes: broadcast::Sender<Change>,
    events: broadcast::Sender<Event<'static>>,
    status: watch::Sender<HeosStatus>,
}

impl Shared {
    pub(crate) fn new() -> Self {
        Self {
            players: watch::Sender::new(Vec::new()),
            changes: broadcast::Sender::new(CHANGE_CAPACITY),
            events: broadcast::Sender::new(EVENT_CAPACITY),
            status: watch::Sender::new(HeosStatus::Disconnected),
        }
    }

    /// What a client reads. It does not keep the senders of the players,
    /// changes and events, so their receivers close when the task ends.
    pub(crate) fn view(&self) -> View {
        View {
            players: self.players.subscribe(),
            changes: self.changes.downgrade(),
            events: self.events.downgrade(),
            status: self.status.clone(),
        }
    }

    /// Reads the players without a copy.
    pub(crate) fn read<T>(&self, read: impl FnOnce(&[PlayerState]) -> T) -> T {
        read(&self.players.borrow())
    }

    /// Sets the status. Watchers are told only if it changed.
    pub(crate) fn set_status(&self, new: HeosStatus) {
        set_if_changed(&self.status, new);
    }

    pub(crate) fn publish(&self, change: Change) {
        // There is an error if nobody listens. That is fine.
        let _ = self.changes.send(change);
    }

    /// Sends the event to its subscribers. It is copied only if there is one.
    pub(crate) fn send_event(&self, event: Event<'_>) {
        if self.events.receiver_count() > 0 {
            let _ = self.events.send(event.into_owned());
        }
    }

    /// Replaces the list of players. Players that stay keep their state. Of
    /// players with the same id, only the first is kept.
    pub(crate) fn set_players(&self, list: Vec<Player<'_>>) {
        let list = first_of_each_pid(list);
        let modified = self.players.send_if_modified(|states| {
            let same = states.len() == list.len()
                && states
                    .iter()
                    .zip(&list)
                    .all(|(state, player)| *state.player == *player);
            if same {
                return false;
            }
            let mut old = std::mem::take(states);
            for player in list {
                let state = match old.iter().position(|state| state.pid() == player.pid) {
                    Some(index) => {
                        let mut state = old.swap_remove(index);
                        if *state.player != player {
                            state.player = Arc::new(player.into_owned());
                        }
                        state
                    }
                    None => PlayerState::new(player.into_owned()),
                };
                states.push(state);
            }
            true
        });
        if modified {
            self.publish(Change::Players);
        }
    }

    /// A stop or a state that is not known (`None`) also clears the progress.
    /// The device sends no progress event for it. When the player starts or
    /// ends playing, the progress gets the position at this time, so that
    /// [`PlayerState::position_ms_at`] does not count a pause. Both give a
    /// [`Change::Progress`].
    pub(crate) fn set_play_state(&self, pid: PlayerId, play_state: Option<PlayState>) {
        self.update(pid, |state| {
            let cleared =
                matches!(play_state, None | Some(PlayState::Stop)) && state.clear_progress();
            let playing = Some(PlayState::Play);
            let mut moved = false;
            if (state.play_state == playing) != (play_state == playing) {
                let now = Instant::now();
                if let (Some(position_ms), Some(progress)) =
                    (state.position_ms_at(now), state.progress.as_mut())
                {
                    progress.position_ms = position_ms;
                    state.progress_at = Some(now);
                    moved = true;
                }
            }
            let changed = set(&mut state.play_state, play_state);
            [
                changed.then_some(Change::PlayState(pid)),
                (cleared || moved).then_some(Change::Progress(pid)),
            ]
        });
    }

    /// With `clear_progress`, new media also clears the progress. This is for
    /// a progress from a connection before: it can be of the old item.
    pub(crate) fn set_now_playing(
        &self,
        pid: PlayerId,
        media: Option<NowPlaying<'_>>,
        clear_progress: bool,
    ) {
        self.update(pid, |state| {
            if state.now_playing.as_deref() == media.as_ref() {
                return [None, None];
            }
            state.now_playing = media.map(|media| Arc::new(media.into_owned()));
            let cleared = clear_progress && state.clear_progress();
            [
                Some(Change::NowPlaying(pid)),
                cleared.then_some(Change::Progress(pid)),
            ]
        });
    }

    /// What plays changed: the progress is of the old item.
    pub(crate) fn clear_progress(&self, pid: PlayerId) {
        self.update(pid, |state| {
            let cleared = state.clear_progress();
            [cleared.then_some(Change::Progress(pid)), None]
        });
    }

    pub(crate) fn set_progress(&self, pid: PlayerId, progress: Progress) {
        self.update(pid, |state| {
            let changed = set(&mut state.progress, Some(progress));
            if changed {
                state.progress_at = Some(Instant::now());
            }
            [changed.then_some(Change::Progress(pid)), None]
        });
    }

    /// Sets the repeat mode, the shuffle mode, or both.
    pub(crate) fn set_play_mode(
        &self,
        pid: PlayerId,
        repeat: Option<RepeatMode>,
        shuffle: Option<bool>,
    ) {
        self.update(pid, |state| {
            let mut changed = false;
            if let Some(repeat) = repeat {
                changed |= set(&mut state.repeat, Some(repeat));
            }
            if let Some(shuffle) = shuffle {
                changed |= set(&mut state.shuffle, Some(shuffle));
            }
            [changed.then_some(Change::PlayMode(pid)), None]
        });
    }

    /// Changes one player with `apply`, which returns the changes that it
    /// made. They are published after the state is changed.
    fn update(&self, pid: PlayerId, apply: impl FnOnce(&mut PlayerState) -> [Option<Change>; 2]) {
        let mut changes = [None, None];
        self.players.send_if_modified(|states| {
            if let Some(state) = states.iter_mut().find(|state| state.pid() == pid) {
                changes = apply(state);
            }
            changes.iter().any(Option::is_some)
        });
        for change in changes.into_iter().flatten() {
            self.publish(change);
        }
    }
}

/// The side of [`Shared`] that a client keeps. The status stays readable
/// after the task ends.
#[derive(Debug)]
pub(crate) struct View {
    players: watch::Receiver<Vec<PlayerState>>,
    changes: broadcast::WeakSender<Change>,
    events: broadcast::WeakSender<Event<'static>>,
    status: watch::Sender<HeosStatus>,
}

impl View {
    /// Reads the players without a copy.
    pub(crate) fn read<T>(&self, read: impl FnOnce(&[PlayerState]) -> T) -> T {
        read(&self.players.borrow())
    }

    /// Closes when the task ends.
    pub(crate) fn watch_players(&self) -> watch::Receiver<Vec<PlayerState>> {
        let mut players = self.players.clone();
        players.mark_unchanged();
        players
    }

    /// Closes when the task ends. Closed at once after it.
    pub(crate) fn subscribe_changes(&self) -> broadcast::Receiver<Change> {
        subscribe(&self.changes)
    }

    /// Closes when the task ends. Closed at once after it.
    pub(crate) fn subscribe_events(&self) -> broadcast::Receiver<Event<'static>> {
        subscribe(&self.events)
    }

    pub(crate) fn status(&self) -> HeosStatus {
        *self.status.borrow()
    }

    pub(crate) fn watch_status(&self) -> watch::Receiver<HeosStatus> {
        self.status.subscribe()
    }
}

/// A receiver of `sender`, or a closed one if the sender is gone.
fn subscribe<T: Clone>(sender: &broadcast::WeakSender<T>) -> broadcast::Receiver<T> {
    sender
        .upgrade()
        .map_or_else(|| broadcast::channel(1).1, |sender| sender.subscribe())
}

/// Keeps the first player of each id, in order.
fn first_of_each_pid(mut list: Vec<Player<'_>>) -> Vec<Player<'_>> {
    let mut kept = 0;
    for index in 0..list.len() {
        let pid = list[index].pid;
        if !list[..kept].iter().any(|player| player.pid == pid) {
            list.swap(kept, index);
            kept += 1;
        }
    }
    list.truncate(kept);
    list
}

/// Sets `slot` to `value`. Returns true if it changed.
fn set<T: PartialEq>(slot: &mut T, value: T) -> bool {
    if *slot == value {
        false
    } else {
        *slot = value;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use denon_marantz_heos_proto::{MediaType, SourceId};

    use super::*;

    #[test]
    fn changes_tell_their_player() {
        let pid = PlayerId(1);
        assert_eq!(Change::Progress(pid).player(), Some(pid));
        assert_eq!(Change::Players.player(), None);
        let error = Change::PlaybackError {
            pid,
            error: "x".into(),
        };
        assert_eq!(error.player(), Some(pid));
        assert!(error.concerns_player(pid));
        assert!(!error.concerns_player(PlayerId(2)));
        assert!(Change::PlayersNotRead.concerns_player(PlayerId(2)));
    }

    #[test]
    fn position_moves_on_only_while_playing() {
        let start = Instant::now();
        let later = start + Duration::from_secs(3);
        let mut state = PlayerState::new(player(1, "A"));
        assert_eq!(state.position_ms_at(later), None);
        state.progress = Some(Progress {
            position_ms: 10_000,
            duration_ms: 12_000,
        });
        state.progress_at = Some(start);
        state.play_state = Some(PlayState::Pause);
        assert_eq!(state.position_ms_at(later), Some(10_000));
        state.play_state = Some(PlayState::Play);
        assert_eq!(
            state.position_ms_at(start + Duration::from_secs(1)),
            Some(11_000)
        );
        // Not past the length.
        assert_eq!(state.position_ms_at(later), Some(12_000));
        // A live station has no length.
        state.progress = Some(Progress {
            position_ms: 10_000,
            duration_ms: 0,
        });
        assert_eq!(state.position_ms_at(later), Some(13_000));
        // At the time of the event, nothing is added.
        assert_eq!(state.position_ms_at(start), Some(10_000));
    }

    #[test]
    fn a_kept_position_moves_while_playing() {
        let start = Instant::now();
        let secs = |n| start + Duration::from_secs(n);
        let mut state = PlayerState::new(player(1, "A"));
        assert_eq!(state.position_at(start), None);
        state.progress = Some(Progress {
            position_ms: 10_000,
            duration_ms: 12_700,
        });
        state.progress_at = Some(start);
        state.play_state = Some(PlayState::Play);
        let kept = state.position_at(secs(1)).expect("position");
        assert_eq!(
            kept,
            Position {
                position_ms: 11_000,
                duration_ms: 12_700,
                playing: true,
                at: secs(1),
            }
        );
        assert_eq!(kept.ms_at(secs(2)), 12_000);
        assert_eq!(kept.ms_at(start + Duration::from_millis(2_499)), 12_499);
        assert_eq!(kept.secs_at(start + Duration::from_millis(1_499)), 11);
        assert_eq!(kept.secs_at(start + Duration::from_millis(1_500)), 12);
        // Not past the length: in milliseconds, and in whole seconds.
        assert_eq!(kept.ms_at(secs(9)), 12_700);
        assert_eq!(kept.duration_secs(), 12);
        assert_eq!(kept.secs_at(secs(9)), 12);
        // A time before `at` adds nothing.
        assert_eq!(kept.ms_at(start), 11_000);
        // Paused: it stays.
        state.play_state = Some(PlayState::Pause);
        let paused = state.position_at(secs(1)).expect("position");
        assert!(!paused.playing);
        assert_eq!(paused.ms_at(secs(9)), 10_000);
        // Playing without a time: it moves from the time it was taken.
        state.play_state = Some(PlayState::Play);
        state.progress_at = None;
        let untimed = state.position_at(secs(1)).expect("position");
        assert_eq!((untimed.position_ms, untimed.playing), (10_000, true));
        assert_eq!(untimed.ms_at(secs(2)), 11_000);
        // A live station has no length: no limit.
        let live = Position {
            position_ms: 10_000,
            duration_ms: 0,
            playing: true,
            at: start,
        };
        assert_eq!(live.ms_at(secs(100)), 110_000);
        assert_eq!(live.secs_at(secs(100)), 110);
        assert_eq!(live.duration_secs(), 0);
    }

    fn player(pid: i64, name: &str) -> Player<'_> {
        Player {
            name: name.into(),
            pid: PlayerId(pid),
            gid: None,
            model: None,
            version: None,
            ip: None,
            network: None,
            lineout: None,
            control: None,
            serial: None,
        }
    }

    fn media(sid: SourceId, song: &str) -> NowPlaying<'_> {
        NowPlaying {
            media_type: MediaType::Station,
            song: song.into(),
            station: None,
            album: "".into(),
            artist: "".into(),
            image_url: "".into(),
            album_id: None,
            mid: None,
            qid: None,
            sid: Some(sid),
        }
    }

    fn changes(receiver: &mut broadcast::Receiver<Change>) -> Vec<Change> {
        std::iter::from_fn(|| receiver.try_recv().ok()).collect()
    }

    #[test]
    fn players_keep_their_state() {
        let shared = Shared::new();
        let mut receiver = shared.view().subscribe_changes();
        shared.set_players(vec![player(1, "A"), player(2, "B")]);
        shared.set_play_state(PlayerId(2), Some(PlayState::Play));
        shared.set_players(vec![player(2, "B"), player(1, "A")]);
        shared.set_players(vec![player(2, "B"), player(1, "A")]);
        shared.set_players(vec![player(2, "C")]);
        assert_eq!(
            changes(&mut receiver),
            [
                Change::Players,
                Change::PlayState(PlayerId(2)),
                Change::Players,
                Change::Players,
            ]
        );
        shared.read(|states| {
            assert_eq!(states.len(), 1);
            assert_eq!(states[0].player.name, "C");
            assert_eq!(states[0].play_state, Some(PlayState::Play));
        });
    }

    #[test]
    fn only_real_changes_are_published() {
        let shared = Shared::new();
        let pid = PlayerId(1);
        shared.set_players(vec![player(1, "A")]);
        let mut receiver = shared.view().subscribe_changes();
        let progress = Progress {
            position_ms: 1000,
            duration_ms: 0,
        };
        shared.set_progress(pid, progress);
        shared.set_progress(pid, progress);
        shared.set_now_playing(pid, Some(media(SourceId::TUNEIN, "A")), true);
        shared.set_now_playing(pid, Some(media(SourceId::TUNEIN, "A")), true);
        // A player that is not known is ignored.
        shared.set_play_state(PlayerId(9), Some(PlayState::Play));
        // New media clears the progress.
        assert_eq!(
            changes(&mut receiver),
            [
                Change::Progress(pid),
                Change::NowPlaying(pid),
                Change::Progress(pid)
            ]
        );
        shared.read(|states| {
            // New media resets the progress.
            assert_eq!(states[0].progress, None);
            assert_eq!(
                states[0].controls(),
                Controls::for_media(Some(SourceId::TUNEIN), MediaType::Station)
            );
        });
    }

    #[test]
    fn only_the_first_player_of_an_id_is_kept() {
        let shared = Shared::new();
        let mut receiver = shared.view().subscribe_changes();
        let list = || {
            vec![
                player(1, "A"),
                player(2, "B"),
                player(1, "C"),
                player(2, "D"),
            ]
        };
        shared.set_players(list());
        shared.set_players(list());
        assert_eq!(changes(&mut receiver), [Change::Players]);
        shared.read(|states| {
            let names: Vec<_> = states.iter().map(|state| &*state.player.name).collect();
            assert_eq!(names, ["A", "B"]);
        });
    }

    #[test]
    fn stop_clears_the_progress() {
        let shared = Shared::new();
        let pid = PlayerId(1);
        shared.set_players(vec![player(1, "A")]);
        let progress = Progress {
            position_ms: 1000,
            duration_ms: 5000,
        };
        shared.set_progress(pid, progress);
        shared.set_play_state(pid, Some(PlayState::Pause));
        shared.read(|states| assert_eq!(states[0].progress, Some(progress)));
        let mut receiver = shared.view().subscribe_changes();
        shared.set_play_state(pid, Some(PlayState::Stop));
        shared.read(|states| assert_eq!(states[0].progress, None));
        assert_eq!(
            changes(&mut receiver),
            [Change::PlayState(pid), Change::Progress(pid)]
        );
        // Without a progress, a stop is one change.
        shared.set_play_state(pid, Some(PlayState::Play));
        shared.set_play_state(pid, Some(PlayState::Stop));
        assert_eq!(
            changes(&mut receiver),
            [Change::PlayState(pid), Change::PlayState(pid)]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn progress_has_the_time_of_its_last_change() {
        let shared = Shared::new();
        let pid = PlayerId(1);
        shared.set_players(vec![player(1, "A")]);
        let at = |position_ms| Progress {
            position_ms,
            duration_ms: 5000,
        };
        let time = || shared.read(|states| states[0].progress_at);
        let start = Instant::now();
        shared.set_progress(pid, at(1000));
        assert_eq!(time(), Some(start));
        // The same position again keeps the time.
        tokio::time::advance(Duration::from_secs(3)).await;
        shared.set_progress(pid, at(1000));
        assert_eq!(time(), Some(start));
        shared.set_progress(pid, at(4000));
        assert_eq!(time(), Some(start + Duration::from_secs(3)));
        shared.set_play_state(pid, Some(PlayState::Stop));
        assert_eq!(time(), None);
        shared.set_progress(pid, at(0));
        shared.set_now_playing(pid, Some(media(SourceId::TUNEIN, "B")), true);
        assert_eq!(time(), None);
    }

    #[test]
    fn new_media_keeps_the_progress_when_asked() {
        let shared = Shared::new();
        let pid = PlayerId(1);
        shared.set_players(vec![player(1, "A")]);
        let progress = Progress {
            position_ms: 1000,
            duration_ms: 5000,
        };
        shared.set_progress(pid, progress);
        let mut receiver = shared.view().subscribe_changes();
        shared.set_now_playing(pid, Some(media(SourceId::TUNEIN, "B")), false);
        assert_eq!(changes(&mut receiver), [Change::NowPlaying(pid)]);
        shared.read(|states| assert_eq!(states[0].progress, Some(progress)));
        shared.clear_progress(pid);
        shared.clear_progress(pid);
        assert_eq!(changes(&mut receiver), [Change::Progress(pid)]);
        shared.read(|states| {
            assert_eq!(states[0].progress, None);
            assert_eq!(states[0].progress_at, None);
        });
    }

    #[tokio::test(start_paused = true)]
    async fn a_pause_does_not_move_the_position() {
        let shared = Shared::new();
        let pid = PlayerId(1);
        shared.set_players(vec![player(1, "A")]);
        let position = || shared.read(|states| states[0].position_ms_at(Instant::now()));
        shared.set_play_state(pid, Some(PlayState::Play));
        shared.set_progress(
            pid,
            Progress {
                position_ms: 1000,
                duration_ms: 100_000,
            },
        );
        tokio::time::advance(Duration::from_secs(2)).await;
        let mut receiver = shared.view().subscribe_changes();
        shared.set_play_state(pid, Some(PlayState::Pause));
        assert_eq!(position(), Some(3000));
        assert_eq!(
            changes(&mut receiver),
            [Change::PlayState(pid), Change::Progress(pid)]
        );
        tokio::time::advance(Duration::from_secs(60)).await;
        assert_eq!(position(), Some(3000));
        shared.set_play_state(pid, Some(PlayState::Play));
        assert_eq!(position(), Some(3000));
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(position(), Some(4000));
    }

    #[test]
    fn play_mode_needs_both_values() {
        let shared = Shared::new();
        let pid = PlayerId(1);
        shared.set_players(vec![player(1, "A")]);
        let mut receiver = shared.view().subscribe_changes();
        shared.set_play_mode(pid, Some(RepeatMode::OnAll), None);
        shared.read(|states| assert_eq!(states[0].play_mode(), None));
        shared.set_play_mode(pid, None, Some(true));
        shared.set_play_mode(pid, Some(RepeatMode::OnAll), Some(true));
        shared.read(|states| {
            assert_eq!(
                states[0].play_mode(),
                Some(PlayMode {
                    repeat: RepeatMode::OnAll,
                    shuffle: true,
                })
            );
        });
        assert_eq!(
            changes(&mut receiver),
            [Change::PlayMode(pid), Change::PlayMode(pid)]
        );
    }

    #[test]
    fn stopped_player_hides_its_media() {
        let shared = Shared::new();
        let pid = PlayerId(1);
        shared.set_players(vec![player(1, "A")]);
        shared.set_now_playing(pid, Some(media(SourceId::LOCAL_MUSIC, "A")), true);
        shared.set_play_state(pid, Some(PlayState::Stop));
        shared.read(|states| {
            assert!(states[0].now_playing.is_some());
            assert_eq!(states[0].current_media(), None);
        });
        shared.set_play_state(pid, Some(PlayState::Pause));
        shared.read(|states| assert!(states[0].current_media().is_some()));
    }

    #[test]
    fn stopped_player_has_the_controls_of_the_item_that_play_starts() {
        let shared = Shared::new();
        let pid = PlayerId(1);
        shared.set_players(vec![player(1, "A")]);
        // After AirPlay stops, the item is the last queue item.
        shared.set_play_state(pid, Some(PlayState::Stop));
        shared.set_now_playing(pid, Some(media(SourceId::TUNEIN, "Radio")), true);
        shared.read(|states| {
            assert_eq!(states[0].current_media(), None);
            assert_eq!(
                states[0].controls(),
                Controls::for_media(Some(SourceId::TUNEIN), MediaType::Station)
            );
        });
    }
}
