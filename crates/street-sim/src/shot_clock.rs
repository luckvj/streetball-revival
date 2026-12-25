//! The shot clock as the game runs it: `FUN_0013f1f0` (the game's
//! vt+0x104, each update after the phase's own update) and its refill
//! `FUN_0013f188` (vt+0xfc). See `docs/TRACE.md` "The shot clock".
//!
//! - The clock refills (`FUN_0013f188`: the current time to the full one,
//!   slot 50, the three waits cleared) when the side with the ball
//!   (game+0x110) is not the one it last saw (`DAT_003d30c4`) — a take, a
//!   restart for the other side — when a shot in the air (ball state 5)
//!   starts down, unless a pass's wait runs, and when the ball meets the
//!   rim or the collar at the end the side with the ball attacks (slot 30,
//!   the game's `FUN_00141d48`), which also stops the clock (game+0x18c)
//!   until someone holds the ball.
//! - It runs one update's time in live play (`FUN_00140558`) unless
//!   stopped, run out, or a gamebreaker is in play (`FUN_00140ff8`).
//! - Run out (slot 49): with nobody holding the ball it waits (+0x198)
//!   for a holder or a loose ball or rebound below 12; with the holder in
//!   a shot, a dunk, a lay-up or a leap (bits 3, 7, 13, 15) it waits
//!   (+0x1a4) for the shot (a refill — the rim, the shot falling — ends the
//!   wait without a violation); otherwise the violation (slot 52), and the
//!   restart for the other side (vt+0x14c, `FUN_001406b8`), or, with the
//!   holder in a pass (bit 4), a wait (+0x19c) for his pass to end.
//!
//! - It runs `n × 1.5 / fps` an update (`FUN_00131308(timer, 1)`,
//!   [`CLOCK_STEP`]): its 24 shown seconds last 16; save state 12's clock
//!   reads 24 less 191 steps, bit for bit.
//! - Each update it runs, its whole seconds (`FUN_00131378`: `trunc(t) %
//!   60`), when they change from the last posted (`DAT_003d30c8`), go out
//!   as slot 48 with one more (`0x13f598..0x13f5e0`). The sound listener's
//!   handler draws `rand()` when that is 21 (`0x1a5cac`, the C library's
//!   generator, [`World::libc_rand`]): its
//!   coin calls the defence ([`Event::ShotClockCall`]).
//!
//! Not modelled: the singleton's +0x74 (never set in play).

use crate::{Action, Event, World, game_phase::ball};

/// The words the clock keeps beside its time ([`World::shot_clock`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotClock {
    /// `DAT_003d30c4`: the side with the ball the clock last saw, −1 for
    /// none yet.
    pub side: i32,
    /// Game+0x18c: stopped by the rim until someone holds the ball.
    pub stopped: bool,
    /// Game+0x198: run out with nobody holding the ball.
    pub loose: bool,
    /// Game+0x19c: run out while the holder passes.
    pub pass: bool,
    /// Game+0x1a4: run out while the holder shoots.
    pub shot: bool,
    /// `DAT_003d30c8`: the whole seconds slot 48 last posted.
    pub shown: i32,
}

/// `FUN_00131308(timer, 1)`: the clock's step an update, `1 × 1.5 / fps`.
pub const CLOCK_STEP: f32 = 1.5 / crate::TICK_HZ as f32;

impl Default for ShotClock {
    fn default() -> Self {
        Self {
            side: -1,
            stopped: false,
            loose: false,
            pass: false,
            shot: false,
            shown: 0,
        }
    }
}

impl World {
    /// `FUN_0013f188`: the clock full again, its waits cleared.
    pub fn refill_shot_clock(&mut self) {
        self.shot_clock = self.rules.shot_clock.unwrap_or(0.0);
        self.clock.loose = false;
        self.clock.pass = false;
        self.clock.shot = false;
    }

    /// Slot 30 (`FUN_00141d48`): the ball met the rim or the collar. At
    /// the end the side with the ball attacks, the clock stops until the
    /// next hold and, unless a pass's wait runs, is full again.
    pub(crate) fn rim_touched(&mut self) {
        let side = crate::restart::side(self.possession.min(1));
        let x = self.ball.position[0];
        if (side > 0.0 && x > 0.0) || (side < 0.0 && x < 0.0) {
            self.clock.stopped = true;
            if !self.clock.pass {
                self.refill_shot_clock();
            }
        }
    }

    /// The holder's state bits the clock tests: a shot, a dunk, a lay-up or
    /// a leap (3, 7, 13, 15).
    fn clock_shooting(&self, h: usize) -> bool {
        crate::block::holder_bits(&self.players[h].action) & 0xa088 != 0
    }

    /// Bit 4 (`FUN_00154680`): the holder throws a pass.
    fn clock_passing(&self, h: usize) -> bool {
        matches!(self.players[h].action, Action::Passing { .. })
    }

    /// The violation (slot 52): the side that ran it out loses 12,500 from
    /// a meter without a hold (`FUN_00144260`).
    fn shot_clock_violation(&mut self) {
        let team = self.possession.min(1);
        self.events.push(Event::ShotClockViolation { team });
        // The camera's handler (slot 0x1a4, `FUN_00302488`): a courtside
        // eye unless a gamebreaker is on ([`crate::camera`]).
        if self.gamebreaker_task.is_none() {
            self.camera_courtside();
        }
        if self.teams[team].meter_hold == 0 {
            self.fill_meter(team, -12_500.0);
        }
    }

    /// `FUN_0013f1f0`, once an update.
    pub(crate) fn step_shot_clock(&mut self) {
        if self.rules.shot_clock.is_none() || self.sequence.is_some() {
            return;
        }
        let holder = self.handler();
        let state = self.native_ball_state();
        if self.clock.stopped && holder.is_some() {
            self.clock.stopped = false;
        }
        if !self.clock.pass && state == ball::SHOT && self.ball.velocity[1] <= 0.0 {
            self.refill_shot_clock();
        }
        let other = 1 - self.possession.min(1);
        if self.phase == crate::Phase::Live && self.game_phase.live() {
            if self.clock.loose {
                if holder.is_none()
                    && (12.0 <= self.ball.position[1]
                        || !matches!(state, ball::REBOUND | ball::LOOSE))
                {
                    return;
                }
                self.shot_clock_violation();
                self.clock.loose = false;
                self.start_restart(other);
                return;
            }
            if self.clock.pass {
                match holder {
                    None if !matches!(state, ball::LOOSE | ball::REBOUND) => return,
                    Some(h) if self.clock_shooting(h) || self.clock_passing(h) => return,
                    _ => {}
                }
                self.clock.pass = false;
                self.start_restart(other);
                return;
            }
            if self.clock.shot {
                let over = match holder {
                    None => state != ball::SHOT,
                    Some(h) => !self.clock_shooting(h),
                };
                if !over {
                    return;
                }
                self.shot_clock_violation();
                self.clock.shot = false;
                if holder.is_some_and(|h| self.clock_passing(h)) {
                    self.clock.pass = true;
                } else {
                    self.start_restart(other);
                }
                return;
            }
        }
        let side = self.possession as i32;
        if side != self.clock.side {
            self.refill_shot_clock();
            self.clock.side = side;
        }
        let gamebreaker = self.teams.iter().any(|t| t.meter_gamebreaker);
        if !self.game_phase.live()
            || self.phase != crate::Phase::Live
            || self.clock.stopped
            || self.shot_clock == 0.0
            || gamebreaker
        {
            return;
        }
        self.shot_clock = (self.shot_clock - CLOCK_STEP).max(0.0);
        // Slot 48: its whole seconds, when they change; the sound
        // listener's coin at 21.
        let seconds = (self.shot_clock as i32) % 60;
        if seconds != self.clock.shown {
            if seconds + 1 == 21 {
                // The C library's `rand()` ([`World::libc_rand`]), not
                // the shared generator.
                let coin = self.libc_rand() & 1 != 0;
                self.events.push(Event::ShotClockCall { coin });
            }
            self.clock.shown = seconds;
        }
        if self.shot_clock > 0.0 {
            return;
        }
        // Slot 49: run out.
        match holder {
            None => self.clock.loose = true,
            Some(h) if self.clock_shooting(h) => self.clock.shot = true,
            Some(h) => {
                self.shot_clock_violation();
                if self.clock_passing(h) {
                    self.clock.pass = true;
                } else {
                    self.start_restart(other);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CLOCK_STEP;

    #[test]
    fn the_clock_runs_at_the_originals_step() {
        // Save state 12's clock (its timer +4, from a full 24): 0x4199ccf3,
        // 19.225, 191 steps of 1.5 / 60 on.
        let mut t = 24.0f32;
        for _ in 0..191 {
            t = (t - CLOCK_STEP).max(0.0);
        }
        assert_eq!(t.to_bits(), 0x4199_ccf3);
    }

    /// The violation's camera handler (slot 0x1a4) places a courtside eye:
    /// four values drawn at the post, none while a gamebreaker is on.
    #[test]
    fn a_violation_draws_the_cameras_courtside_eye() {
        let mut w = crate::World::new(
            crate::tests::hoops(),
            vec![crate::Player::new(0, [0.0, 0.0], 0.0)],
            crate::Rules::default(),
            7,
        );
        let mut expected = w.generator().clone();
        w.shot_clock_violation();
        let want: Vec<u32> = (0..crate::camera::COURTSIDE_DRAWS)
            .map(|_| expected.next_u32())
            .collect();
        assert_eq!(w.camera_draws, want);
        assert_eq!(w.generator(), &expected);
        w.camera_draws.clear();
        w.gamebreaker_task = Some(crate::street::GamebreakerTask {
            kind: 1,
            state: 0,
            count: 0,
        });
        w.shot_clock_violation();
        assert!(w.camera_draws.is_empty());
        assert_eq!(w.generator(), &expected);
    }

    #[test]
    fn buzzer_beater_basket_does_not_trigger_violation_or_clobber_game_over() {
        let mut w = crate::World::new(
            crate::tests::hoops(),
            vec![
                crate::Player::new(0, [20.0, 0.0], 0.0),
                crate::Player::new(1, [-20.0, 0.0], 0.0),
            ],
            crate::Rules {
                shot_clock: Some(24.0),
                ..crate::Rules::default()
            },
            7,
        );
        w.phase = crate::Phase::Live;
        w.game_phase.phase = crate::game_phase::phase::FRONT_COURT;
        w.possession = 0;
        w.score = [20, 0];
        w.teams[0].meter = 20_000;
        w.clock.shot = true;
        w.ball.state = crate::BallState::Loose;
        w.score_basket(0, crate::Basket::Jumper { long: false });
        w.step_shot_clock();
        assert_eq!(w.phase, crate::Phase::Over { winner: 0 });
        assert!(
            !w.events
                .iter()
                .any(|e| matches!(e, crate::Event::ShotClockViolation { .. }))
        );
        assert!(!w.clock.shot && !w.clock.loose && !w.clock.pass);
        assert!(w.teams[0].meter >= 20_000);
    }

    #[test]
    fn shot_clock_waits_suppress_possession_flip_in_take_ball() {
        for wait in [0, 1, 2] {
            let mut w = crate::World::new(
                crate::tests::hoops(),
                vec![
                    crate::Player::new(0, [20.0, 0.0], 0.0),
                    crate::Player::new(1, [-20.0, 0.0], 0.0),
                ],
                crate::Rules {
                    shot_clock: Some(24.0),
                    ..crate::Rules::default()
                },
                7,
            );
            w.phase = crate::Phase::Live;
            w.game_phase.phase = crate::game_phase::phase::FRONT_COURT;
            w.game_phase.possession = 0;
            w.possession = 0;
            w.clock.side = 0;
            w.teams[0].meter = 20_000;
            w.teams[1].meter = 20_000;
            w.ball.shooter = Some(0);
            w.ball.touch[0] = Some(0);
            match wait {
                0 => w.clock.loose = true,
                1 => w.clock.shot = true,
                _ => w.clock.pass = true,
            }
            w.take_ball(1);
            w.step_shot_clock();
            assert_eq!(
                w.phase,
                crate::Phase::DeadBall {
                    left: crate::tuning::DEAD_BALL_TIME,
                    team: 1
                }
            );
            assert_eq!(w.teams[1].meter, 20_000);
            if wait != 2 {
                assert_eq!(w.teams[0].meter, 7_500);
                assert!(
                    w.events
                        .iter()
                        .any(|e| matches!(e, crate::Event::ShotClockViolation { team: 0 }))
                );
            } else {
                assert_eq!(w.teams[0].meter, 20_000);
            }
        }
    }

    #[test]
    fn inbound_restart_formation_and_opening_toss_clear_transient_state() {
        let mut w = crate::World::new(
            crate::tests::hoops(),
            (0..6)
                .map(|k| crate::Player::new(k / 3, [k as f32, 0.0], 0.0))
                .collect(),
            crate::Rules::default(),
            7,
        );
        w.stage_dead_ball(0);
        w.ball.state = crate::BallState::Loose;
        w.ball.rebound = true;
        w.teams[0].meter = 0;
        w.inbound(0);
        assert!(
            !w.events
                .iter()
                .any(|e| matches!(e, crate::Event::Rebound { .. }))
        );
        assert_eq!(w.teams[0].meter, 0);

        w.events.clear();
        w.ball.state = crate::BallState::Loose;
        w.ball.rebound = true;
        w.players[0].height = 4.0;
        w.players[0].barred = 5;
        w.restart_formation(0);
        assert_eq!(w.players[0].height, 0.0);
        assert_eq!(w.players[0].barred, 0);
        assert!(
            !w.events
                .iter()
                .any(|e| matches!(e, crate::Event::Rebound { .. }))
        );

        w.snap_formation(0);
        w.clock.shot = true;
        w.clock.stopped = true;
        w.assist = Some((0, 60));
        w.pump_fake_watch[0] = true;
        w.start_opening_toss();
        assert!(w.snap_hold.iter().all(|s| s.is_none()));
        assert!(!w.clock.shot && !w.clock.stopped);
        assert!(w.assist.is_none());
        assert!(!w.pump_fake_watch[0]);
    }
}
