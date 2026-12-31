//! Rollback: run ahead of the server on predicted inputs, and re-simulate
//! from the last confirmed state when a confirmation proves a guess wrong.
//!
//! The session keeps two [`Match`]es: the *confirmed* one, stepped only
//! with frames the server fixed, and the *predicted* one, the present the
//! game draws. Between them sit the guessed frames the prediction used. For
//! a guess, the local seats' own pads are known; every other seat repeats
//! its pad from the newest confirmed frame. When confirmed frames arrive the
//! confirmed match steps through them; if each equals the guess made for
//! its tick, the prediction stands (the simulation is deterministic),
//! otherwise the prediction is thrown away and re-run from the confirmed
//! match up to the present.
//!
//! The session does no networking; [`crate::Client`] feeds it.

use std::collections::{BTreeMap, VecDeque};

use street_sim::{Event, Input, World};

use crate::game::{Frame, MAX_SEATS, Match};

/// Tuning for a [`Session`].
#[derive(Clone, Copy, Debug)]
pub struct SessionConfig {
    /// Ticks between reading a local pad and the tick it drives. A tick or
    /// two hides most of the round trip from the other machines' guesses.
    pub input_delay: u32,
    /// The furthest the prediction may run past the confirmed state; past
    /// this the session waits for the server.
    pub max_prediction: u32,
    /// Confirmed states at ticks that are multiples of this are checksummed
    /// for the server.
    pub checksum_every: u64,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            input_delay: 2,
            max_prediction: 120,
            checksum_every: 30,
        }
    }
}

/// What one [`Session::advance`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Advanced {
    /// The tick just simulated; the world now stands at `tick + 1`.
    pub tick: u64,
    /// Ticks re-simulated first because a guess was wrong (0 for none).
    pub rolled_back: u64,
}

/// Counters, for tests and a network overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionStats {
    /// Ticks predicted for the first time.
    pub predicted: u64,
    /// Times the prediction was re-run.
    pub rollbacks: u64,
    /// Ticks re-simulated by those re-runs.
    pub resimulated: u64,
    /// Full states taken from the server.
    pub resyncs: u64,
    /// Calls to `advance` that waited because the prediction was too far
    /// ahead.
    pub stalls: u64,
    /// Confirmed ticks where the server fixed another pad for one of our
    /// seats than the one played here: ours reached it late, and our own
    /// player was corrected.
    pub overridden: u64,
    /// Times confirmed frames reached past the prediction (the input delay
    /// longer than the round trip and lead): the present then jumps to
    /// them.
    pub overtaken: u64,
}

/// How far the rollbacks since the last look moved what is drawn: the
/// prediction's places before each re-run less those after it, at the same
/// tick (players on the floor, the ball in the air), summed. A renderer
/// eases these out rather than jump.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Correction {
    pub players: Vec<[f32; 2]>,
    pub ball: [f32; 3],
}

impl Correction {
    fn of(world: &World) -> Self {
        Self {
            players: world.players.iter().map(|p| p.position).collect(),
            ball: world.ball.position,
        }
    }

    /// Add `before - after` to the sum.
    fn add(&mut self, before: &Self, after: &Self) {
        self.players.resize(after.players.len(), [0.0; 2]);
        for ((sum, b), a) in self
            .players
            .iter_mut()
            .zip(&before.players)
            .zip(&after.players)
        {
            sum[0] += b[0] - a[0];
            sum[1] += b[1] - a[1];
        }
        for k in 0..3 {
            self.ball[k] += before.ball[k] - after.ball[k];
        }
    }
}

/// A rollback session over one match (see the module docs).
pub struct Session {
    cfg: SessionConfig,
    local_seats: Vec<u8>,
    confirmed: Match,
    /// Confirmed frames at or after the confirmed state's tick, not applied yet.
    arrived: BTreeMap<u64, Frame>,
    /// The newest confirmed frame seen, for guessing other seats.
    latest: Option<(u64, Frame)>,
    predicted: Match,
    /// The frames guessed for ticks `confirmed.tick() .. predicted.tick()`.
    guesses: VecDeque<Frame>,
    /// Local pads from tick `local_base`, one per local seat each tick.
    local: VecDeque<Vec<Input>>,
    local_base: u64,
    /// The pads to commit at the next advance.
    pads: Vec<Input>,
    /// The first tick whose local pads the server still wants.
    input_ack: u64,
    reports: Vec<(u64, u64)>,
    /// What happened in confirmed ticks since the last look: `(tick,
    /// events)` for ticks with any.
    confirmed_events: Vec<(u64, Vec<Event>)>,
    /// The rollbacks' corrections since the last look.
    correction: Option<Correction>,
    /// The events handed out for predicted ticks not confirmed yet, by
    /// tick: a re-run's events are told from them ([`Session::take_events`]).
    emitted: BTreeMap<u64, Vec<Event>>,
    /// Events handed out for re-run ticks that the re-run has not made
    /// again (yet): a repeat within [`EVENT_SLACK`] ticks is not handed
    /// out twice.
    unmatched: BTreeMap<u64, Vec<Event>>,
    /// Events not handed out yet.
    fresh: Vec<Event>,
    stats: SessionStats,
}

/// Ticks either way a re-run's event may move and still be the one
/// handed out before.
const EVENT_SLACK: u64 = 2;

/// Confirmed events kept for a game that does not take them.
const MAX_CONFIRMED_EVENTS: usize = 600;

impl Session {
    /// A session starting from `start`, with these seats played here.
    pub fn new(start: Match, local_seats: Vec<u8>, cfg: SessionConfig) -> Self {
        let tick = start.tick();
        Self {
            cfg,
            pads: vec![Input::default(); local_seats.len()],
            local_seats,
            confirmed: start.clone(),
            arrived: BTreeMap::new(),
            latest: None,
            predicted: start,
            guesses: VecDeque::new(),
            local: VecDeque::new(),
            local_base: tick,
            input_ack: tick,
            reports: Vec::new(),
            confirmed_events: Vec::new(),
            correction: None,
            emitted: BTreeMap::new(),
            unmatched: BTreeMap::new(),
            fresh: Vec::new(),
            stats: SessionStats::default(),
        }
    }

    /// Set a local seat's pad for the next [`Session::advance`]. A pad not
    /// set again stays held.
    pub fn add_local_input(&mut self, seat: u8, input: Input) {
        if let Some(j) = self.local_seats.iter().position(|&s| s == seat) {
            self.pads[j] = input;
        }
    }

    /// Simulate the next tick: first fold in any confirmed frames (rolling
    /// back if a guess was wrong), then predict one tick on. `None` when the
    /// prediction is already [`SessionConfig::max_prediction`] ahead.
    pub fn advance(&mut self) -> Option<Advanced> {
        let rolled_back = self.settle();
        let ahead = self.predicted.tick().saturating_sub(self.confirmed.tick());
        if ahead >= u64::from(self.cfg.max_prediction) {
            self.stats.stalls += 1;
            return None;
        }
        let tick = self.predicted.tick();
        self.commit_pads(tick.saturating_add(u64::from(self.cfg.input_delay)));
        let guess = self.guess(tick);
        self.predicted.step(&guess);
        self.guesses.push_back(guess);
        self.note_events(tick, &self.predicted.world.events.clone());
        let stale = tick.saturating_sub(EVENT_SLACK);
        self.unmatched = self.unmatched.split_off(&stale);
        self.stats.predicted += 1;
        Some(Advanced { tick, rolled_back })
    }

    /// Frames the server fixed, the first for tick `first`.
    pub fn confirm(&mut self, first: u64, frames: &[Frame]) {
        let floor = self.confirmed.tick();
        let window = u64::from(self.cfg.max_prediction)
            .saturating_mul(8)
            .max(1024);
        for (n, f) in frames.iter().enumerate() {
            let Some(t) = first.checked_add(n as u64) else {
                continue;
            };
            if t < floor || t > floor.saturating_add(window) {
                continue;
            }
            self.arrived.insert(t, *f);
            if self.latest.is_none_or(|(l, _)| t >= l) {
                self.latest = Some((t, *f));
            }
        }
    }

    /// Replace the confirmed state with the server's (`state` is the match at
    /// the start of `state.tick()`), and re-run the prediction from it.
    pub fn resync(&mut self, state: Match) {
        let prev_target = self.predicted.tick();
        self.confirmed = state;
        let floor = self.confirmed.tick();
        self.arrived.retain(|&t, _| t >= floor);
        self.reports.retain(|&(t, _)| t >= floor);
        self.latest = self.arrived.last_key_value().map(|(&t, &f)| (t, f));
        if self.local_base > floor
            || floor > self.local_base.saturating_add(self.local.len() as u64)
        {
            self.local.clear();
            self.local_base = floor;
            self.input_ack = floor;
        } else {
            self.input_ack = self.input_ack.max(floor);
            self.prune_local();
        }
        let target = prev_target.clamp(
            floor,
            floor.saturating_add(u64::from(self.cfg.max_prediction)),
        );
        self.unmatched.clear();
        self.confirmed_events.retain(|&(t, _)| t < floor);
        let settled = floor.saturating_sub(EVENT_SLACK);
        self.emitted.retain(|&t, _| t >= settled && t < target);
        self.predicted = self.confirmed.clone();
        self.guesses.clear();
        self.stats.resyncs += 1;
        self.begin_rerun(floor);
        self.resimulate(target);
        let stale = target.saturating_sub(EVENT_SLACK);
        self.unmatched = self.unmatched.split_off(&stale);
    }

    /// The server has every local pad before `ack`.
    pub fn acknowledge_inputs(&mut self, ack: u64) {
        self.input_ack = self.input_ack.max(ack);
    }

    /// The first tick whose local pads the server still wants, as far as we
    /// know.
    pub fn input_ack(&self) -> u64 {
        self.input_ack
    }

    /// Local pads from tick `from` (or the oldest kept), at most `max` ticks,
    /// oldest first: `(first tick, pads per tick)`.
    pub fn local_inputs(&self, from: u64, max: usize) -> (u64, Vec<Vec<Input>>) {
        let start = from.max(self.local_base);
        let Ok(skip) = usize::try_from(start - self.local_base) else {
            return (start, Vec::new());
        };
        let run: Vec<Vec<Input>> = self.local.iter().skip(skip).take(max).cloned().collect();
        (start, run)
    }

    /// The first confirmed tick this session lacks.
    pub fn need(&self) -> u64 {
        let mut t = self.confirmed.tick();
        while self.arrived.contains_key(&t) {
            t += 1;
        }
        t
    }

    /// Checksums of confirmed states made since the last call, `(tick, sum)`.
    pub fn take_reports(&mut self) -> Vec<(u64, u64)> {
        std::mem::take(&mut self.reports)
    }

    /// The events of the ticks confirmed since the last call, `(tick,
    /// events)`, oldest first: what really happened, where the predicted
    /// world's events may be undone by a rollback (a box score wants these;
    /// sounds can't wait for them).
    pub fn take_confirmed_events(&mut self) -> Vec<(u64, Vec<Event>)> {
        std::mem::take(&mut self.confirmed_events)
    }

    /// How far the rollbacks since the last call moved the drawn world
    /// ([`Correction`]); `None` if none did. A resync's jump is not one.
    pub fn take_correction(&mut self) -> Option<Correction> {
        self.correction.take()
    }

    /// The events of the present since the last call, each once, for sound
    /// and effects: those of every tick predicted, and those a rollback's
    /// re-run makes that were not handed out already (an event the guess
    /// made and the re-run undoes has gone out and stays out; one the
    /// re-run makes, the other side's shot, goes out late rather than
    /// never).
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.fresh)
    }

    /// The present, to draw: the predicted world.
    pub fn world(&self) -> &World {
        &self.predicted.world
    }

    /// The predicted match (the world plus who each seat drives).
    pub fn current(&self) -> &Match {
        &self.predicted
    }

    /// The last state every machine agrees on.
    pub fn confirmed(&self) -> &Match {
        &self.confirmed
    }

    /// The tick the present stands at.
    pub fn tick(&self) -> u64 {
        self.predicted.tick()
    }

    pub fn local_seats(&self) -> &[u8] {
        &self.local_seats
    }

    /// Change the input delay from the next tick's pads on: a longer one
    /// holds the last pad over the ticks it skips, a shorter one drops the
    /// pads already set for the ticks it overlaps.
    pub fn set_input_delay(&mut self, delay: u32) {
        self.cfg.input_delay = delay;
    }

    pub fn config(&self) -> &SessionConfig {
        &self.cfg
    }

    pub fn stats(&self) -> SessionStats {
        self.stats
    }

    /// Change the confirmed state behind the server's back. Only for tests
    /// of the resync path.
    #[doc(hidden)]
    pub fn tamper(&mut self, f: impl FnOnce(&mut Match)) {
        f(&mut self.confirmed);
    }

    /// Step the confirmed match through the frames that have arrived, and
    /// re-run the prediction if one of them differs from its guess. Returns
    /// the ticks re-simulated.
    fn settle(&mut self) -> u64 {
        let mut wrong = false;
        // The first tick whose guess was wrong: its events and those after
        // it are made again; the ticks before it stand as handed out.
        let mut first_wrong = None;
        let reached = self.predicted.tick();
        let mut steps: Vec<(u64, Vec<Event>)> = Vec::new();
        while let Some(f) = self.arrived.remove(&self.confirmed.tick()) {
            match self.guesses.pop_front() {
                Some(g) if g == f => {}
                Some(g) => {
                    wrong = true;
                    first_wrong.get_or_insert(self.confirmed.tick());
                    if self.local_seats.iter().any(|&s| {
                        usize::from(s) < MAX_SEATS
                            && g.seats[usize::from(s)] != f.seats[usize::from(s)]
                    }) {
                        self.stats.overridden += 1;
                    }
                }
                None => {}
            }
            self.confirmed.step(&f);
            let events = &self.confirmed.world.events;
            if self.confirmed.tick() > reached || wrong {
                steps.push((self.confirmed.tick() - 1, events.clone()));
            }
            if !events.is_empty() {
                if self.confirmed_events.len() >= MAX_CONFIRMED_EVENTS {
                    self.confirmed_events.remove(0);
                }
                self.confirmed_events
                    .push((self.confirmed.tick() - 1, events.clone()));
            }
            let t = self.confirmed.tick();
            if t.is_multiple_of(self.cfg.checksum_every) {
                self.reports.push((t, self.confirmed.checksum()));
            }
        }
        self.prune_local();
        // The confirmed ticks' events where the guess was wrong or never
        // got to.
        if let Some(floor) = first_wrong {
            self.begin_rerun(floor);
        }
        for (t, events) in &steps {
            self.note_events(*t, events);
        }
        if self.confirmed.tick() >= self.predicted.tick() {
            // The confirmations overtook the prediction.
            if self.confirmed.tick() > self.predicted.tick() {
                self.stats.overtaken += 1;
            }
            if self.confirmed.tick() > self.predicted.tick() || wrong {
                let before = Correction::of(&self.predicted.world);
                let same = self.confirmed.tick() == self.predicted.tick();
                self.predicted = self.confirmed.clone();
                if same {
                    self.note_correction(&before);
                }
            }
            self.guesses.clear();
            return 0;
        }
        if !wrong {
            return 0;
        }
        let target = self.predicted.tick();
        let before = Correction::of(&self.predicted.world);
        self.predicted = self.confirmed.clone();
        self.guesses.clear();
        self.stats.rollbacks += 1;
        let n = self.resimulate(target);
        self.note_correction(&before);
        n
    }

    /// Add the move from `before` to the prediction now (the same tick) to
    /// the corrections not taken yet.
    fn note_correction(&mut self, before: &Correction) {
        let after = Correction::of(&self.predicted.world);
        self.correction
            .get_or_insert_with(Correction::default)
            .add(before, &after);
    }

    /// The ticks from `floor` on are about to be re-run: what was handed
    /// out for them waits to be matched by the re-run's events.
    fn begin_rerun(&mut self, floor: u64) {
        for (t, events) in self.emitted.split_off(&floor) {
            if !events.is_empty() {
                self.unmatched.entry(t).or_default().extend(events);
            }
        }
    }

    /// Tick `tick` made `events`: hand out those not handed out for it (or
    /// for a tick within [`EVENT_SLACK`]) before a re-run.
    fn note_events(&mut self, tick: u64, events: &[Event]) {
        for e in events {
            let kind = std::mem::discriminant(e);
            let lo = tick.saturating_sub(EVENT_SLACK);
            let seen = self
                .unmatched
                .range_mut(lo..=tick.saturating_add(EVENT_SLACK))
                .find_map(|(_, list)| {
                    let i = list
                        .iter()
                        .position(|o| std::mem::discriminant(o) == kind)?;
                    list.swap_remove(i);
                    Some(())
                })
                .is_some();
            if !seen {
                self.fresh.push(*e);
            }
        }
        self.emitted.insert(tick, events.to_vec());
        let settled = self.confirmed.tick().saturating_sub(EVENT_SLACK);
        self.emitted = self.emitted.split_off(&settled);
    }

    /// Predict from the predicted match up to tick `target`.
    fn resimulate(&mut self, target: u64) -> u64 {
        let mut n = 0;
        while self.predicted.tick() < target {
            let tick = self.predicted.tick();
            let guess = self.guess(tick);
            self.predicted.step(&guess);
            self.guesses.push_back(guess);
            self.note_events(tick, &self.predicted.world.events.clone());
            n += 1;
        }
        self.stats.resimulated += n;
        n
    }

    /// The frame to predict tick `t` with.
    fn guess(&self, t: u64) -> Frame {
        let mut f = self.latest.map(|(_, f)| f).unwrap_or_default();
        for (j, &seat) in self.local_seats.iter().enumerate() {
            if usize::from(seat) < MAX_SEATS {
                f.seats[usize::from(seat)] = Some(self.local_pad(t, j));
            }
        }
        f
    }

    /// Local seat `j`'s pad at tick `t`: as recorded, else the newest held.
    fn local_pad(&self, t: u64, j: usize) -> Input {
        let entry = t
            .checked_sub(self.local_base)
            .and_then(|k| usize::try_from(k).ok())
            .and_then(|k| self.local.get(k))
            .or(self.local.back());
        entry.map_or(Input::default(), |pads| pads[j])
    }

    /// Record the pads set for tick `t`, holding the last ones over any gap.
    fn commit_pads(&mut self, t: u64) {
        let mut end = self.local_base.saturating_add(self.local.len() as u64);
        if end > t {
            return;
        }
        let held = self
            .local
            .back()
            .cloned()
            .unwrap_or_else(|| vec![Input::default(); self.local_seats.len()]);
        while end < t {
            self.local.push_back(held.clone());
            end += 1;
        }
        self.local.push_back(self.pads.clone());
    }

    /// Forget local pads that neither a guess nor the server needs.
    fn prune_local(&mut self) {
        let keep_from = self
            .confirmed
            .tick()
            .min(self.input_ack)
            .max(self.confirmed.tick().saturating_sub(1024));
        while self.local_base < keep_from && self.local.len() > 1 {
            self.local.pop_front();
            self.local_base += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::MatchSetup;
    use street_sim::{button, math};

    fn start() -> Match {
        let s = MatchSetup::standard(Default::default(), 4);
        Match::new(s.world, s.seat_teams)
    }

    fn pad(t: u64, salt: u64) -> Input {
        let a = (t + salt * 37) as f32 * 0.05;
        let buttons = if (t / 7 + salt).is_multiple_of(5) {
            button::SHOOT | button::PASS
        } else {
            0
        };
        Input::moving([math::sin(a), math::cos(a)]).with(buttons)
    }

    /// The server's view: seats 0 and 1 driven with known pads.
    fn frame(t: u64) -> Frame {
        let mut f = Frame::default();
        f.seats[0] = Some(pad(t, 0));
        f.seats[1] = Some(pad(t, 1));
        f
    }

    #[test]
    fn late_confirmations_roll_back_to_the_truth() {
        let cfg = SessionConfig {
            input_delay: 0,
            ..Default::default()
        };
        let mut s = Session::new(start(), vec![0], cfg);
        let mut truth = start();
        for t in 0..3000u64 {
            s.add_local_input(0, pad(t, 0));
            s.advance().expect("not stalled");
            // Confirmations arrive 8 ticks late, in bursts of 4.
            if t >= 8 && t % 4 == 0 {
                let from = t - 8;
                let frames: Vec<Frame> = (from..from + 4).map(frame).collect();
                s.confirm(from, &frames);
            }
        }
        s.advance();
        for t in 0..s.confirmed().tick() {
            truth.step(&frame(t));
        }
        assert_eq!(s.confirmed().checksum(), truth.checksum());
        assert!(
            s.stats().rollbacks > 0,
            "seat 1's pads change, so guesses miss"
        );
        // Catch the prediction up with every frame: it must equal the truth.
        let end = s.tick();
        let rest: Vec<Frame> = (s.confirmed().tick()..end).map(frame).collect();
        s.confirm(s.confirmed().tick(), &rest);
        s.advance();
        for t in truth.tick()..end {
            truth.step(&frame(t));
        }
        assert_eq!(s.confirmed().checksum(), truth.checksum());
    }

    /// The events handed out for sound are what really happened: each of
    /// the truth's, though the guess missed it and a re-run made it, goes
    /// out (late, not never), and few the guess made and undid. Taking the
    /// newest tick's events alone, as the game once did, lost the other
    /// side's.
    #[test]
    fn every_event_that_happened_is_handed_out_once() {
        use std::collections::HashMap;
        let cfg = SessionConfig {
            input_delay: 0,
            ..Default::default()
        };
        let mut s = Session::new(start(), vec![0], cfg);
        let mut truth = start();
        let kind = |e: &Event| {
            format!("{e:?}")
                .split([' ', '{', '('])
                .next()
                .unwrap()
                .to_owned()
        };
        let (mut real, mut handed, mut newest) = (
            HashMap::<String, i64>::new(),
            HashMap::<String, i64>::new(),
            HashMap::<String, i64>::new(),
        );
        // Long enough that the newest tick alone loses some (9000: two of
        // 425; 6000 lost none once the tip's stands and bars were the
        // original's).
        let ticks = 9000u64;
        for t in 0..ticks {
            s.add_local_input(0, pad(t, 0));
            s.advance().expect("not stalled");
            for e in &s.world().events {
                *newest.entry(kind(e)).or_default() += 1;
            }
            for e in s.take_events() {
                *handed.entry(kind(&e)).or_default() += 1;
            }
            if t >= 8 && t % 4 == 0 {
                let from = t - 8;
                let frames: Vec<Frame> = (from..from + 4).map(frame).collect();
                s.confirm(from, &frames);
            }
        }
        // The truth up to where the session's present stands.
        for t in 0..s.tick() {
            truth.step(&frame(t));
            for e in &truth.world.events {
                *real.entry(kind(e)).or_default() += 1;
            }
        }
        let (mut missed, mut extra, mut missed_before, mut total) = (0, 0, 0, 0);
        for (k, &n) in &real {
            let h = handed.get(k).copied().unwrap_or(0);
            let o = newest.get(k).copied().unwrap_or(0);
            missed += (n - h).max(0);
            extra += (h - n).max(0);
            missed_before += (n - o).max(0);
            total += n;
        }
        println!(
            "{total} events: missed {missed}, extra {extra}; newest tick alone missed {missed_before}"
        );
        assert!(total > 100, "a busy match: {total}");
        assert!(missed * 100 <= total, "missed {missed} of {total}");
        assert!(extra * 20 <= total, "extra {extra} of {total}");
        assert!(missed_before > missed, "the old way lost more");
    }

    /// The confirmed events are the truth's, tick for tick, however the
    /// prediction guessed.
    #[test]
    fn confirmed_events_are_what_really_happened() {
        let cfg = SessionConfig {
            input_delay: 0,
            ..Default::default()
        };
        let mut s = Session::new(start(), vec![0], cfg);
        let mut got = Vec::new();
        for t in 0..3000u64 {
            s.add_local_input(0, pad(t, 0));
            s.advance().expect("not stalled");
            if t >= 8 && t % 4 == 0 {
                let from = t - 8;
                let frames: Vec<Frame> = (from..from + 4).map(frame).collect();
                s.confirm(from, &frames);
            }
            got.extend(s.take_confirmed_events());
        }
        let mut truth = start();
        let mut want = Vec::new();
        for t in 0..s.confirmed().tick() {
            truth.step(&frame(t));
            if !truth.world.events.is_empty() {
                want.push((t, truth.world.events.clone()));
            }
        }
        assert!(!want.is_empty(), "something happens in 3000 ticks");
        assert_eq!(got, want);
    }

    #[test]
    fn prediction_stops_at_the_limit() {
        let cfg = SessionConfig {
            max_prediction: 10,
            ..Default::default()
        };
        let mut s = Session::new(start(), vec![0], cfg);
        for _ in 0..10 {
            assert!(s.advance().is_some());
        }
        assert!(s.advance().is_none());
        s.confirm(0, &[Frame::default(); 3]);
        assert!(s.advance().is_some());
    }

    #[test]
    fn local_pads_are_kept_until_acknowledged() {
        let mut s = Session::new(start(), vec![2], SessionConfig::default());
        for t in 0..20 {
            s.add_local_input(2, pad(t, 0));
            s.advance();
        }
        // Delay 2: ticks 0 and 1 hold the default, then the pads from tick 2.
        let (first, run) = s.local_inputs(0, 64);
        assert_eq!(first, 0);
        assert_eq!(run.len(), 22);
        assert_eq!(run[0][0], Input::default());
        assert_eq!(run[2][0], pad(0, 0));
        s.acknowledge_inputs(15);
        s.confirm(0, &[Frame::default(); 18]);
        s.advance();
        let (first, _) = s.local_inputs(0, 64);
        assert_eq!(first, 15);
    }

    #[test]
    fn confirm_and_resync_handle_overflow_and_large_jumps() {
        let cfg = SessionConfig {
            max_prediction: 10,
            input_delay: 2,
            ..Default::default()
        };
        let mut s = Session::new(start(), vec![0], cfg);
        // u64::MAX must never overflow or panic in confirm.
        s.confirm(u64::MAX, &[Frame::default(); 4]);
        assert!(s.arrived.is_empty());

        for t in 0..5 {
            s.add_local_input(0, pad(t, 0));
            assert!(s.advance().is_some());
        }

        // Forward jump to tick 1_000_000 resets local ring and keeps advance bounded.
        let mut future = start();
        future.tick = 1_000_000;
        future.world.tick = 1_000_000;
        s.resync(future);
        assert_eq!(s.tick(), 1_000_000);
        assert_eq!(s.local_base, 1_000_000);
        assert_eq!(s.input_ack, 1_000_000);
        assert!(s.local.is_empty());
        assert!(s.advance().is_some());
        assert!(s.local.len() <= 4);

        // Backward jump caps resimulation to max_prediction.
        let mut back = start();
        back.tick = 100;
        back.world.tick = 100;
        s.resync(back);
        assert_eq!(s.tick(), 110);
        assert_eq!(s.guesses.len(), 10);
    }

    #[test]
    fn resync_updates_latest_from_retained_arrived_frames() {
        let mut s = Session::new(start(), vec![0], SessionConfig::default());
        let mut remote = Frame::default();
        remote.seats[1] = Some(pad(1, 0));
        s.confirm(5, &[remote]);
        assert_eq!(s.latest, Some((5, remote)));

        // Forward jump past confirmed frames clears stale pre-floor latest.
        let mut forward = start();
        forward.tick = 500;
        forward.world.tick = 500;
        s.resync(forward);
        assert_eq!(s.latest, None);

        // Drift resync keeping post-floor arrived frame preserves latest.
        s.confirm(505, &[remote]);
        let mut keep = start();
        keep.tick = 500;
        keep.world.tick = 500;
        s.resync(keep);
        assert_eq!(s.latest, Some((505, remote)));
    }

    #[test]
    fn confirm_window_and_local_prune_are_bounded() {
        let mut s = Session::new(
            start(),
            vec![0],
            SessionConfig {
                max_prediction: 10,
                ..SessionConfig::default()
            },
        );
        s.confirm(5_000, &[Frame::default()]);
        assert!(s.arrived.is_empty());
        s.confirm(1_024, &[Frame::default()]);
        assert!(s.arrived.contains_key(&1_024));

        let mut far = start();
        far.tick = 2_000;
        far.world.tick = 2_000;
        s.confirmed = far;
        s.local_base = 0;
        s.local = (0..1_500)
            .map(|_| vec![Input::default(); MAX_SEATS])
            .collect();
        s.input_ack = 0;
        s.prune_local();
        assert_eq!(s.local_base, 2_000 - 1_024);
    }

    #[test]
    fn resync_clears_unmatched_and_prunes_future_emitted_and_confirmed_events() {
        let cfg = SessionConfig {
            max_prediction: 5,
            input_delay: 0,
            ..Default::default()
        };
        let mut s = Session::new(start(), vec![0], cfg);
        let ev = Event::Dunk { player: 0, hoop: 0 };
        s.unmatched.insert(50, vec![ev]);
        s.unmatched.insert(500, vec![ev]);
        s.emitted.insert(50, vec![ev]);
        s.emitted.insert(500, vec![ev]);
        s.confirmed_events.push((90, vec![ev]));
        s.confirmed_events.push((100, vec![ev]));
        s.confirmed_events.push((250, vec![ev]));
        s.predicted.tick = 500;
        s.predicted.world.tick = 500;

        // Backward resync to tick 100 (target clamped to 105): clears old unmatched,
        // drops future confirmed_events (>= 100), and prunes stale/future emitted.
        let mut back = start();
        back.tick = 100;
        back.world.tick = 100;
        s.resync(back);
        assert!(s.unmatched.is_empty(), "{:?}", s.unmatched);
        assert!(
            s.emitted.keys().all(|&t| (98..105).contains(&t)),
            "{:?}",
            s.emitted.keys().collect::<Vec<_>>()
        );
        assert_eq!(s.confirmed_events, vec![(90, vec![ev])]);
    }

    #[test]
    fn local_inputs_and_saturating_ticks_handle_u64_max() {
        let mut s = Session::new(start(), vec![0], SessionConfig::default());
        assert!(s.advance().is_some());
        let (start_tick, run) = s.local_inputs(u64::MAX, 16);
        assert_eq!(start_tick, u64::MAX);
        assert!(run.is_empty());

        // note_events near u64::MAX must not overflow EVENT_SLACK range.
        let ev = Event::Dunk { player: 0, hoop: 0 };
        s.note_events(u64::MAX, &[ev]);
        assert!(s.emitted.contains_key(&u64::MAX));

        // advance near u64::MAX must not overflow commit_pads(tick + input_delay).
        let mut high = start();
        high.tick = u64::MAX - 1;
        high.world.tick = u64::MAX - 1;
        let mut s_high = Session::new(high, vec![0], SessionConfig::default());
        assert!(s_high.advance().is_some());
    }

    #[test]
    fn rollback_across_replay_hold_and_level2_burst_hold_matches_truth() {
        use street_sim::replay::{Context, Gates};
        use street_sim::{Basket, Phase};

        // Build a match actively holding inside a cancellable team-1 instant replay
        // AND carrying a full `LEVEL2_BURST_HOLD` (31 ticks).
        let mut base = start();
        base.world.phase = Phase::Live;
        base.world.replays = 0; // Always: Score triggers an offered instant replay.
        base.world.teams[0].human = true;
        base.world.teams[1].human = true;
        let mut quiet = Frame::default();
        quiet.seats[0] = Some(Input::default());
        quiet.seats[1] = Some(Input::default());
        for _ in 0..40 {
            base.step(&quiet);
        }
        base.replays.director.observe(
            &base.world,
            &[
                Event::Score {
                    team: 1,
                    player: 3,
                    points: 2,
                    basket: Basket::Jumper { long: false },
                },
                Event::ReplayRoll { draw: 0 },
            ],
            &mut base.replays.manager,
            Context {
                gates: Gates::default(),
                lesson: false,
            },
        );
        while !base.replays.holds_world() {
            base.step(&quiet);
        }
        assert!(base.replays.holds_world());
        assert!(base.replays.manager.offered());
        base.burst_hold = crate::game::LEVEL2_BURST_HOLD;

        let t0 = base.tick();
        let w0 = base.world.tick;
        let mut truth = base.clone();
        let mut session = Session::new(
            base,
            vec![0],
            SessionConfig {
                input_delay: 0,
                max_prediction: 48,
                ..Default::default()
            },
        );

        // Local seat 0 moves its stick without pressing cancel; remote seat 1 sends
        // `button::PASS` at +10 to cancel the replay while `LEVEL2_BURST_HOLD` holds
        // gameplay through +31.
        let seat0 = |t: u64| {
            let a = t as f32 * 0.05;
            Input::moving([math::sin(a), math::cos(a)])
        };
        let mut frames = Vec::with_capacity(40);
        for dt in 0..40u64 {
            let mut f = quiet;
            f.seats[0] = Some(seat0(t0 + dt));
            if dt == 10 {
                f.seats[1] = Some(Input::default().with(button::PASS));
            }
            truth.step(&f);
            frames.push(f);
        }
        assert!(
            !truth.replays.holds_world() && truth.burst_hold == 0 && truth.world.tick > w0,
            "truth must cancel the replay at +10 and resume world ticks after burst_hold at +31"
        );

        // Client predicts 39 ticks without knowing about remote seat 1's cancel at +10,
        // so its prediction stays frozen in replay hold past +31 until confirmation arrives.
        for dt in 0..39u64 {
            session.add_local_input(0, seat0(t0 + dt));
            assert!(session.advance().is_some());
        }
        assert_eq!(
            session.current().world.tick,
            w0,
            "without seat-1 cancel, prediction stayed held in the replay"
        );

        // Confirm through +20 while predicted at +39, then advance tick +39 so
        // settlement rolls back across both the +10 replay-hold cancel and the +31
        // LEVEL2_BURST_HOLD exit.
        session.confirm(t0, &frames[..20]);
        session.add_local_input(0, seat0(t0 + 39));
        let adv = session.advance().expect("tick +39 advances after rollback");
        assert!(adv.rolled_back > 0);
        assert!(session.stats().rollbacks > 0);
        // Confirm the remaining ticks through +40 and settle for exact parity with truth.
        session.confirm(t0 + 20, &frames[20..]);
        session.settle();
        assert!(session.confirmed().tick() > session.confirmed().world.tick);
        assert_eq!(session.confirmed().tick(), truth.tick());
        assert_eq!(session.confirmed().world.tick, truth.world.tick);
        assert_eq!(session.confirmed().checksum(), truth.checksum());
        assert_eq!(session.current().checksum(), truth.checksum());
    }

    #[test]
    fn resync_mid_replay_and_mid_burst_preserves_clock_split_and_prunes_events() {
        use street_sim::replay::{Gates, INSTANT_SPEED, mode};
        use street_sim::{BallState, Phase};

        let mut init = start();
        init.world.phase = Phase::Live;
        init.world.ball.state = BallState::Held(0);
        let mut s = Session::new(
            init,
            vec![0],
            SessionConfig {
                max_prediction: 24,
                input_delay: 0,
                ..Default::default()
            },
        );
        for _ in 0..20 {
            s.add_local_input(0, Input::default());
            assert!(s.advance().is_some());
        }
        assert_eq!(s.tick(), 20);

        let ev = Event::Dunk { player: 0, hoop: 0 };
        for t in [10u64, 15, 19] {
            s.unmatched.insert(t, vec![ev]);
            s.confirmed_events.push((t, vec![ev]));
        }

        // Snapshot mid-replay and mid-burst with split clocks: match tick 15, world tick 5.
        let mut snap = start();
        for _ in 0..5 {
            snap.step(&Frame::default());
        }
        snap.replays
            .manager
            .request(INSTANT_SPEED, 30, 0, mode::SHOT, Gates::default());
        snap.step(&Frame::default());
        assert!(snap.replays.holds_world());
        snap.tick = 15;
        snap.world.tick = 5;
        snap.burst_hold = 10;

        s.resync(snap);
        assert_eq!(s.stats().resyncs, 1);
        assert!(s.unmatched.is_empty());
        assert_eq!(s.confirmed_events, vec![(10, vec![ev])]);
        assert_eq!(s.confirmed().tick(), 15);
        assert_eq!(s.confirmed().world.tick, 5);
        assert_eq!(s.current().tick(), 20);
        assert_eq!(s.current().world.tick, 5);
        assert_eq!(s.current().burst_hold, 5);
    }
}
