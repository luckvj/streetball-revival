//! The held ball on whatever clip the holder's channel plays, as the
//! original's ball update places it, and the clips of the moves that hold
//! it. Traced raw 2026-10-16 (docs/TRACE.md "The held ball on the
//! holder's clip").
//!
//! `FUN_0014e060` runs every update the ball has a holder (ball+0xf4; a
//! pass's windup, ball state 4 until the row's callback 38, included). It
//! reads the holder's channel 0 (channel 1 or 2 only when its flags have
//! 4, which no held ball of the played captures shows), and places the
//! ball by that clip: on a dribbling clip (a frame with 0x10) in flight
//! between the hand and the floor ([`crate::dribble`]), on any other in
//! the hand its frame holds out (`FUN_0014da20` on the model's bones: both
//! hands' midpoint on 0xc, the right on 8, else the left), whatever the
//! move: the gait, a trick, a shot, a dunk, a lay-up, a pass, a catch. The
//! release callbacks then launch the ball from where it lies (the played
//! captures' first free step is the launch velocity from the held ball of
//! the update before, every pass and shot), so the release points are
//! the clips' hands.
//!
//! Through a blend (the channel's flag 0x200000, from the blend opcode
//! `8e`, `FUN_001978b0`) the clip read is the blend's target at its start
//! frame (+0x54, +0x60), on the model posed in the blend, and the ball
//! eases from where it was when the blend began: the opcode stores the
//! ball's offset from the actor in his own frame (`FUN_00193300`: channel
//! +0xa0, valid with +0xb0), unless the hands of the clip going out
//! (+0x14) and of the target's start meet (both, the same one, or the one
//! the target holds), and the ball update lays it at the stored point
//! times `1 − c/n` plus the hand's times `c/n` (`0x14f2c4..0x14f40c`, `c`,
//! `n` the blend's counter and length). Waits and play-outs clear +0xb0; a
//! blend starting while it is still set stores anew without the test.
//!
//! The live hand (actor+0x25c, [`crate::dribble::live_hand`]) follows the
//! clip the ball is held on; the receiver's catch row's flags 0x400 and
//! 0x200 set it at the release (`FUN_001611d8`, `0x16256c`).
//!
//! The moves' clips: the shot, dunk, lay-up and pass scripts compiled from
//! the executable along the path the simulation takes ([`SHOT_STEPS`],
//! [`FAKE_STEPS`], [`MOVE_STEPS`], [`PASS_STEPS`]; `tests/trick_disc.rs`
//! reads them again) and run from the press on [`crate::trick::Run`]'s
//! clock to the action's script tick, as the display plays them. The
//! blends' alternates are picked at the press ([`ChannelStart`]): `f8`
//! the live left hand, `f2` a left-hander (actor+0xc0), `ec` his side.
//!
//! The jumps' own opcodes are steps the flight reads ([`crate::jump`]), and
//! a `98` record test over its two branches picks one by the channel's
//! record. The planted points (`93`..`95`) hold their bones where the
//! last update posed them ([`crate::jump`]). The rewrite's own, labelled:
//! `a9` (the glass aim) is not modelled. A blend's step-matched start (`-9`, one pass row, `0x454f5c`)
//! is [`foot_sync`]'s. The gait channel's own blends (a change of row over
//! 6 updates) show through [`World::channel`] too.

use crate::pose;
use crate::trick::{self, FOOT_SYNC, Run, Shown, Step};
use crate::{Action, BallState, Player, World, timing};

use crate::jump;
use crate::trick::CURRENT;
use crate::trick::Select::{Asked, Handed, Side};
use crate::trick::Step::{
    Aim, Bits, Blend, Call, Carry, Clear, Dive, Either, End, Flags, Flight, Hang, Hop, Knock, Land,
    Pick, Plant, PlayOut, Reach, Rise, Scale, Shove, Slide, StayUp, Stop, Test, Toward, TowardBall,
    TowardByHand, Unplant, Wait, Want,
};

include!("held_tables.rs");

/// What a script on a player's channel 0 started from, recorded at its
/// press: the simulation runs the script again from its start each update
/// to know the clip ([`World::channel`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelStart {
    /// The script's address (a record for another script is not read).
    pub script: u32,
    /// The clip the channel showed (record and frame), held through the
    /// first blend.
    pub from: Option<(u16, f32)>,
    /// The live left hand (`f8`) and his side (`ec`) at the press.
    pub left: bool,
    pub side: bool,
    /// The pelvis's facing word as the model showed it when the script
    /// went in (`FUN_00154230` on the matrices the last update left), for
    /// its first blend's heading match.
    pub pelvis: Option<i16>,
    /// The units that match turned the held clip (`FUN_00196698(channel,
    /// 1)` turns +0xbc back so the world pose holds).
    pub turn: i16,
    /// The pose the channel showed (`FUN_001935c8` copies the output to
    /// +0xbc): a stand's or the gait's, blends and all; None for another
    /// script's, which holds [`ChannelStart::from`].
    pub held: Option<pose::Held>,
    /// The script's own test answered as it starts ([`trick::Run::asked`]:
    /// an air pass's callback 41, the target's side).
    pub asked: bool,
}

/// `jumpshot_360`'s script, the one with callback 14's test.
const JUMPSHOT_360: u32 = 0x44e6a7;

/// What a player's channel 0 shows this update.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    /// The record and frame (a blend's target at its start frame) and the
    /// blend's weight.
    pub shown: Shown,
    /// The clip held through a blend.
    pub from: Option<(u16, f32)>,
    /// A blend's counter and length (+0x70, +0x6c).
    pub counter: Option<(u16, u16)>,
    /// His gait (the cycle wraps): no script.
    pub gait: bool,
    /// The units the first blend's heading match turned the held clip.
    pub turn: i32,
    /// The pose held through the first blend, when the channel showed one
    /// ([`ChannelStart::held`]).
    pub held: Option<pose::Held>,
    /// Under a running catch's row (channel 2 with flag 4, bones 9..21)
    /// the clip channel 0 carries on, record and frame: the pose step
    /// writes its root and bones 0..8 into the model.
    pub lower: Option<(u16, f32)>,
    /// Opcode `92` at a running catch row's end (`FUN_00198540`): channel
    /// 2 linked to channel 0 (+0x58 0) blends from the row's last pose
    /// (record, frame, held at +0xbc) into channel 0's over 5 updates, the
    /// weight of channel 0's on bones 9..21.
    pub upper_from: Option<(u16, f32, f32)>,
}

/// The ball's offset from its holder in his own frame, stored by a blend's
/// start (channel +0xa0 while +0xb0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub player: usize,
    pub local: [f32; 3],
}

/// `ec`'s test (`FUN_001978b0`, raw `0x197a00..0x197a58`): the alternate
/// when his z lies on the other side of zero from the side his team
/// attacks (`FUN_001404e0`'s sign).
pub fn other_side(p: &Player) -> bool {
    let side = crate::restart::side(p.team);
    let z = p.position[1];
    (side > 0.0 && z < 0.0) || (side < 0.0 && z > 0.0)
}

/// A shot script's tail past its landing wait (`Land`): the updates its
/// waits take until its `91 00` gives the locomotion back, and the
/// play-out's (`8c`) after it; none for a script without a landing wait.
pub fn shot_tail(script: u8) -> (u16, u16) {
    use crate::trick::Step;
    let Some(steps) = SHOT_STEPS.get(usize::from(script)) else {
        return (0, 0);
    };
    let Some(land) = steps.iter().position(|s| matches!(s, Step::Land { .. })) else {
        return (0, 0);
    };
    let mut waits = 0u16;
    let mut rest = steps[land + 1..].iter();
    for s in rest.by_ref() {
        match s {
            Step::Wait { n, .. } => waits += u16::from(*n),
            Step::Flags(0) => break,
            _ => {}
        }
    }
    let playout = rest
        .find_map(|s| match s {
            Step::PlayOut { n, .. } => Some(*n),
            _ => None,
        })
        .unwrap_or(0);
    (waits, playout)
}

/// The script, its steps and the updates it has run for a scripted move;
/// a fadeaway's the check it jumped at from its shot.
struct Scripted {
    address: u32,
    steps: &'static [Step],
    updates: i32,
    check: Option<i32>,
    /// A dunk's hang on the rim, once callback 28 has answered.
    hang: Option<bool>,
}

/// The script tick a pump fake is over at (`FAKE_STEPS`): shot `script`'s
/// path through callback 20's answer (`85 14` falls through, the heave's
/// `84 14` jumps) run to its `End`, where the channel goes on to the
/// stand. The played captures' fakes: the stepback's at 18, `legkick_1`'s
/// at 22, the heave's at 8 (the tap's update the script's 12, 14 and 8).
pub fn fake_end(script: usize) -> Option<i32> {
    static ENDS: std::sync::OnceLock<Vec<Option<i32>>> = std::sync::OnceLock::new();
    let ends = ENDS.get_or_init(|| {
        FAKE_STEPS
            .iter()
            .map(|steps| {
                if steps.is_empty() {
                    return None;
                }
                let mut run = Run::new(false, 0);
                for _ in 0..600 {
                    run.step(steps, 0.0);
                    if run.done {
                        return Some(i32::from(run.tick));
                    }
                }
                None
            })
            .collect()
    });
    ends.get(script).copied().flatten()
}

/// The steps of a dunk's, lay-up's or leap's row ([`timing::move_row`]).
pub fn move_row_steps(row: u8) -> Option<&'static [Step]> {
    let r = usize::from(row);
    MOVE_STEPS
        .get(r)
        .or_else(|| {
            let r = r.checked_sub(MOVE_STEPS.len())?;
            LEAP_STEPS.get(r).or_else(|| {
                let r = r.checked_sub(LEAP_STEPS.len())?;
                EXTRA_STEPS.get(r).or_else(|| {
                    let r = r.checked_sub(EXTRA_STEPS.len())?;
                    PUTBACK_STEPS.get(r).or_else(|| {
                        let r = r.checked_sub(PUTBACK_STEPS.len())?;
                        FINISH_STEPS
                            .get(r)
                            .or_else(|| ADVANCED_STEPS.get(r.checked_sub(FINISH_STEPS.len())?))
                    })
                })
            })
        })
        .copied()
}

fn scripted(action: &Action) -> Option<Scripted> {
    let plain = |address: u32, steps: &'static [Step], tick: i32| Scripted {
        address,
        steps,
        updates: tick,
        check: None,
        hang: None,
    };
    match *action {
        Action::Shooting {
            script,
            tick,
            stall,
            fade,
            check,
            ..
        } => {
            let s = usize::from(script);
            let tick = i32::from(tick) - i32::from(stall);
            let address = timing::SHOT_SCRIPTS.get(s)?.script;
            if fade && s == timing::FADEAWAY {
                // The check's `84 17` jumps into `jumpshot_1_fadeaway`: the
                // channel goes on from the shot's clip at the check.
                Some(Scripted {
                    address,
                    steps: SHOT_STEPS[s],
                    updates: tick - i32::from(check),
                    check: Some(i32::from(check)),
                    hang: None,
                })
            } else {
                Some(plain(address, SHOT_STEPS[s], tick))
            }
        }
        Action::PumpFake { script, tick, .. } => {
            let s = usize::from(script);
            let address = timing::SHOT_SCRIPTS.get(s)?.script;
            let steps = FAKE_STEPS[s];
            (!steps.is_empty()).then(|| plain(address, steps, i32::from(tick)))
        }
        Action::Dunking {
            row, tick, hang, ..
        } => {
            let address = timing::move_row(row)?.script;
            Some(Scripted {
                hang,
                ..plain(address, move_row_steps(row)?, i32::from(tick))
            })
        }
        Action::Layup { row, tick, .. } => {
            let address = timing::move_row(row)?.script;
            Some(plain(address, move_row_steps(row)?, i32::from(tick)))
        }
        Action::Dive { script, tick } => {
            let s = usize::from(script);
            let address = *timing::DIVE_SCRIPTS.get(s)?;
            Some(plain(address, DIVE_STEPS[s], i32::from(tick)))
        }
        Action::Passing { row, tick, .. } => {
            let r = usize::from(row);
            let address = timing::PASS_ROWS.get(r)?.script;
            Some(plain(address, PASS_STEPS[r], i32::from(tick)))
        }
        _ => None,
    }
}

/// `steps` run `updates` updates from their press (the press update the
/// first), the blends picked by `start`, a landing wait lasting until tick
/// `land_at` (-1: one update), callback 28's answer `hang`, and what the
/// last update ran.
#[allow(clippy::too_many_arguments)]
fn replay(
    steps: &'static [Step],
    updates: i32,
    left: bool,
    handed: bool,
    side: bool,
    land_at: i16,
    hang: Option<bool>,
    flight: impl Fn(i32) -> u8,
) -> (Run, trick::Ran) {
    replay_footed(
        steps,
        updates,
        left,
        handed,
        side,
        land_at,
        hang,
        flight,
        (0, false),
    )
}

/// [`replay`] with the [`FOOT_SYNC`] blends' start `foot`.
#[allow(clippy::too_many_arguments)]
fn replay_footed(
    steps: &'static [Step],
    updates: i32,
    left: bool,
    handed: bool,
    side: bool,
    land_at: i16,
    hang: Option<bool>,
    flight: impl Fn(i32) -> u8,
    (foot, asked): (u8, bool),
) -> (Run, trick::Ran) {
    let mut run = Run::new(left, 0).picking(handed, side).footed(foot);
    run.asked = asked;
    run.land_at = land_at;
    run.hang = hang;
    let mut ran = trick::Ran::default();
    for k in 0..updates.clamp(0, 600) {
        run.flight = flight(k);
        ran = run.step(steps, 0.0);
        if run.done {
            break;
        }
    }
    (run, ran)
}

/// A scripted move's channel as the flight reads it ([`World::move_steps`]).
pub(crate) struct MoveSteps {
    /// The script's address and the updates its channel has run.
    pub script: u32,
    pub updates: i32,
    /// What it showed the update before, and now.
    pub before: Option<Shown>,
    pub after: Shown,
    /// What this update ran (its steps saw `ran.mid`).
    pub ran: trick::Ran,
    /// The landing tick the replay used.
    pub land_at: i16,
    /// The clip held through its first blend.
    pub from: Option<(u16, f32)>,
    /// The units its heading match turned that clip.
    pub turn: i32,
    /// The pose held in its place ([`ChannelStart::held`]).
    pub held: Option<pose::Held>,
    /// The script has run out (its `End` this update or before).
    pub done: bool,
}

impl World {
    /// A script about to start on `i`'s channel 0 at `address`: the clip
    /// it starts from, his live hand and his side, for [`World::channel`].
    pub(crate) fn begin_script(&mut self, i: usize, address: u32) {
        self.release_box_out(i);
        // What the channel showed (`FUN_001935c8` copies the last output):
        // a pass pressed out of another move keeps that move's clip (the
        // press has cleared it; [`World::pass_from`]); a stand begun this
        // update has not posed yet, so its own source.
        let from = self
            .pass_from
            .filter(|&(k, _)| k == i)
            .map(|(_, f)| f)
            .or_else(|| match self.players[i].stand {
                Some(s) if s.run.tick <= 0 => s.from,
                _ => self.channel(i).and_then(|c| match c.shown.blend {
                    Some(_) => c.from,
                    None => c.shown.record.map(|r| (r, c.shown.frame)),
                }),
            });
        // A pass pressed out of another move: the model that move showed
        // (the press has cleared it; [`World::pass_yaw`]).
        let pressed_out = self
            .pass_yaw
            .filter(|&(k, _)| k == i)
            .map(|(_, w)| w as i16);
        let pelvis = pressed_out
            .or_else(|| self.stand_begun_pelvis(i))
            .or_else(|| {
                self.actor_pose(i)
                    .map(|pose| trick::pelvis_word(&pose) as i16)
            });
        let held = self
            .poses
            .get()
            .and_then(|poses| match self.players[i].stand {
                // A stand begun this update whose first step has run
                // (its script runs at once): its output so far.
                _ if self.stand_begun_now(i).is_some() => self.stand_begun_now(i),
                _ if self.shown_at_start(i).is_some() => self.shown_at_start(i),
                Some(s) if s.run.tick <= 0 => s.held,
                Some(s) => s.local(poses),
                None => match self.channel(i) {
                    Some(c) if c.gait => self.gait_local(i),
                    _ => None,
                },
            });
        // `jumpshot_360`'s `84 0e` (callback 14, `FUN_001777d8`): the
        // model's yaw as the update before left it (`FUN_00154230`) at or
        // past the facing toward the rim (`FUN_0016f260`) takes the test's
        // branch, the other clip. (The passes' tests are answered by the
        // pass start, [`World::wind_up`].)
        let asked = address == JUMPSHOT_360 && {
            let p = &self.players[i];
            let yaw = pelvis.map_or(timing::facing_word(p.heading), i32::from);
            timing::angle_diff(yaw, self.to_rim(i, p.position)) >= 0
        };
        let p = &mut self.players[i];
        p.channel_start = Some(ChannelStart {
            script: address,
            from,
            left: p.gait_channel.hand == 2,
            side: other_side(p),
            pelvis,
            turn: 0,
            held,
            asked,
        });
        // The script replaces the channel's (`FUN_0019c2f8`): a stand his
        // locomotion started this update (a free holder's pass goes in
        // after it) ends with it.
        p.stand = None;
    }

    /// A dunk's or lay-up's script about to start (`row` of
    /// [`timing::MOVE_ROWS`]; none for the putback's own clock).
    pub(crate) fn begin_move(&mut self, i: usize, row: u8) {
        if let Some(r) = timing::move_row(row) {
            self.begin_script(i, r.script);
        }
    }

    /// The [`FOOT_SYNC`] start for `steps` begun from the clip `from` with
    /// the live left hand `left` ([`foot_sync`]); 0 without one.
    fn foot_of(&self, steps: &[Step], from: Option<(u16, f32)>, left: bool) -> u8 {
        let Some(poses) = self.poses.get() else {
            return 0;
        };
        let Some((record, frame)) = from else {
            return 0;
        };
        steps
            .iter()
            .find_map(|s| match *s {
                Step::Blend {
                    start: FOOT_SYNC,
                    records,
                    ..
                } => Some(records[usize::from(left)]),
                _ => None,
            })
            .map_or(0, |to| foot_sync(poses, (record, frame as i32), to))
    }

    /// A passout to himself's flight in updates once the ball is away
    /// (its `8d ee F ef`, [`trick::Step::Flight`]: the clip runs to the
    /// catch's frame over it; the third attract match's Back 2 Papa from
    /// update 750), else none.
    fn toss_flight(&self, i: usize) -> u8 {
        self.passout
            .filter(|po| po.passer == i)
            .map_or(0, |po| po.flight)
    }

    /// `i`'s scripted move's channel as the last update left it: its run
    /// replayed to now (the leaper's span the lob reads, [`crate::leap`]).
    pub(crate) fn move_run(&self, i: usize) -> Option<Run> {
        let p = &self.players[i];
        let s = scripted(&p.action)?;
        let first = p.channel_start.filter(|x| x.script == s.address);
        let (left, side) = first.map_or((p.gait_channel.hand == 2, other_side(p)), |x| {
            (x.left, x.side)
        });
        let foot = self.foot_of(s.steps, first.and_then(|x| x.from), left);
        let (run, _) = replay_footed(
            s.steps,
            s.updates,
            left,
            p.left_handed,
            side,
            p.flight.landing,
            s.hang,
            |_| self.toss_flight(i),
            (foot, first.is_some_and(|x| x.asked)),
        );
        Some(run)
    }

    /// What `i`'s scripted move's channel will show `ahead` updates on, its
    /// run replayed that far (`FUN_00330f98` reads the channel's frame plus
    /// its step times the updates).
    pub(crate) fn move_shown_ahead(&self, i: usize, ahead: i32) -> Option<crate::trick::Shown> {
        let p = &self.players[i];
        let s = scripted(&p.action)?;
        let first = p.channel_start.filter(|x| x.script == s.address);
        let (left, side) = first.map_or((p.gait_channel.hand == 2, other_side(p)), |x| {
            (x.left, x.side)
        });
        let foot = self.foot_of(s.steps, first.and_then(|x| x.from), left);
        let (run, _) = replay_footed(
            s.steps,
            s.updates + ahead,
            left,
            p.left_handed,
            side,
            p.flight.landing,
            s.hang,
            |_| self.toss_flight(i),
            (foot, first.is_some_and(|x| x.asked)),
        );
        Some(run.shown())
    }

    /// The catch row's clip root after the catch (`FUN_0019a658`): a
    /// standing row's script (one opening with `97`, [`crate::touch::
    /// Catching::holds`]) runs on past the catch, its flight wait and its
    /// play-out, and its root moves him as it did in the flight (the
    /// attract capture's `catch_stand_3r` receiver walks 0.6 on after his
    /// catch).
    pub(crate) fn caught_root(&mut self, i: usize) {
        let Some(c) = self.catch.filter(|c| c.player == i && self.tick < c.until) else {
            return;
        };
        if self.catching.is_some_and(|k| k.player == i) {
            return;
        }
        let Some(row) = timing::CATCH_ROWS.get(usize::from(c.row)) else {
            return;
        };
        let steps = crate::touch::CATCH_SCRIPTS[usize::from(c.row)];
        if steps.first() != Some(&Step::Stop) {
            return;
        }
        let Some(poses) = self.poses.arc() else {
            return;
        };
        let first = self.players[i]
            .channel_start
            .filter(|s| s.script == row.script);
        let (left, side) = first.map_or((false, false), |s| (s.left, s.side));
        let updates = (self.tick as i64 - c.since as i64 + 1).clamp(0, 600) as i32;
        let flight = i32::from(c.flight);
        let run = |n: i32| {
            replay(steps, n, left, false, side, -1, None, |k| {
                (flight - k).clamp(1, 255) as u8
            })
            .0
        };
        let (before, after) = (run(updates - 1), run(updates));
        if before.done {
            return;
        }
        let step = trick::root_step(&poses, before.shown(), after.shown());
        let p = &mut self.players[i];
        let m = trick::root_motion(step, p.body(), timing::facing_word(p.heading));
        p.position[0] = crate::math::ee_add(p.position[0], m[0]);
        p.position[1] = crate::math::ee_add(p.position[1], m[1]);
        p.clamp_to_court();
    }

    /// What `i`'s channel 0 shows: a trick's or a reaction's script, a
    /// catch row's (in the flight or after the catch), a shot's, a dunk's,
    /// a lay-up's or a pass's ([`SHOT_STEPS`]..), else his gait. None
    /// without the disc's animations.
    pub fn channel(&self, i: usize) -> Option<Channel> {
        self.channel_ahead(i, 0)
    }

    /// [`World::channel`] with the catch row's clock (which runs on the
    /// world's tick, counted at the step's end) `ahead` updates on: 1 once
    /// the actor's own update in this step has stepped it (the held ball,
    /// placed after every actor's update).
    pub(crate) fn channel_ahead(&self, i: usize, ahead: i64) -> Option<Channel> {
        let base = self.channel_base(i, ahead)?;
        Some(Channel {
            upper_from: self
                .catch_tail(i, ahead)
                .or_else(|| self.pass_tail(i, ahead)),
            ..base
        })
    }

    /// The running catch row's `92 00 05 00` (`FUN_00198540`, every
    /// `catch_run_*` row's tail at 0x4438a2): from the update its script
    /// ends, channel 2 blends from the row's last pose into channel 0's,
    /// the counter 1 on that update, over 5. Only while he stands or runs
    /// (no move of his own on channel 0).
    fn catch_tail(&self, i: usize, ahead: i64) -> Option<(u16, f32, f32)> {
        const LENGTH: i32 = 5;
        let c = self
            .catch
            .filter(|c| c.player == i && c.running && self.tick <= c.until + 16)?;
        if self.players[i].action != Action::None {
            return None;
        }
        let row = timing::CATCH_ROWS.get(usize::from(c.row))?;
        let steps = crate::touch::CATCH_SCRIPTS[usize::from(c.row)];
        let first = self.players[i]
            .channel_start
            .filter(|s| s.script == row.script);
        let (left, side) = first.map_or((false, false), |s| (s.left, s.side));
        let flight = i32::from(c.flight);
        let run_at = |updates: i32| {
            replay(steps, updates, left, false, side, -1, None, |k| {
                (flight - k + 1).clamp(1, 255) as u8
            })
            .0
        };
        let updates = (self.tick as i64 - c.since as i64 + 1 + ahead).clamp(0, 600) as i32;
        if !run_at(updates).done {
            return None;
        }
        for k in 0..LENGTH {
            if !run_at(updates - k - 1).done {
                let shown = run_at(updates - k).shown();
                return Some((shown.record?, shown.frame, (k + 1) as f32 / LENGTH as f32));
            }
        }
        None
    }

    /// A running pass row's `92` ([`crate::PassTail`]): the counter 1 on
    /// the update its script ended, while he stands or runs.
    fn pass_tail(&self, i: usize, ahead: i64) -> Option<(u16, f32, f32)> {
        let t = self.pass_tail.filter(|t| t.player == i)?;
        if self.players[i].action != Action::None {
            return None;
        }
        let k = self.tick as i64 + ahead - t.tick as i64;
        let n = i64::from(t.length);
        (1..=n)
            .contains(&k)
            .then(|| (t.record, t.frame, k as f32 / n as f32))
    }

    fn channel_base(&self, i: usize, ahead: i64) -> Option<Channel> {
        // `bbpass_1` on channel 2 over channel 0 ([`crate::advanced`]).
        if let Some(c) = self.advanced_channel(i, ahead) {
            return Some(c);
        }
        self.channel_zero(i, ahead)
    }

    /// What `i`'s channel showed as swipe `s` began, its blend's held pose.
    pub(crate) fn swipe_held(&self, i: usize, s: &crate::swipe::Swipe) -> Option<pose::Held> {
        let address = crate::swipe::SCRIPTS[usize::from(s.script)].address;
        self.players[i]
            .channel_start
            .filter(|c| c.script == address)
            .and_then(|c| c.held)
    }

    /// Channel 0's clip: his move's or reaction's script, a catch row, a
    /// stand's script or his gait.
    pub(crate) fn channel_zero(&self, i: usize, ahead: i64) -> Option<Channel> {
        self.poses.get()?;
        let p = &self.players[i];
        let of = |run: &Run, from: Option<(u16, f32)>| Channel {
            shown: run.shown(),
            from,
            counter: run.blend_counter(),
            gait: false,
            turn: 0,
            held: None,
            lower: None,
            upper_from: None,
        };
        match &p.action {
            Action::Trick { play, .. } => return Some(of(&play.run, play.from)),
            Action::Scoop { play } => return Some(of(&play.run, play.from)),
            Action::Stumbling {
                reaction: Some(r), ..
            } => return Some(of(&r.run, r.from)),
            // The rebound jump's and the block jump's scripts on their own
            // clocks ([`World::rebound_channel`], [`crate::block::Jump`]).
            Action::ReboundJump { .. } => return self.rebound_channel(i),
            // The swipe's script on its own clock ([`crate::swipe::Swipe`]),
            // its blend from what the channel showed at the press.
            Action::Stealing { swipe: Some(s), .. } => {
                let held = self.swipe_held(i, s);
                let s = s.shown_last();
                return Some(Channel {
                    shown: Shown {
                        record: Some(s.record),
                        frame: s.frame(),
                        blend: s.blend(),
                    },
                    from: s.from,
                    counter: s.blend().map(|_| (s.tick + 1, crate::swipe::BLEND)),
                    gait: false,
                    turn: 0,
                    held,
                    lower: None,
                    upper_from: None,
                });
            }
            Action::Jumping { block: Some(j), .. } => {
                return Some(Channel {
                    shown: Shown {
                        record: Some(j.record()),
                        frame: j.frame(),
                        blend: j.blend(),
                    },
                    from: j.from,
                    counter: j.blend().map(|_| (j.tick + 1, j.blend_len())),
                    gait: false,
                    turn: 0,
                    held: p
                        .channel_start
                        .filter(|s| {
                            s.script == crate::block::SCRIPTS[usize::from(j.script)].address
                        })
                        .and_then(|s| s.held),
                    lower: None,
                    upper_from: None,
                });
            }
            _ => {}
        }
        if let Some(c) = self.catch_row_playing(i) {
            return Some(Channel {
                lower: c.lower.map(|(record, time, _)| (record, time)),
                ..of(&c.run, c.from)
            });
        }
        let start = p.channel_start;
        let started = |address: u32| start.filter(|s| s.script == address);
        if let Some(s) = scripted(&p.action) {
            // A fadeaway's press was its shot's.
            let shot = s.check.and_then(|_| {
                let a = start?.script;
                timing::SHOT_SCRIPTS.iter().position(|x| x.script == a)
            });
            let first = match shot {
                Some(_) => start,
                None => started(s.address),
            };
            let (left, side) = first.map_or((p.gait_channel.hand == 2, other_side(p)), |s| {
                (s.left, s.side)
            });
            let gait = || {
                let f = self.gait_frame(i);
                Some((f.record, f.time))
            };
            let from = match (shot, s.check) {
                (Some(k), Some(check)) => {
                    let (run, _) = replay(
                        SHOT_STEPS[k],
                        check,
                        left,
                        p.left_handed,
                        side,
                        -1,
                        None,
                        |_| 0,
                    );
                    let shown = run.shown();
                    match shown.blend {
                        Some(_) => first.and_then(|s| s.from),
                        None => shown.record.map(|r| (r, shown.frame)),
                    }
                }
                _ => first.and_then(|s| s.from),
            }
            .or_else(gait);
            let landing = p.flight.landing;
            let foot = self.foot_of(s.steps, first.and_then(|x| x.from), left);
            let (run, _) = replay_footed(
                s.steps,
                s.updates,
                left,
                p.left_handed,
                side,
                landing,
                s.hang,
                |_| self.toss_flight(i),
                (foot, first.is_some_and(|x| x.asked)),
            );
            if run.done {
                return Some(self.gait_channel_shown(i));
            }
            // A running pass's row on channel 2 over the run's gait record
            // on channel 0 ([`timing::pass_over_run`]).
            let lower = match p.action {
                Action::Passing { row, .. } if timing::pass_over_run(usize::from(row)) => {
                    let f = self.gait_frame(i);
                    Some((f.record, f.time))
                }
                _ => None,
            };
            return Some(Channel {
                turn: first.map_or(0, |s| i32::from(s.turn)),
                held: first.and_then(|s| s.held),
                lower,
                ..of(&run, from)
            });
        }
        // A stand's script on channel 0 ([`crate::stand`]), its first blend
        // from the pose it held.
        if let Some(st) = p.stand.filter(|_| p.action == Action::None) {
            return Some(Channel {
                shown: st.run.shown(),
                from: st.from,
                counter: st.run.blend_counter(),
                gait: false,
                turn: 0,
                held: st.held,
                lower: None,
                upper_from: None,
            });
        }
        // The catch row holding him after the catch: its script from the
        // release (the display's clock, `street_game::channel`).
        if let Some(c) = self.catch.filter(|c| c.player == i && self.tick <= c.until)
            && let Some(row) = timing::CATCH_ROWS.get(usize::from(c.row))
        {
            let steps = crate::touch::CATCH_SCRIPTS[usize::from(c.row)];
            let first = started(row.script);
            let (left, side) = first.map_or((false, false), |s| (s.left, s.side));
            let updates = (self.tick as i64 - c.since as i64 + 1 + ahead).clamp(0, 600) as i32;
            let flight = i32::from(c.flight);
            let (run, _) = replay(steps, updates, left, false, side, -1, None, |k| {
                (flight - k + 1).clamp(1, 255) as u8
            });
            if !run.done {
                let from = first.and_then(|s| s.from).or_else(|| {
                    let f = self.gait_frame(i);
                    Some((f.record, f.time))
                });
                // Caught on the run: the row stays on channel 2 over the
                // run channel 0 keeps ([`Catch::running`]).
                let lower = c.running.then(|| {
                    let f = self.gait_frame(i);
                    (f.record, f.time)
                });
                return Some(Channel {
                    lower,
                    ..of(&run, from)
                });
            }
        }
        Some(self.gait_channel_shown(i))
    }

    /// `i`'s shot, dunk or lay-up script for his flight ([`crate::jump`]),
    /// with or without the disc's animations: run to this update and the
    /// one before, what this update ran, the landing wait to `landing` or,
    /// when it has not started, to the landing his rise and height now give
    /// (`FUN_0019bed8` at the wait's start).
    pub(crate) fn move_steps(&self, i: usize, landing: i16) -> Option<MoveSteps> {
        let p = &self.players[i];
        let s = scripted(&p.action)?;
        let start = p.channel_start;
        let first = match s.check {
            Some(_) => start,
            None => start.filter(|x| x.script == s.address),
        };
        let (left, side) = first.map_or((p.gait_channel.hand == 2, other_side(p)), |x| {
            (x.left, x.side)
        });
        let tick = (s.updates - 1).clamp(-1, i32::from(i16::MAX)) as i16;
        let land_at = if landing >= 0 {
            landing
        } else {
            tick.saturating_add(i16::from(timing::airtime(p.flight.velocity[1], p.height)))
        };
        let foot = self.foot_of(s.steps, first.and_then(|x| x.from), left);
        let flight = self.toss_flight(i);
        let (after, ran) = replay_footed(
            s.steps,
            s.updates,
            left,
            p.left_handed,
            side,
            land_at,
            s.hang,
            |_| flight,
            (foot, first.is_some_and(|x| x.asked)),
        );
        let before = (s.updates > 1).then(|| {
            replay_footed(
                s.steps,
                s.updates - 1,
                left,
                p.left_handed,
                side,
                land_at,
                s.hang,
                |_| flight,
                (foot, first.is_some_and(|x| x.asked)),
            )
            .0
            .shown()
        });
        // The clip held through the first blend (a fadeaway's: its shot's at
        // the check), as [`World::channel`] reads it.
        let shot = s.check.and_then(|_| {
            let a = start?.script;
            timing::SHOT_SCRIPTS.iter().position(|x| x.script == a)
        });
        let from = match (shot, s.check) {
            (Some(k), Some(check)) => {
                let (run, _) = replay(
                    SHOT_STEPS[k],
                    check,
                    left,
                    p.left_handed,
                    side,
                    -1,
                    None,
                    |_| 0,
                );
                let shown = run.shown();
                match shown.blend {
                    Some(_) => first.and_then(|x| x.from),
                    None => shown.record.map(|r| (r, shown.frame)),
                }
            }
            _ => first.and_then(|x| x.from),
        }
        .or_else(|| {
            self.poses.get()?;
            let f = self.gait_frame(i);
            Some((f.record, f.time))
        });
        Some(MoveSteps {
            script: s.address,
            updates: s.updates,
            before,
            after: after.shown(),
            ran,
            land_at,
            from,
            turn: first.map_or(0, |x| i32::from(x.turn)),
            held: first.and_then(|x| x.held),
            done: after.done,
        })
    }

    fn gait_channel_shown(&self, i: usize) -> Channel {
        let f = self.gait_frame(i);
        // A change of row blends from the old row's clip held at its frame
        // (flag 0x200000, the counter +0x70 over +0x6c, 1 on its first
        // update), as [`World::actor_pose`] poses it.
        let g = &self.players[i].gait_channel;
        let n = crate::pose::GAIT_BLEND;
        let blending = (1..=n).contains(&g.blend_counter) && g.blend_from.is_some();
        Channel {
            shown: Shown {
                record: Some(f.record),
                frame: f.time,
                blend: blending.then(|| (n + 1 - g.blend_counter) as f32 / n as f32),
            },
            from: if blending { g.blend_from } else { None },
            counter: blending.then_some(((n + 1 - g.blend_counter) as u16, n as u16)),
            gait: true,
            turn: 0,
            held: if blending { g.blend_held } else { None },
            lower: None,
            upper_from: None,
        }
    }

    /// `i` posed in a scripted move's clip (a shot, a dunk, a lay-up, a
    /// pass, a catch row after the catch), while one plays.
    pub(crate) fn move_pose(&self, i: usize) -> Option<pose::Pose> {
        let poses = self.poses.get()?;
        let c = self.channel(i)?;
        if c.gait && c.upper_from.is_none() {
            return None;
        }
        channel_pose(poses, &c, self.players[i].body(), self.place(i))
    }

    /// The ball's offset from `h` in his own frame, as the update begins
    /// (what a blend starting in his update stores, `FUN_00193300`).
    pub(crate) fn held_offset(&self) -> Option<(usize, [f32; 3])> {
        let BallState::Held(h) = self.ball.state else {
            return None;
        };
        let place = self.place(h);
        let b = self.ball.position;
        let d = std::array::from_fn(|k| b[k] - place.position[k]);
        let q = pose::actor_turn(place.word);
        Some((h, pose::rotate([-q[0], -q[1], -q[2], q[3]], d)))
    }

    /// `FUN_0014e060` for holder `h` with the disc's animations: the ball
    /// on the clip his channel shows (through a blend eased from the
    /// stored offset), his live hand after it, the ball's velocity his own.
    /// `before` the ball's offset as this update began
    /// ([`World::held_offset`]). False without the disc's animations.
    pub(crate) fn place_held(&mut self, h: usize, before: Option<(usize, [f32; 3])>) -> bool {
        self.place_held_turned(h, before, None)
    }

    pub(crate) fn place_held_turned(
        &mut self,
        h: usize,
        before: Option<(usize, [f32; 3])>,
        old_word: Option<i32>,
    ) -> bool {
        let Some(poses) = self.poses.arc() else {
            return false;
        };
        let Some(c) = self.channel_ahead(h, 1) else {
            return false;
        };
        let p = &self.players[h];
        let body = p.body();
        let place = self.place(h);
        let radius = self.ball.radius;
        let Some(record) = c.shown.record else {
            return false;
        };
        let mut dribbled = None;
        // A running catch: channel 2 (flag 4, +0x58 -1) names the clip,
        // and `FUN_0014da20` reads the hand off the model's bones, which
        // the pose step wrote from both channels: the run below the
        // spine, the row above it ([`Channel::lower`]).
        let overlay = (c.lower.is_some() || c.upper_from.is_some())
            .then(|| channel_pose(&poses, &c, body, place))
            .flatten();
        let (point, hand) = match (c.shown.blend, overlay) {
            (_, Some(pose)) => {
                let frame = c.shown.frame as i32;
                let state = poses.state(record, frame);
                let at = crate::dribble::in_hand(&pose, record, frame, state, body, radius);
                let hand =
                    crate::dribble::live_hand(&poses, record, c.shown.frame, p.gait_channel.hand);
                (Some(at), hand)
            }
            (None, None) => {
                let at = crate::dribble::ball_place_turned(
                    &poses,
                    record,
                    c.shown.frame,
                    body,
                    place,
                    old_word.unwrap_or(place.word),
                    radius,
                )
                .map(|(at, d)| {
                    dribbled = d;
                    at
                });
                let hand =
                    crate::dribble::live_hand(&poses, record, c.shown.frame, p.gait_channel.hand);
                (at, hand)
            }
            (Some(_), None) => {
                // The target at its start frame, on the model posed in the
                // blend (`0x14e23c..0x14e318`, `0x14f13c..0x14f17c`).
                let start = c.shown.frame;
                // `0x14cc90..0x14cd54`: through the locomotion's blend
                // (flag 0x200000) channel 0's `+0x50` is still the outgoing
                // clip, held (the third attract match's holder at update
                // 934, out of his stand into a walk, keeps his right hand);
                // a script's blend shows its new clip.
                let gait_blend = p.gait_channel.blend_counter > 0
                    && c.shown.record == Some(p.gait_channel.row)
                    && p.stand.is_none()
                    && p.action == crate::Action::None;
                let hand = match c.from {
                    Some((r, f)) if gait_blend => {
                        crate::dribble::live_hand(&poses, r, f, p.gait_channel.hand)
                    }
                    _ => crate::dribble::live_hand(&poses, record, start, p.gait_channel.hand),
                };
                let state = poses.state(record, start as i32);
                let at = if crate::dribble::dribbles(&poses, record) && state & 0xc == 0 {
                    let root = trick::pose_from(
                        &poses,
                        c.shown,
                        c.from,
                        c.held.as_ref(),
                        c.turn,
                        body,
                        place,
                    )
                    .map(|pose| pose.joints[0].position[1]);
                    crate::dribble::ball_point_on(&poses, record, start, body, place, radius, root)
                } else {
                    trick::pose_from(
                        &poses,
                        c.shown,
                        c.from,
                        c.held.as_ref(),
                        c.turn,
                        body,
                        place,
                    )
                    .map(|pose| {
                        crate::dribble::in_hand(&pose, record, start as i32, state, body, radius)
                    })
                };
                (at, hand)
            }
        };
        let Some(point) = point else {
            return false;
        };
        // The blend's stored offset (`FUN_00193300`) and the ease.
        let anchor = self.held_anchor.filter(|a| a.player == h);
        self.held_anchor = None;
        let mut at = point;
        if let (Some(_), Some((counter, length))) = (c.shown.blend, c.counter) {
            let anchor = if counter <= 1 {
                // The blend began this update: it stores the offset unless
                // the hands going out and coming in meet (a blend begun
                // while one is stored stores again).
                let out = c.from.map_or(0, |(r, f)| poses.state(r, f as i32) & 0xc);
                let target = poses.state(record, c.shown.frame as i32) & 0xc;
                let meet = out & target != 0 && (out == target || target == 4 || target == 8);
                // `FUN_00193300` stores it in the frame he faces as the
                // blend starts (actor+0x50, [`pose::actor_turn`]): past a
                // heading match earlier in the update, that frame has turned
                // (the third attract match's passer at update 949, 249 ->
                // 275; its catcher into his dribble at 1012).
                match before {
                    Some((b, local)) if b == h && (anchor.is_some() || !meet) => {
                        let local = match self.matched_before_store(h) {
                            Some((from, to)) => {
                                let d = pose::rotate(pose::actor_turn(from), local);
                                let q = pose::actor_turn(to);
                                pose::rotate([-q[0], -q[1], -q[2], q[3]], d)
                            }
                            None => local,
                        };
                        Some(Anchor { player: h, local })
                    }
                    _ => None,
                }
            } else {
                anchor
            };
            if let Some(a) = anchor {
                let q = pose::actor_turn(place.word);
                let o = pose::rotate(q, a.local);
                let f = f32::from(counter) / f32::from(length);
                at = std::array::from_fn(|k| (place.position[k] + o[k]) * (1.0 - f) + point[k] * f);
                self.held_anchor = Some(a);
            }
        }
        if dribbled == Some(crate::dribble::Dribbled::Floor) {
            (self.ball.spin_axis, self.ball.spin) =
                crate::dribble::roll(self.ball.position, point, radius);
        } else if let Some(d) = dribbled {
            self.dribble_bounce(h, d, at[1]);
        }
        let p = &mut self.players[h];
        p.gait_channel.hand = hand;
        let [vx, vz] = p.velocity();
        self.ball.position = at;
        self.ball.velocity = [vx, p.rise / crate::TICK_SECONDS, vz];
        true
    }

    /// The dribble's bounce (`FUN_0014e060`, raw `0x14f410..0x14f5b8`):
    /// one flag for every holder (`DAT_003d5600`, [`World::dribble_armed`])
    /// is armed while the ball falls (in flight before the floor's share
    /// of its way, or lower than the update before, ball+0x84), and once
    /// armed the first other update on a dribbling clip with the ball
    /// under 2 (now or the update before) posts the floor event
    /// (`0x3c6670`, [`Event::Dribble`], with twice the height the ball fell
    /// this update) and disarms it. A clip that carries
    /// the ball on the floor or hand to hand leaves the flag be.
    pub(crate) fn dribble_bounce(&mut self, h: usize, d: crate::dribble::Dribbled, y: f32) {
        let before = self.ball.position[1];
        let falling = match d {
            crate::dribble::Dribbled::Flight { t, fall } => t <= fall || y < before,
            crate::dribble::Dribbled::Hand => false,
            crate::dribble::Dribbled::Floor => return,
        };
        if falling {
            self.dribble_armed = true;
        } else if self.dribble_armed && (y < 2.0 || before < 2.0) {
            self.dribble_armed = false;
            self.events.push(crate::Event::Dribble {
                holder: h,
                speed: (y - before).abs() * 2.0,
            });
        }
    }
}

/// The model as channel `c` leaves it ([`channel_local`]), posed.
pub(crate) fn channel_pose(
    poses: &pose::Poses,
    c: &Channel,
    body: pose::Body,
    place: pose::Place,
) -> Option<pose::Pose> {
    Some(poses.place_held(&channel_local(poses, c)?, body, place))
}

/// The model's local pose as channel `c` leaves it: its clip (blends and
/// the held pose included), or under a running catch the pose step's two
/// channels (`0x157618..0x157714`): [`Channel::lower`]'s clip for the root
/// and bones 0..8, the row from the spine up, blended from the clip
/// channel 0 showed as the row went in; then opcode `92`'s blend of bones
/// 9..21 from the row's last pose ([`Channel::upper_from`]).
pub(crate) fn channel_local(poses: &pose::Poses, c: &Channel) -> Option<pose::Held> {
    let to = pose::Frame {
        record: c.shown.record?,
        time: c.shown.frame,
        looping: c.gait,
    };
    let base = match (c.lower, c.shown.blend, c.held.as_ref(), c.from) {
        (Some((record, time)), ..) => {
            let from = match (c.shown.blend, c.from) {
                (Some(w), Some((record, time))) => Some((
                    pose::Frame {
                        record,
                        time,
                        looping: true,
                    },
                    w,
                )),
                _ => None,
            };
            let lower = pose::Frame {
                record,
                time,
                looping: true,
            };
            let upper = pose::Frame {
                looping: false,
                ..to
            };
            poses.overlay_local(lower, upper, from, crate::touch::UPPER_BODY)?
        }
        (None, Some(w), Some(h), _) => poses.mixed(&h.turned(c.turn), to, w)?,
        (None, Some(w), None, Some((record, time))) => poses.blend_turned_local(
            pose::Frame {
                record,
                time,
                looping: true,
            },
            c.turn,
            to,
            w,
        )?,
        _ => poses.held(to, 0)?,
    };
    let Some((record, time, w)) = c.upper_from else {
        return Some(base);
    };
    let row = poses.held(
        pose::Frame {
            record,
            time,
            looping: false,
        },
        0,
    )?;
    Some(pose::mix_from(&base, &row, w, crate::touch::UPPER_BODY))
}

/// The blend's step-matched start (`8e` with start `-9`,
/// `0x198098..0x1983dc`): the outgoing clip `from` (record and frame, the
/// script's +0x50 and +0x5c) and the incoming record `to`. On a frame
/// with a foot's flags (state 0xfc0) the first frame of `to` from 0 with
/// the same flags; else the last foot frame back from `from`, how far
/// past it he is over that step's length (to the frame with the next
/// flags of its group, none when it is a plant, 0x900), and the same
/// share of `to`'s step from its frame with those flags. 0 when no frame
/// matches.
pub fn foot_sync(poses: &pose::Poses, from: (u16, i32), to: u16) -> u8 {
    let (r0, f0) = from;
    let state0 = |f: i32| poses.state(r0, f);
    let state1 = |f: i32| poses.state(to, f);
    let n0 = poses.frames(r0).unwrap_or(1).max(1) as i32;
    let n1 = poses.frames(to).unwrap_or(1).max(1) as i32;
    let next = |f: i32, last: i32| if f != last { f + 1 } else { 0 };
    let start = f0;
    let st = state0(f0);
    let on = st & 0xfc0;
    if on != 0 {
        // `0x19835c`: the first frame of `to` with his foot's flags.
        let mut s1 = 0;
        if state1(0) & on == 0 {
            loop {
                s1 = next(s1, n1 - 1);
                if state1(s1) & on != 0 || s1 == 0 {
                    break;
                }
            }
        }
        return s1.clamp(0, 255) as u8;
    }
    // Back to the last foot frame (`0x1980f0`), counting the frames.
    let mut s1 = f0;
    let mut back = 0;
    let mut a0;
    loop {
        s1 = if s1 == 0 { n0 - 1 } else { s1 - 1 };
        a0 = state0(s1);
        back += 1;
        if a0 & 0xfc0 != 0 {
            break;
        }
        if s1 == start {
            return 0;
        }
    }
    let s7 = a0 & 0xfc0;
    let s3 = if s7 & 0xe00 != 0 {
        !s7 & 0xe00
    } else {
        !s7 & 0x1c0
    };
    // The share of the step (`0x19817c`): none on a plant (0x900).
    let mut share = 0.0f32;
    if a0 & 0x900 == 0 {
        let mut s5 = 0;
        let mut s0 = s1;
        if state0(s1) & s3 == 0 {
            loop {
                s0 = next(s0, n0 - 1);
                s5 += 1;
                if state0(s0) & s3 != 0 || s0 == s1 {
                    break;
                }
            }
        }
        share = back as f32 / s5 as f32;
    }
    // `to`'s frame with the same flags (`0x1981fc`).
    let mut t1 = 0;
    let mut a = state1(0);
    if a & s7 == 0 {
        loop {
            t1 = next(t1, n1 - 1);
            a = state1(t1);
            if a & s7 != 0 || t1 == 0 {
                break;
            }
        }
    }
    if a & 0xfc0 == 0 {
        return 0;
    }
    if share == 0.0 {
        return t1.clamp(0, 255) as u8;
    }
    // Its step's length to the next flags (`0x198294`), and the share of
    // it on from there (`0x198314`).
    let mut s5 = 0;
    let mut s0 = t1;
    if state1(t1) & s3 == 0 {
        loop {
            s0 = next(s0, n1 - 1);
            s5 += 1;
            if state1(s0) & s3 != 0 || s0 == t1 {
                break;
            }
        }
    }
    // (A whole number of laps changes nothing: the EE's saturated
    // conversion comes round to the same frame.)
    let ahead = ((s5 as f32 * share) as i32).rem_euclid(n1);
    let mut f = t1;
    for _ in 0..ahead {
        f = next(f, n1 - 1);
    }
    f.clamp(0, 255) as u8
}
