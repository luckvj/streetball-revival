//! Sneaker squeaks: the original squeaks when a player plants or cuts
//! (its listener code at `0x1a5120`). It counts those moments and fires
//! event `0x3c` on every fifth one, or whenever the player is doing
//! something other than running; on every second squeak it increments a
//! second counter and fires the court's own step (`0x46`) when that
//! counter is odd (squeaks 2, 6, 10, ...; `0x1a51e0..0x1a5214`). The
//! simulation has no plant event, so a cut is detected from the heading
//! and speed instead.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

use crate::{
    Screen,
    game::{Sim, TickEvents},
    sfx,
    view::SidelineCamera,
};

/// Samples kept: 0.15 s of ticks, plus the current one.
const WINDOW: usize = (street_sim::TICK_HZ as f32 * 0.15) as usize + 1;
/// Ticks a cut hides later ones for: 0.25 s.
const COOLDOWN: u32 = (street_sim::TICK_HZ as f32 * 0.25) as u32;
/// A turn wider than this is a cut: 50 degrees.
const TURN: f32 = 50.0 * PI / 180.0;

pub struct SqueakPlugin;

impl Plugin for SqueakPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SqueakState>()
            .add_systems(OnEnter(Screen::Playing), |mut s: ResMut<SqueakState>| {
                *s = SqueakState::default()
            })
            .add_systems(
                FixedUpdate,
                squeak_system
                    .after(crate::game::SimStep)
                    .after(crate::tape::step)
                    .run_if(in_state(Screen::Playing))
                    .run_if(|p: Res<crate::game::Paused>| !p.on),
            );
    }
}

#[derive(Resource, Default)]
struct SqueakState {
    states: Vec<CutState>,
    cuts: u32,
    squeaks: u32,
    last_tick: u64,
}

fn advance_squeak_tick(state: &mut SqueakState, world_tick: u64, skip: bool) -> bool {
    if skip {
        return false;
    }
    if world_tick < state.last_tick {
        state.states.clear();
        state.cuts = 0;
        state.squeaks = 0;
    } else if world_tick == state.last_tick {
        return false;
    }
    state.last_tick = world_tick;
    true
}

/// A player's recent headings and speeds, and ticks until it may cut again.
#[derive(Default)]
struct CutState {
    past: Vec<(f32, f32)>,
    cooldown: u32,
}

/// True when the player just cut: it was moving faster than 6 units/s and
/// turned more than 50 degrees within 0.15 s, or its speed fell from above
/// 8 to below 2 that fast. At most one cut per 0.25 s.
fn detect_cut(state: &mut CutState, heading: f32, speed: f32) -> bool {
    state.past.push((heading, speed));
    if state.past.len() > WINDOW {
        state.past.remove(0);
    }
    if state.cooldown > 0 {
        state.cooldown -= 1;
        return false;
    }
    if state.past.len() < WINDOW {
        return false;
    }
    let (old_heading, old_speed) = state.past[0];
    if !state.past.iter().any(|&(_, s)| s > 6.0) {
        return false;
    }
    let mut turn = (heading - old_heading).abs() % TAU;
    if turn > PI {
        turn = TAU - turn;
    }
    let cut = turn > TURN || (old_speed > 8.0 && speed < 2.0);
    if cut {
        state.cooldown = COOLDOWN;
    }
    cut
}

/// Grounded wrapper around [`detect_cut`]: an airborne player cannot plant
/// or cut on the court, and clearing the sample window in mid-air prevents a
/// landing from triggering a spurious squeak against pre-takeoff velocity.
fn detect_grounded_cut(state: &mut CutState, heading: f32, speed: f32, height: f32) -> bool {
    if height > 0.0 {
        state.past.clear();
        state.cooldown = state.cooldown.saturating_sub(1);
        return false;
    }
    detect_cut(state, heading, speed)
}

/// `0x1a51e0..0x1a5214`: every second fired squeak (`DAT_004bb2c8 & 1 == 0`)
/// increments `DAT_004bb2cc` and fires `COURT_STEP` (`0x46`) when that
/// second counter is odd — i.e., on squeaks 2, 6, 10, 14, ...
fn court_step_due(squeaks: &mut u32) -> bool {
    *squeaks = squeaks.wrapping_add(1);
    (*squeaks).is_multiple_of(2) && ((*squeaks / 2) % 2 == 1)
}

#[allow(clippy::too_many_arguments)]
fn squeak_system(
    fx: Option<ResMut<sfx::Effects>>,
    sim: Res<Sim>,
    tick: Res<TickEvents>,
    intro: Option<Res<crate::intro::MatchIntro>>,
    camera: Query<&GlobalTransform, With<SidelineCamera>>,
    mut state: ResMut<SqueakState>,
) {
    let Some(mut fx) = fx else { return };
    if sim.world.sequence.is_some() {
        state.states.clear();
    }
    let skip = tick.replay
        || sim.world.sequence.is_some()
        || !crate::intro::finished(intro)
        || matches!(sim.world.phase, street_sim::Phase::Over { .. });
    if !advance_squeak_tick(&mut state, sim.world.tick, skip) {
        return;
    }
    let Ok(cam) = camera.single() else { return };
    if state.states.len() != sim.world.players.len() {
        state
            .states
            .resize_with(sim.world.players.len(), CutState::default);
    }
    for (i, player) in sim.world.players.iter().enumerate() {
        if !detect_grounded_cut(
            &mut state.states[i],
            player.heading,
            player.speed,
            player.height,
        ) {
            continue;
        }
        state.cuts += 1;
        if !state.cuts.is_multiple_of(5) && player.action == street_sim::Action::None {
            continue;
        }
        let at = Vec3::new(player.position[0], player.height + 0.2, player.position[1]);
        let (angle, distance) = sfx::place(cam, at);
        let loud = sfx::intensity(player.speed);
        let shoe = i32::from(fx.heavy_shoes.get(i).copied().unwrap_or(false));
        fx.fire(&[sfx::ev::SQUEAK, angle, distance, loud, shoe]);
        if court_step_due(&mut state.squeaks) {
            fx.fire(&[sfx::ev::COURT_STEP, angle, distance, loud, shoe]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(samples: &[(f32, f32)]) -> Vec<bool> {
        let mut state = CutState::default();
        samples
            .iter()
            .map(|&(h, s)| detect_cut(&mut state, h, s))
            .collect()
    }

    #[test]
    fn a_straight_run_does_not_squeak() {
        let out = run(&[(0.3, 7.0); 30]);
        assert!(out.iter().all(|&c| !c));
    }

    #[test]
    fn a_sharp_cut_squeaks() {
        let mut samples = vec![(0.0, 8.0); 10];
        samples.push((1.2, 8.0));
        let out = run(&samples);
        assert_eq!(out.iter().filter(|&&c| c).count(), 1);
        assert!(out[10]);
    }

    #[test]
    fn a_hard_stop_squeaks() {
        let mut samples = vec![(0.0, 9.0); 10];
        samples.push((0.0, 1.0));
        let out = run(&samples);
        assert!(out[10]);
    }

    #[test]
    fn two_cuts_close_together_squeak_once() {
        let mut samples = vec![(0.0, 8.0); 10];
        samples.push((1.2, 8.0));
        samples.extend([(2.4, 8.0); 5]);
        let out = run(&samples);
        assert_eq!(out.iter().filter(|&&c| c).count(), 1);
    }

    #[test]
    fn court_step_fires_on_squeaks_2_6_10_matching_ps2_0x1a51e0() {
        let mut squeaks = 0;
        let fired: Vec<usize> = (1..=12).filter(|_| court_step_due(&mut squeaks)).collect();
        assert_eq!(fired, vec![2, 6, 10]);
    }

    #[test]
    fn airborne_players_do_not_squeak_or_leak_pre_jump_velocity() {
        let mut state = CutState::default();
        for _ in 0..10 {
            assert!(!detect_grounded_cut(&mut state, 0.0, 9.0, 0.0));
        }
        // Jumping and slowing down or turning in mid-air must not squeak.
        assert!(!detect_grounded_cut(&mut state, 1.5, 1.0, 2.0));
        // Landing immediately after does not compare against pre-jump samples.
        assert!(!detect_grounded_cut(&mut state, 1.5, 1.0, 0.0));
    }

    #[test]
    fn replay_rewind_preserves_cut_history_and_counters() {
        let mut state = SqueakState::default();
        for t in 1..=20 {
            assert!(advance_squeak_tick(&mut state, t, false));
        }
        state.states.push(CutState {
            past: vec![(0.0, 8.0)],
            cooldown: 3,
        });
        state.cuts = 4;
        state.squeaks = 2;

        // Replay shows an earlier tick: must not clear state or rewind last_tick.
        assert!(!advance_squeak_tick(&mut state, 5, true));
        assert_eq!(state.last_tick, 20);
        assert_eq!(state.cuts, 4);
        assert_eq!(state.squeaks, 2);
        assert_eq!(state.states.len(), 1);
        assert_eq!(state.states[0].cooldown, 3);

        // Resuming live play continues cleanly.
        assert!(advance_squeak_tick(&mut state, 21, false));
        assert_eq!(state.cuts, 4);
        assert_eq!(state.squeaks, 2);
    }
}
