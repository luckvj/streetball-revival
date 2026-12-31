//! The held ball as the original's ball update places it (`FUN_0014e060`,
//! from `FUN_0014a968` while the ball is held; traced raw 2026-10-16,
//! docs/TRACE.md "Blocks and the dribble on the original's bones").
//!
//! The holder's clip marks the frames the ball leaves the hand (state bit
//! 0x10) and comes back to it (0x20). On a frame with neither hand bit
//! (0xc), or between frames from a release frame, the ball is in flight
//! between them: the frame `r` at or before the clip's frame with 0x10
//! (searching back, round the cycle) and the frame `c` after it with 0x20;
//! the hand points of both (posed at those frames where the holder stands
//! now, the hand by each frame's bit 8) are its ends, and `t` the clip's
//! way from `r` to `c`. It moves straight across between them, and its
//! height falls straight from the release hand to the floor (the ball's
//! radius) and rises straight to the catching hand, the floor met at the
//! fraction `dA / (dA + dB / 0.8)` of the way (`dA`, `dB` the hands'
//! heights over the radius, 0.8 the floor's restitution, ball+0x138). Some
//! clips carry the ball other ways: 302 and 303 straight from hand to hand,
//! 222, 223, 300, 301 (and 270, 271 to frame 23, 252, 253 to frame 44) on
//! the floor. Otherwise the ball is in the hand: both hands (0xc) the point
//! between them, else the right on bit 8 and the left on 4
//! (`FUN_0014da20`, flag 0: the ball's radius off the palm).
//!
//! The ends are posed at their own frames where the holder stands now,
//! each moved by its root's way across from that frame to now (the
//! original keeps each end's root, ball+0xb0 and +0xd0, and lays the posed
//! hand on it). The rewrite's own: the hands are posed as [`crate::pose`]
//! poses a clip; the channel blends (flag 0x200000, `DAT_004b8380`) and the
//! cached ends (ball+0xc0, +0xe0, reused while the clip and both frames
//! stay) are not modelled. On a clip that carries it on the floor the ball
//! rolls (`0x14efd4..0x14f0ac`): its spin axis is up × its way across since
//! the update before (ball+0x80), made unit, and its spin that way over its
//! radius (none, about up, when the axis is under 0.0001); elsewhere in
//! the hands it keeps the spin it had, and the ball update turns it by that
//! spin every update it is held ([`World::place_held`]). The bounce's
//! sound (event 0x3c6670) is [`World::dribble_bounce`]'s.

use crate::pose::{self, Body, Frame, Place, Pose, Poses};

/// `FUN_0014da20` (flag 0, the ball's radius off the palm) on `pose` for
/// the hands a frame of `record` holds out (`state`, the frame `frame`'s):
/// both (0xc) the point between them, else the right on 8 and the left
/// (`0x14f194..0x14f2bc`).
pub fn in_hand(
    pose: &Pose,
    record: u16,
    frame: i32,
    state: u32,
    body: Body,
    radius: f32,
) -> [f32; 3] {
    let at = |hand| pose::hand_point(pose, i32::from(record), frame, hand, body, Some(radius));
    if state & 0xc == 0xc {
        let (a, b) = (at(1), at(2));
        std::array::from_fn(|k| (a[k] + b[k]) * 0.5)
    } else {
        at(if state & 8 != 0 { 1 } else { 2 })
    }
}

/// Whether the ball is in flight on `record` at `time`: a dribbling clip
/// (a frame with 0x10) on a frame with no hand bit, or between frames from
/// a release frame (`0x14e45c..0x14e4b4`).
fn flying(poses: &Poses, record: u16, time: f32) -> bool {
    let Some(n) = poses.frames(record).map(|n| n as i32).filter(|&n| n > 0) else {
        return false;
    };
    let cur = time.rem_euclid(n as f32);
    let int = (cur as i32).min(n - 1);
    let s = poses.state(record, int);
    dribbles(poses, record) && (s & 0xc == 0 || (s & 0x10 != 0 && cur != int as f32))
}

/// The release frame at or before `cur` (searched back round the cycle)
/// and the catch frame after it, and the clip's way from one to the other.
fn ends(poses: &Poses, record: u16, cur: f32) -> Option<(i32, i32, f32)> {
    let n = poses.frames(record)? as i32;
    let state = |f: i32| poses.state(record, f.rem_euclid(n));
    let int = (cur as i32).min(n - 1);
    let mut release = int;
    while state(release) & 0x10 == 0 {
        release = if release == 0 { n - 1 } else { release - 1 };
        if release == int {
            break;
        }
    }
    let mut catch = int;
    while state(catch) & 0x20 == 0 {
        catch = if catch == n - 1 { 0 } else { catch + 1 };
        if catch == int {
            break;
        }
    }
    let (r, c, nf) = (release as f32, catch as f32, n as f32);
    let (along, length) = if c < r {
        if r <= cur {
            (cur - r, nf - r + c)
        } else {
            (nf - r + cur, nf - r + c)
        }
    } else {
        (cur - r, c - r)
    };
    let t = if length > 0.0 {
        (along / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((release, catch, t))
}

/// The live hand (actor+0x25c, 1 the right, 2 the left) after
/// `FUN_0014e060` holds the ball on `record` at `time`: on a dribbling
/// clip in the hand, 2 on a frame with 4 and else 1 (`0x14e490..0x14e4b4`);
/// in flight, the nearer end's frame's hand, 1 on 8 and else 2, if it has
/// one (`0x14e6f4..0x14e718`); on any other clip 1 on 8 alone, 2 on 4
/// alone, unchanged on both or neither (`0x14f194..0x14f1f0`).
pub fn live_hand(poses: &Poses, record: u16, time: f32, hand: u8) -> u8 {
    let Some(n) = poses.frames(record).map(|n| n as i32).filter(|&n| n > 0) else {
        return hand;
    };
    let cur = time.rem_euclid(n as f32);
    let int = (cur as i32).min(n - 1);
    let s = poses.state(record, int);
    if !dribbles(poses, record) {
        return match s & 0xc {
            8 => 1,
            4 => 2,
            _ => hand,
        };
    }
    if !flying(poses, record, time) {
        return if s & 4 != 0 { 2 } else { 1 };
    }
    let Some((release, catch, t)) = ends(poses, record, cur) else {
        return hand;
    };
    let near = poses.state(record, if t < 0.5 { release } else { catch });
    if near & 0xc == 0 {
        hand
    } else if near & 8 != 0 {
        1
    } else {
        2
    }
}

/// `FUN_0014e060`'s ball for a holder playing `record` at `time` (the
/// channel's float frame, +0x64), standing at `place`, with `body`.
pub fn ball_point(
    poses: &Poses,
    record: u16,
    time: f32,
    body: Body,
    place: Place,
    radius: f32,
) -> Option<[f32; 3]> {
    ball_place(poses, record, time, body, place, radius).map(|(at, _)| at)
}

/// Where a dribbling clip has the ball for the bounce's sound
/// (`0x14f410..0x14f4a4`: actor+0x388 set, the clip lets the ball go and
/// neither carries it on the floor nor hand to hand).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dribbled {
    /// In the hand.
    Hand,
    /// In flight: the clip's way `t` from the release to the catch, and
    /// the share of it the fall to the floor takes (`0x14f0e0`).
    Flight { t: f32, fall: f32 },
    /// Carried on the floor, rolling.
    Floor,
}

/// [`ball_point`] with where the dribble has the ball ([`Dribbled`]), none
/// off a dribbling clip or on one that carries it on the floor or hand to
/// hand.
pub fn ball_place(
    poses: &Poses,
    record: u16,
    time: f32,
    body: Body,
    place: Place,
    radius: f32,
) -> Option<([f32; 3], Option<Dribbled>)> {
    ball_place_on(poses, record, time, body, place, place.word, radius, None)
}

/// [`ball_place`] with `old_word` = the holder's facing word before this
/// update's turn (`FUN_00168ea8`): `actor+0xe0` was written at `old_word`
/// before the turn while `model+0x20` (`0x19cce8`) and `actor+0x50` use
/// `place.word`, so in a dribble flight `rotate(new, then) - rotate(old, now)`
/// differs from `rotate(new, then - now)` whenever the holder turns.
pub(crate) fn ball_place_turned(
    poses: &Poses,
    record: u16,
    time: f32,
    body: Body,
    place: Place,
    old_word: i32,
    radius: f32,
) -> Option<([f32; 3], Option<Dribbled>)> {
    ball_place_on(poses, record, time, body, place, old_word, radius, None)
}

/// [`ball_point`] on a model whose root bone is posed at height `root`
/// (through a blend, the blended model's), which the flight's stored ends
/// are laid from (`0x19cce8`, `model+0x20`); none, the clip's own at
/// `time`.
pub fn ball_point_on(
    poses: &Poses,
    record: u16,
    time: f32,
    body: Body,
    place: Place,
    radius: f32,
    root: Option<f32>,
) -> Option<[f32; 3]> {
    ball_place_on(poses, record, time, body, place, place.word, radius, root).map(|(at, _)| at)
}

#[allow(clippy::too_many_arguments)]
fn ball_place_on(
    poses: &Poses,
    record: u16,
    time: f32,
    body: Body,
    place: Place,
    old_word: i32,
    radius: f32,
    root: Option<f32>,
) -> Option<([f32; 3], Option<Dribbled>)> {
    let n = poses.frames(record)? as i32;
    if n == 0 {
        return None;
    }
    let state = |f: i32| poses.state(record, f.rem_euclid(n));
    let cur = time.rem_euclid(n as f32);
    let int = (cur as i32).min(n - 1);
    let hand_at = |frame: i32| -> Option<[f32; 3]> {
        let pose = poses.pose(
            Frame {
                record,
                time: frame as f32,
                looping: false,
            },
            body,
            place,
        )?;
        Some(in_hand(&pose, record, frame, state(frame), body, radius))
    };
    if !flying(poses, record, time) {
        // In the hand (`0x14f128..0x14f2c4`).
        let pose = poses.pose(
            Frame {
                record,
                time: cur,
                looping: true,
            },
            body,
            place,
        )?;
        let dribbled = dribbles(poses, record).then_some(Dribbled::Hand);
        return Some((
            in_hand(&pose, record, int, state(int), body, radius),
            dribbled,
        ));
    }
    let (release, catch, t) = ends(poses, record, cur)?;
    let c = catch as f32;
    // The ends where the clip's root had them (ball+0xb0, +0xd0: each
    // end's root, posed with it and laid where the holder stands now): the
    // root's way across from that frame to now, at the height scale, turned
    // by the facing. The played captures' dribbles in flight come within
    // 0.012 (median) of the original's ball with it, 0.034 without.
    // Each end's offset from its frame's root (+0xc0, +0xe0) rides on the
    // model's root as posed now, its height too (the third attract
    // match's catcher into his dribble at update 1012: through the blend
    // the model's pelvis, 4.97, is not the clip's).
    let shift = |frame: i32| -> Option<[f32; 3]> {
        let at = |time: f32| {
            poses.root(Frame {
                record,
                time,
                looping: false,
            })
        };
        let (then, now) = (at(frame as f32)?, at(cur)?);
        let lift = root.map_or(0.0, |r| r - then[1] * body.height);
        let new_yaw = pose::actor_turn(place.word);
        let old_yaw = pose::actor_turn(old_word);
        let t_rot = pose::rotate(new_yaw, [then[0] * body.height, 0.0, then[2] * body.height]);
        let n_rot = pose::rotate(old_yaw, [now[0] * body.height, 0.0, now[2] * body.height]);
        Some([t_rot[0] - n_rot[0], lift, t_rot[2] - n_rot[2]])
    };
    let (sa, sb) = (shift(release)?, shift(catch)?);
    let a = hand_at(release)?;
    let b = hand_at(catch)?;
    let a: [f32; 3] = std::array::from_fn(|k| a[k] + sa[k]);
    let b: [f32; 3] = std::array::from_fn(|k| b[k] + sb[k]);
    let mut at: [f32; 3] = std::array::from_fn(|k| a[k] * (1.0 - t) + b[k] * t);
    let on_floor = matches!(record, 222 | 223 | 300 | 301)
        || (matches!(record, 270 | 271) && c <= 23.0)
        || (matches!(record, 252 | 253) && c <= 44.0);
    let mut dribbled = None;
    if matches!(record, 302 | 303) {
        // Hand to hand.
    } else if on_floor {
        at[1] = radius;
        dribbled = Some(Dribbled::Floor);
    } else {
        // The bounce (`0x14efd4..0x14f128`).
        let (da, db) = (a[1] - radius, b[1] - radius);
        if da > 0.0 && db > 0.0 {
            let whole = da + db / crate::ball::FLOOR_RESTITUTION;
            let fall = da / whole;
            if fall > 0.0 && fall < 1.0 {
                at[1] = if t <= fall {
                    a[1] - (t / fall) * da
                } else {
                    radius + ((t - fall) / (1.0 - fall)) * db
                };
                dribbled = Some(Dribbled::Flight { t, fall });
            }
        }
    }
    Some((at, dribbled))
}

/// The roll on a clip that carries the ball on the floor
/// (`0x14efd4..0x14f0ac`): the axis up × the way across from `before` to
/// `now`, made unit, and that way over the radius; under 0.0001 none, about
/// up.
pub fn roll(before: [f32; 3], now: [f32; 3], radius: f32) -> ([f32; 3], f32) {
    let d = [now[0] - before[0], now[2] - before[2]];
    let axis = [d[1], 0.0, -d[0]];
    let l = crate::math::len(axis[0], axis[2]);
    if f32::from_bits(0x38d1_b717) < l {
        (axis.map(|c| c / l), crate::math::len(d[0], d[1]) / radius)
    } else {
        ([0.0, 1.0, 0.0], 0.0)
    }
}

/// Whether `record` dribbles: a frame of its clip lets the ball go (0x10).
pub fn dribbles(poses: &Poses, record: u16) -> bool {
    poses
        .frames(record)
        .is_some_and(|n| (0..n as i32).any(|f| poses.state(record, f) & 0x10 != 0))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_ball_carried_on_the_floor_rolls_the_way_it_goes() {
        // Moving 0.25 along +x at radius 0.47: about -z (up × +x), the top
        // going the way it moves, 0.25 / 0.47 an update; standing, none.
        let r = 0.46875;
        let (axis, spin) = super::roll([1.0, r, 2.0], [1.25, r, 2.0], r);
        assert_eq!(axis, [0.0, 0.0, -1.0]);
        assert!((spin - 0.25 / r).abs() < 1e-6);
        assert_eq!(
            super::roll([1.0, r, 2.0], [1.0, r, 2.0], r),
            ([0.0, 1.0, 0.0], 0.0)
        );
    }

    #[test]
    fn bounce_handles_non_positive_hand_clearance_without_nan() {
        use crate::pose::{BONES, Body, ClipData, Place, Poses, SkeletonBone};
        let mut skeleton = vec![
            SkeletonBone {
                parent: Some(0),
                translation: [0.0; 3],
                rotation: [0.0, 0.0, 0.0, 1.0],
            };
            BONES
        ];
        skeleton[0].parent = None;
        let radius = 0.46875_f32;
        // Release at frame 0 (da == 0.0), catch at frame 4 (db > 0.0).
        let states = vec![0x18, 0, 0, 0, 0x28];
        let clip = ClipData {
            raw_pose: false,
            hinges: Vec::new(),
            bones: Vec::new(),
            rotations: vec![Vec::new(); states.len()],
            root: vec![
                [0.0, radius, 0.0],
                [0.0, 1.5, 0.0],
                [0.0, 2.0, 0.0],
                [0.0, 2.5, 0.0],
                [0.0, 3.0, 0.0],
            ],
            states,
        };
        let poses = Poses::new(&skeleton, vec![clip], vec![Some((0, false))]).unwrap();
        let place = Place {
            position: [0.0; 3],
            word: 0,
        };
        let body = Body::uniform(1.0);
        for time in [0.0, 1.0, 2.0, 3.0] {
            let (pos, _) = super::ball_place_on(&poses, 0, time, body, place, 0, radius, None)
                .expect("dribble position");
            assert!(pos.iter().all(|c| c.is_finite()), "time {time}: {pos:?}");
        }
    }
}
