//! Smooth motion on screens faster than the game's 60 updates a second (the
//! rewrite's own, PC Settings' "Smooth Motion"): the court's moving things
//! are drawn between the last two updates instead of holding each update
//! for several frames. The players (their places and every joint), the
//! ball, the referee and the camera each keep the transform the last two
//! updates gave them; a frame shows the earlier one blended toward the later
//! by the time since the later update came, over an update's length. So the
//! picture runs one update (1/60 s) behind the simulation, which itself is
//! untouched: what is played, sent online and recorded is the same.
//!
//! A jump too big to be motion (a restart's places, a camera cut) is shown
//! at once, and nothing blends while the game holds still (the pause, a
//! replay, which blends its own recorded poses). The blend is only drawn:
//! each frame starts by putting back the transforms the game set
//! ([`restore`]), so what reads them (the replays' recorder, the controls'
//! camera) sees the game's own.

use bevy::prelude::*;
use street_render::animation::Rig;

use crate::{
    game::Sim,
    view::{BallView, Indicator, ShotDot, SidelineCamera, SimPlayer, TeamIndicator},
};

/// A moving thing's last two updates' transforms.
#[derive(Component, Default)]
pub struct Smooth {
    from: Transform,
    to: Transform,
    /// The update `to` came from; `None` until the first.
    tick: Option<u64>,
    /// What the game set before this frame's blend, put back next frame.
    raw: Option<Transform>,
}

/// When the simulation's latest update came, in real seconds.
#[derive(Resource, Default)]
pub struct SmoothClock {
    tick: u64,
    at: f64,
}

/// A jump in place this far (court units) between two updates is a cut,
/// not motion: shown at once. A sprinting player covers about 0.35 an
/// update, a passed ball under 1.5.
const CUT: f32 = 4.0;
/// A turn this large between two updates (radians) is a cut too.
const CUT_TURN: f32 = 1.2;

/// Notes when the simulation's update count moves (after the fixed steps).
pub fn clock(sim: Res<Sim>, time: Res<Time<Real>>, mut clock: ResMut<SmoothClock>) {
    if sim.world.tick != clock.tick {
        clock.tick = sim.world.tick;
        clock.at = time.elapsed_secs_f64();
    }
}

/// A new update's transform `now`: the old end is where the blend starts,
/// unless the jump is a cut.
fn advance(smooth: &mut Smooth, now: Transform, tick: u64) {
    smooth.from = smooth.to;
    smooth.to = now;
    smooth.tick = Some(tick);
    let jump = smooth.from.translation.distance(smooth.to.translation);
    let turn = smooth.from.rotation.angle_between(smooth.to.rotation);
    if jump > CUT || turn > CUT_TURN {
        smooth.from = smooth.to;
    }
}

/// Tracks the court's moving things: the players and their joints, the
/// referee and his, the ball, the camera, and the 3D on-court player
/// indicators.
#[allow(clippy::type_complexity)]
pub fn track(
    mut commands: Commands,
    movers: Query<
        Entity,
        (
            Or<(
                With<SimPlayer>,
                With<crate::referee::RefereeView>,
                With<BallView>,
                With<SidelineCamera>,
                With<Indicator>,
                With<TeamIndicator>,
                With<ShotDot>,
            )>,
            Without<Smooth>,
        ),
    >,
    rigs: Query<&Rig, Or<(With<SimPlayer>, With<crate::referee::RefereeView>)>>,
    tracked: Query<(), With<Smooth>>,
) {
    for e in &movers {
        commands.entity(e).insert(Smooth::default());
    }
    for rig in &rigs {
        for &j in &rig.joints {
            if tracked.get(j).is_err() {
                commands.entity(j).insert(Smooth::default());
            }
        }
    }
}

/// Puts back what the game set before last frame's blend.
pub fn restore(mut tracked: Query<(&mut Transform, &mut Smooth)>) {
    for (mut transform, mut smooth) in &mut tracked {
        if let Some(raw) = smooth.raw.take() {
            *transform = raw;
        }
    }
}

/// Blends each tracked transform between its last two updates. Runs after
/// every system that places, poses or aims them this frame, before the
/// transforms propagate. A held ball rides the drawn hand, so it is left
/// where its system put it.
pub fn blend(
    on: Option<Res<crate::options::Options>>,
    sim: Res<Sim>,
    tape: Option<Res<crate::tape::Tape>>,
    paused: Option<Res<crate::game::Paused>>,
    intro: Option<Res<crate::intro::MatchIntro>>,
    clock: Res<SmoothClock>,
    time: Res<Time<Real>>,
    mut tracked: Query<(
        &mut Transform,
        &mut Smooth,
        Has<BallView>,
        Option<&Visibility>,
    )>,
) {
    let replaying = tape.as_deref().is_some_and(|t| t.replaying());
    let intro_active = !crate::intro::finished(intro);
    let paused_on = paused.as_deref().is_some_and(|p| p.on);
    let enabled = on.is_none_or(|o| o.0.smooth) && !replaying && !intro_active && !paused_on;
    let held = matches!(sim.world.ball.state, street_sim::BallState::Held(_));
    let step = 1.0 / f64::from(street_sim::TICK_HZ);
    let t = ((time.elapsed_secs_f64() - clock.at) / step).clamp(0.0, 1.0) as f32;
    for (mut transform, mut smooth, ball, visibility) in &mut tracked {
        if replaying || intro_active || visibility.is_some_and(|v| *v == Visibility::Hidden) {
            smooth.tick = None;
            continue;
        }
        match smooth.tick {
            Some(tick) if tick == clock.tick => {}
            // A new update (or a rewind, online): what the systems just set
            // is the new end; the old end where the blend starts.
            Some(tick) if tick < clock.tick => advance(&mut smooth, *transform, clock.tick),
            _ => {
                smooth.from = *transform;
                smooth.to = *transform;
                smooth.tick = Some(clock.tick);
            }
        }
        if !enabled || t >= 1.0 || (ball && held) {
            // Nothing to blend: what the systems set this frame stands
            // (the pause, a replay's own blending).
            continue;
        }
        smooth.raw = Some(*transform);
        transform.translation = smooth.from.translation.lerp(smooth.to.translation, t);
        transform.rotation = smooth.from.rotation.slerp(smooth.to.rotation, t);
        transform.scale = smooth.from.scale.lerp(smooth.to.scale, t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_shows_at_once_and_motion_blends() {
        let at = |x: f32| Transform::from_xyz(x, 0.0, 0.0);
        let mut s = Smooth {
            tick: Some(1),
            ..default()
        };
        // An update 0.3 on blends from the last; a 10-unit jump does not.
        advance(&mut s, at(0.3), 2);
        assert_eq!((s.from.translation.x, s.to.translation.x), (0.0, 0.3));
        advance(&mut s, at(10.3), 3);
        assert_eq!(s.from.translation.x, 10.3, "a cut does not blend");
        // A quarter turn is a cut too.
        let mut turned = at(10.3);
        turned.rotate_y(std::f32::consts::FRAC_PI_2);
        advance(&mut s, turned, 4);
        assert_eq!(s.from.rotation, s.to.rotation);
    }

    #[test]
    fn track_attaches_smooth_to_all_on_court_indicators() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let ring = world.spawn((Indicator(0), Transform::default())).id();
        let disc = world
            .spawn((
                TeamIndicator {
                    slot: 0,
                    star: false,
                },
                Transform::default(),
            ))
            .id();
        let dot = world.spawn((ShotDot(0), Transform::default())).id();
        world.run_system_once(track).unwrap();
        assert!(world.get::<Smooth>(ring).is_some());
        assert!(world.get::<Smooth>(disc).is_some());
        assert!(world.get::<Smooth>(dot).is_some());
    }

    #[test]
    fn blend_skips_replays_and_pause() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let sim_world = street_sim::World::new(
            street_sim::Hoop::native(),
            vec![street_sim::Player::new(0, [0.0, 0.0], 0.0)],
            street_sim::Rules::default(),
            1,
        );
        world.insert_resource(Sim {
            world: sim_world,
            inputs: Vec::new(),
            call: String::new(),
            pass_style: Vec::new(),
        });
        world.insert_resource(Time::<Real>::default());
        world.insert_resource(SmoothClock { tick: 2, at: 0.0 });
        let mut paused = crate::game::Paused::default();
        paused.on = true;
        world.insert_resource(paused);
        let e = world
            .spawn((
                Transform::from_xyz(1.0, 0.0, 0.0),
                Smooth {
                    from: Transform::from_xyz(0.0, 0.0, 0.0),
                    to: Transform::from_xyz(0.5, 0.0, 0.0),
                    tick: Some(1),
                    raw: None,
                },
            ))
            .id();
        world.run_system_once(blend).unwrap();
        // While paused, transform stays at exact game pose (1.0) without creeping.
        assert_eq!(world.get::<Transform>(e).unwrap().translation.x, 1.0);
        assert!(world.get::<Smooth>(e).unwrap().raw.is_none());

        // While replaying, Smooth::tick clears so replay exit never blends from
        // the last replay pose into the restored live pose.
        world.resource_mut::<crate::game::Paused>().on = false;
        let mut tape = crate::tape::Tape::default();
        let mut w = street_sim::World::new(
            street_sim::Hoop::native(),
            vec![street_sim::Player::new(0, [0.0, 0.0], 0.0)],
            street_sim::Rules::default(),
            1,
        );
        let dir = street_sim::replay::Director::default();
        let gates = street_sim::replay::Gates::default();
        for tick in 1..=3 {
            w.tick = tick;
            let slot = street_sim::replay::Slot {
                tick,
                ..Default::default()
            };
            tape.control
                .update(slot, &|| street_sim::replay::Objects::of(&w), &dir, gates);
        }
        tape.control
            .request(0.5, 2, 0, crate::tape::mode::SHOT, gates);
        w.tick = 4;
        tape.control.update(
            street_sim::replay::Slot {
                tick: 4,
                ..Default::default()
            },
            &|| street_sim::replay::Objects::of(&w),
            &dir,
            gates,
        );
        assert!(tape.replaying());
        world.insert_resource(tape);
        world.run_system_once(blend).unwrap();
        assert_eq!(world.get::<Transform>(e).unwrap().translation.x, 1.0);
        assert_eq!(world.get::<Smooth>(e).unwrap().tick, None);
    }

    #[test]
    fn blend_clears_during_intro_so_tip_off_does_not_interpolate_from_intro() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let sim_world = street_sim::World::new(
            street_sim::Hoop::native(),
            vec![street_sim::Player::new(0, [0.0, 0.0], 0.0)],
            street_sim::Rules::default(),
            1,
        );
        world.insert_resource(Sim {
            world: sim_world,
            inputs: Vec::new(),
            call: String::new(),
            pass_style: Vec::new(),
        });
        let mut real_time = Time::<Real>::default();
        real_time.advance_by(std::time::Duration::from_secs_f64(0.004));
        world.insert_resource(real_time);
        world.insert_resource(SmoothClock { tick: 0, at: 0.0 });
        let part = crate::intro::Part {
            script: 0,
            plan: street_sim::gamebreaker::SequencePlan {
                script: 0,
                kind: 0,
                frame_count: 10,
                actors: Vec::new(),
                curves: Vec::new(),
                ball_cues: Vec::new(),
                controls: street_sim::gamebreaker::Controls {
                    stop: None,
                    hold: None,
                    rerun: None,
                },
                finishes: Vec::new(),
            },
            actors: [None; 7],
            mirrored: false,
            hoop: 0,
            cast_only: true,
            draws: Vec::new(),
        };
        world.insert_resource(crate::intro::MatchIntro::showing(part));
        let e = world
            .spawn((Transform::from_xyz(2.0, 0.0, 0.0), Smooth::default()))
            .id();
        world.run_system_once(blend).unwrap();
        assert_eq!(world.get::<Transform>(e).unwrap().translation.x, 2.0);
        assert_eq!(world.get::<Smooth>(e).unwrap().tick, None);
        // After the intro finishes and sim steps to tick 1, tip-off pose shows directly.
        world.remove_resource::<crate::intro::MatchIntro>();
        world.resource_mut::<Sim>().world.tick = 1;
        world.resource_mut::<SmoothClock>().tick = 1;
        world.resource_mut::<SmoothClock>().at = 0.0;
        world.get_mut::<Transform>(e).unwrap().translation.x = 3.0;
        world.run_system_once(blend).unwrap();
        assert_eq!(world.get::<Transform>(e).unwrap().translation.x, 3.0);
    }
}
