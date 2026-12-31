//! The game simulation: everything that decides what happens on the court,
//! separate from how it is drawn.
//!
//! The world advances in fixed ticks of [`TICK_SECONDS`] from per-player
//! [`Input`]s and nothing else, so the same inputs give the same game. That is
//! what online play will build on: peers (or a server) only need to agree on
//! the inputs. Randomness (shot outcomes, steals, rebounds) comes from a seeded
//! generator inside the [`World`], and the computer players ([`ai`]) are part
//! of the world: an input marked as the computer's is replaced by the pad the
//! AI builds inside [`World::step`], so every peer computes the same pads.
//!
//! The game is the original game's: three on three, full court, played to 21
//! and won by two, 1 point inside the long-range arc and 2 beyond it, with a
//! shot clock.
//!
//! Coordinates are the original's own frame: the court's, in the game's
//! units (the rim is 11.75 up, so a unit is about 0.85 ft), y up, the long
//! axis along x. Team 0 attacks the +x basket (hoop 0), which is on the
//! left of the game's sideline camera, and team 1 the -x basket (hoop 1),
//! as the original's side bytes have it (game+0x98: +1 for team 0, -1 for
//! team 1; [`restart::side`]). Positions, sides and the original's angle
//! words agree with captures of the original without any mirroring
//! (docs/TRACE.md "The court's frame").

pub mod advanced;
pub mod ai;
pub mod backdown;
pub mod ball;
pub mod block;
pub mod bracket;
pub mod cab;
pub mod camera;
pub mod combo;
pub mod contact;
pub mod control;
pub mod counter;
pub mod crowd;
pub mod disc;
pub mod dive;
pub mod dribble;
pub mod gait_select;
pub mod game_class;
pub mod game_phase;
pub mod gamebreaker;
pub mod guard;
pub mod hands;
pub mod head;
pub mod held;
pub mod input;
pub mod jump;
pub mod leap;
pub mod look;
pub mod math;
pub mod meter;
pub mod ordinary;
mod passing;
pub mod passout;
pub mod player;
pub mod pose;
pub mod putback;
pub mod rebound;
pub mod receiver;
pub mod records;
pub mod replay;
pub mod restart;
pub mod rim;
pub mod rng;
mod rules;
pub mod school;
pub mod scoring;
pub mod self_toss;
mod shooting;
pub mod shot_clock;
mod snapshot;
pub mod stand;
pub mod stats;
pub mod story;
pub mod street;
pub mod swipe;
pub mod timing;
mod timing_tables;
pub mod touch;
pub mod trick;
pub mod turbo;
pub mod validation;

pub use ball::{Ball, BallState, Pass, Shot};
pub use combo::{Chain, Slot};
pub use input::{
    ButtonEdges, GaitFamily, Input, button, combine_input_intensity, compute_physical_motion, dpad,
    dpad_magnitude, evaluate_gait_family_hysteresis, gait_query_mask, native_cos_1024,
    native_sin_1024, native_velocity_step,
};
pub use passing::{
    FIRST_PASS_FLIGHT, INBOUND_RELEASE, PASS_MIN_FLIGHT, PASS_SPEED, PassAim, PassStyle, Windup,
    flight_updates,
};
pub use player::{Action, Gait, NativeTricks, Player, Ratings, Shooter, TrickIdentity};
pub use rng::Rng;
pub use rules::{CLOCKS, Difficulty, Goal, Mode, Rules, Scoring};
pub use shooting::{
    NATIVE_AIM_HEIGHT, NATIVE_BACKBOARD_BOUNDS_X, NATIVE_BACKBOARD_BOUNDS_Y,
    NATIVE_BACKBOARD_BOUNDS_Z, NATIVE_NET_BOTTOM_HEIGHT, NATIVE_NET_CONE_SCALE,
    NATIVE_RIM_COLLAR_X, NATIVE_RIM_COLLAR_Z_MAX, NATIVE_RIM_ENTRY_CONE_ANGLE, NATIVE_RIM_HEIGHT,
    NATIVE_RIM_OUTER_RADIUS, NATIVE_RIM_RADIUS, dunk_move_level, evaluate_shot_quality_tier,
};
pub use street::{Basket, Combo, TeamState};

/// Simulation rate: 60 ticks a second, the PS2 game's frame rate.
pub const TICK_HZ: u32 = 60;
pub const TICK_SECONDS: f32 = 1.0 / TICK_HZ as f32;

/// Gameplay tuning. Placeholder values chosen to look and play right with the
/// game's animations; the original game's numbers are not traced yet. Court
/// measurements are Rucker Park's painted lines.
pub mod tuning {
    /// Top speeds for an average player, units per second; the speed rating
    /// scales them by 0.9..1.1.
    pub const WALK_SPEED: f32 = 6.0;
    pub const RUN_SPEED: f32 = 13.0;
    pub const TURBO_SPEED: f32 = 17.0;
    /// Stick deflection from which the player runs rather than walks.
    pub const RUN_THRESHOLD: f32 = 0.6;
    /// How fast speed follows the stick, units per second per second, in
    /// the rewrite's own walk while a pass winds up or a swipe reaches
    /// without the disc's animations; the original's walk takes its
    /// record's speed at once ([`crate::guard`]). That walk slows by
    /// `DECELERATION`; the original's stand path zeroes the velocity at
    /// once and the stand script's planted foot carries him on
    /// ([`World::stand_tick`]).
    pub const ACCELERATION: f32 = 60.0;
    pub const DECELERATION: f32 = 45.0;
    /// Turning rate in that walk, radians per second; the original's
    /// facing turns 46 of 1024 an update ([`crate::guard::TURN`]).
    pub const TURN_RATE: f32 = 12.0;

    /// Where players can go: as far as the original's restart spots
    /// reach, 47 behind an end line and 31.5 beyond a sideline, each
    /// pushed out up to a foot more for a tall inbounder (`0x3cea20`,
    /// `FUN_0012b8b8`), so an inbounder can walk to his spot (Rucker
    /// Park's floor is Â±47.9 by Â±32.6; its painted court Â±42.3 by Â±27.4).
    /// The limit itself is the rewrite's: the original's actors are not
    /// held to a box. Streetball has no out of bounds, so players can
    /// chase a loose ball to the fence.
    pub const COURT_HALF_LENGTH: f32 = 48.0;
    pub const COURT_HALF_WIDTH: f32 = 32.5;
    /// Native court boundaries for ball containment from FUN_0014d1f8:
    /// X clamped at Â±42.0, Z clamped at Â±26.5 with outward velocity zeroed.
    pub const BALL_HALF_LENGTH: f32 = 42.0;
    pub const BALL_HALF_WIDTH: f32 = 26.5;
    /// `FUN_0016c908`'s long-range arc (`DAT_003d904c` / `DAT_003d9050`):
    /// at least 23.75 from the rim's spot on the floor, or at least 22.5
    /// from the long axis in the corners.
    pub const ARC_RADIUS: f32 = 23.75;
    pub const ARC_CORNER: f32 = 22.5;

    /// A jump shot's old stopwatch (before the script clock): the
    /// shooting hand peaked about 27 frames (0.9 s) in, 7.6 up; off the
    /// floor at `SHOT_TAKEOFF`, highest at the release, down at
    /// `SHOT_LANDING`. The display plays the shot script at its own rate
    /// (`street-game`'s `channel`).
    pub const SHOT_TAKEOFF: f32 = 0.5;
    pub const SHOT_RELEASE: f32 = 0.9;
    pub const SHOT_LANDING: f32 = 1.3;
    /// The shooters', dunkers' and lay-up jumpers' flights are their
    /// scripts' ([`crate::jump`]), the putbacks' too ([`crate::putback`]).
    /// A dunk with no row (the rewrite's guard: none starts one) rises
    /// `PUTBACK_RISE` updates straight up to the rim.
    pub const PUTBACK_RISE: f32 = 12.0;
    /// A scripted move past its last opcode still in the air comes down by
    /// itself this many updates on (the rewrite's guard; the scripts' own
    /// landing waits bring every one down first).
    pub const LANDING_LIMIT: i32 = 120;
    /// Height of the shooting hand at the release, before the jump.
    pub const RELEASE_HAND_HEIGHT: f32 = 7.6;
    /// Chance of a make for an average shooter, open: `MAKE_CLOSE` at the rim,
    /// falling by `MAKE_FALLOFF` per unit, never below `MAKE_FLOOR`.
    pub const MAKE_CLOSE: f32 = 0.9;
    pub const MAKE_FALLOFF: f32 = 0.02;
    pub const MAKE_FLOOR: f32 = 0.2;

    /// Dunks (with turbo held, where `World::dunk_on` has one on): the
    /// player flies to the rim and slams `DUNK_SLAM` seconds in.
    pub const DUNK_SLAM: f32 = 0.65;
    pub const DUNK_HEIGHT: f32 = 4.5;
    /// The putback's clip length on screen (the sim's own clock; the
    /// scripted dunks play their script's).
    pub const PUTBACK_TIME: f32 = 1.1;

    /// Passes fly at this speed, a little above chest height.
    pub const PASS_SPEED: f32 = 42.0;
    pub const PASS_HEIGHT: f32 = 4.8;
    /// The passer is busy this long.
    pub const PASS_TIME: f32 = 0.35;
    /// The receiver catches a pass within this distance of where it arrives.
    pub const CATCH_RANGE: f32 = 3.5;
    /// The rewrite's stand-in for the limbs a pass meets, used only
    /// without the disc's animations ([`crate::pose`]): a defender this
    /// close to a pass in its last quarter takes it.
    pub const INTERCEPT_RANGE: f32 = 1.8;

    /// Steals without the disc's animations (the swipe with them is
    /// [`crate::swipe`]: its script's span, its hand posed and tested every
    /// update, within 1.5 standing or 0.75 moving, `0x16d160..0x16d1bc`).
    /// The stand-in: the swipe lasts `STEAL_TIME`, 32 updates in 66 of the
    /// 115 swipes of the first attract capture (27..42), and tests once,
    /// `SWIPE_AT` into the swipe (update 13, the mode of the captures' nine
    /// strips, 1..14), a hand `HAND_REACH` ahead of the defender at the
    /// carried ball's height, within `HAND_RADIUS` (the standing distance)
    /// of the ball: the two captures' 126 swipes on a held ball had it
    /// there at update 13 in 9.5% (with the odds about 5% strips, against
    /// 7.1% seen).
    pub const STEAL_TIME: f32 = 32.0 / 60.0;
    pub const SWIPE_AT: f32 = 12.5 / 60.0;
    pub const HAND_REACH: f32 = 4.0;
    pub const HAND_RADIUS: f32 = 1.5;

    /// Jumps to block or rebound: `JUMP_HEIGHT` at `JUMP_PEAK`, down at `JUMP_TIME`.
    pub const JUMP_TIME: f32 = 0.8;
    pub const JUMP_PEAK: f32 = 0.4;
    pub const JUMP_HEIGHT: f32 = 3.0;
    /// A jumping defender this close to a shooter may block the shot.
    pub const BLOCK_RANGE: f32 = 4.5;
    pub const BLOCK_BASE: f32 = 0.2;
    pub const BLOCK_SKILL: f32 = 0.5;

    /// Loose balls: anyone in reach picks up a ball below `PICKUP_HEIGHT`; a
    /// jumping player catches it up to their reach plus the jump.
    pub const PICKUP_RANGE: f32 = 2.2;
    pub const PICKUP_HEIGHT: f32 = 5.5;

    /// Seconds between a basket and the inbound in a game without the
    /// original's six players (the rewrite's own restart: the nearest
    /// player is put on the baseline with the ball).
    pub const DEAD_BALL_TIME: f32 = 1.8;
    /// The six-player restart ends when all six are ready and the ball
    /// has been passed in (`FUN_0013e4c8`, phase 6); the original has no
    /// limit. The rewrite puts the ball in play as above if one runs this
    /// long, so a restart can never stall a game.
    pub const RESTART_LIMIT: f32 = 20.0;

    /// The turbo bar (0 to 1) empties in five seconds of held turbo and
    /// refills in seven and a half. The static initializer at `0x178860`
    /// stores `1 / (fps Ã— 5.0)` at `0x4b99a0` (`0x178a64..0x178ad0`) and
    /// `1 / (fps Ã— 7.5)` at `0x4b99a4` (`0x178ad4..0x178aec`); the actor
    /// update spends the first each frame a turbo bit (0x2000) is held in
    /// live play (`FUN_00190c08` at `0x1589a0`) and adds the second
    /// otherwise (`FUN_00190c68` at `0x1589c8`). (`FUN_00147cf8`'s
    /// `0x4b7e80`/`0x4b7e90`, the earlier reading, are 0.0 and 1.0 words of
    /// a static vector block, not turbo rates.)
    pub const TURBO_DRAIN_SECONDS: f32 = 5.0;
    pub const TURBO_REFILL_SECONDS: f32 = 7.5;
    /// The per-update amounts, divided as the original does.
    pub const TURBO_DRAIN: f32 = 1.0 / (crate::TICK_HZ as f32 * TURBO_DRAIN_SECONDS);
    pub const TURBO_REFILL: f32 = 1.0 / (crate::TICK_HZ as f32 * TURBO_REFILL_SECONDS);
    // A dunk costs nothing at its press (`FUN_0016b4b8`, `FUN_001693b8`
    // read the turbo buttons, not the bar; the third attract capture's
    // bars step at none of its 19 dunks). A trick move's turbo is the juke
    // press's ([`crate::turbo::MOVE`]); its length, fakeout and the
    // defender's reaction are the original's scripts and odds
    // (`crate::trick`).

    /// A passout special asks for and spends 0.2 of the bar
    /// (`FUN_00146278`, `0x1469d4..0x1469f8` and `0x14741c`).
    pub const TRICK_PASS_TURBO: f32 = f32::from_bits(0x3e4c_cccd);

    /// Defenders contest a fadeaway this much less (its drift is its
    /// script's `a1 f0`).
    pub const FADE_CONTEST: f32 = 0.5;
    /// The turbo block: a higher jump for this much turbo; it can goaltend a
    /// ball coming down within `GOALTEND_REACH`.
    pub const TURBO_JUMP_HEIGHT: f32 = 3.8;
    pub const TURBO_BLOCK_TURBO: f32 = 0.15;
    pub const GOALTEND_REACH: f32 = 2.5;
    /// How far a diver reaches for the ball without the disc's animations
    /// (the rewrite's stand-in for the dive's catch, [`crate::dive`]).
    pub const DIVE_PICKUP: f32 = 3.2;
}

/// Native ball gravity: `0014a3a4` uses 0x42009be3 times the default
/// scalar installed by `00153ddc..00153e24` (minus 0xbfa13ba4).
/// The original stores acceleration per frame, dividing this by 60Â².
pub const GRAVITY: f32 = f32::from_bits(0x4200_9be3) * -f32::from_bits(0xbfa1_3ba4);

/// A basket, as the simulation needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hoop {
    /// Centre of the rim.
    pub rim: [f32; 3],
    pub rim_radius: f32,
}

impl Hoop {
    /// The original's two rims, the one each team attacks: the ring's
    /// centre at x = side Ã— 36.75 (`FUN_001404e0`; 1.25 ft in from the
    /// board at 38), +36.75 for team 0 and -36.75 for team 1
    /// ([`restart::side`]), on the rim plane 11.91355 (`FUN_001515a8`,
    /// `FUN_001526d0`).
    pub fn native() -> [Hoop; 2] {
        [0, 1].map(restart::side).map(|side| Hoop {
            rim: [side * 36.75, crate::shooting::NATIVE_RIM_HEIGHT, 0.0],
            rim_radius: 0.75,
        })
    }
}

/// Where the game is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Play is on.
    Live,
    /// After a basket or a violation: nobody may touch the ball until `left`
    /// runs out, then `team` inbounds it.
    DeadBall {
        left: f32,
        team: usize,
    },
    Over {
        winner: usize,
    },
}

/// What a free ball met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BallSurface {
    Floor,
    Board,
    /// The rim or its collar.
    Rim,
    Net,
}

/// Something that happened during a tick, for sound, effects and the HUD.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Shot {
        player: usize,
        hoop: usize,
        points: u32,
    },
    Dunk {
        player: usize,
        hoop: usize,
    },
    Score {
        team: usize,
        player: usize,
        points: u32,
        basket: Basket,
    },
    RimOut,
    Block {
        player: usize,
        shooter: usize,
    },
    Pass {
        from: usize,
        to: usize,
        style: PassStyle,
    },
    Catch {
        player: usize,
    },
    Steal {
        player: usize,
        from: usize,
        /// The possession came from an airborne pass rather than a held-ball swipe.
        intercepted_pass: bool,
    },
    /// Any free-ball recovery, including a block caught in the air or an
    /// inbound pickup. Only [`Event::Rebound`] posts the rebound's slot 17.
    Pickup {
        player: usize,
    },
    /// The take posted slot 17 (`FUN_0014cb28`): a live ball in native
    /// state 0 or 6. Ordinary pickups do not pay or announce a rebound.
    Rebound {
        player: usize,
    },
    ShotClockViolation {
        team: usize,
    },
    /// The shot clock shows 21 (slot 48's post, `0x13f5c8`): the sound
    /// listener's handler draws `rand()` (`0x1a5cac`, [`World::libc_rand`]) and on an
    /// odd draw (`coin`) a defender calls it (`0x1a5cc0..0x1a5cd8`).
    ShotClockCall {
        coin: bool,
    },
    Inbound {
        player: usize,
    },
    GameOver {
        winner: usize,
    },
    /// A trick move scored at its script's end; `fakeout` is the
    /// defender it fooled, `level` its value class plus one, `script` its
    /// script (actor+0x264, [`trick::SCRIPTS`]).
    Trick {
        player: usize,
        level: u8,
        script: u16,
        fakeout: Option<usize>,
        /// The trick points it was worth (team `+0x24`, the HUD's pop-up).
        points: u32,
    },
    /// A restart's inbounder starts his walk to the spot ("throw inbound"'s
    /// first update, `FUN_0010b820` posting class `0x3c6510`, the
    /// listeners' slot 41).
    InboundWalk {
        player: usize,
    },
    /// A hand swung at the ball and missed it (class `0x3c64e0`, the
    /// listeners' slot 7): a block jumper's hands, once a jump, the first
    /// update his block test (`FUN_0016d888`, `0x16dc78`) finds them short
    /// of the ball; a swipe's strip knocking the ball loose (`FUN_0016cf30`,
    /// `0x16d7a8`), the swiper.
    Swing {
        player: usize,
    },
    /// A computer screener's "set pick" came within 5 of the defender he
    /// screens (`FUN_00118a30` posting class `0x3c68f0`, the listeners'
    /// slot 72), once a pick.
    PickCall {
        screener: usize,
    },
    /// A trick move started (class `0x3c6490`, the listeners' slot 2,
    /// posted as the trick's script starts: the trick press `0x15f5fc`,
    /// the two-person freestyle `0x15cdb4`): `level` its value class plus
    /// one (actor+0x248), `script` its script (actor+0x264).
    TrickStart {
        player: usize,
        level: u8,
        script: u16,
    },
    /// The handler lost the ball mid-trick. No longer sent: a trick alone
    /// never loses the ball in the original (`World::score_trick`); kept
    /// for the snapshot's and the listeners' sake.
    Fumble {
        player: usize,
    },
    /// A limb knocked a pass loose (`FUN_00137ed8` from the actor's
    /// update).
    Deflection {
        player: usize,
    },
    /// A trick counter took the ball from `from`.
    Counter {
        player: usize,
        from: usize,
    },
    /// A scoring possession's combo paid out: `points` in all, at `multiplier`.
    Combo {
        team: usize,
        points: u32,
        multiplier: u32,
        /// What the HUD reads from the ring as it pays (`FUN_002b87c0`): the
        /// classes of the slots the matched row walked, oldest first, âˆ’1 for
        /// slots the row left out.
        walked: [i8; 6],
        /// The payout (`game+0x150`).
        paid: u32,
        /// The newest slot's value (`game+0x88`), the paying event's own.
        newest: i32,
    },
    GamebreakerReady {
        team: usize,
    },
    /// A full meter's 30 seconds ran out and it emptied, with any pocketed
    /// gamebreaker ("meter drops", slot 67, from `FUN_00143c20`).
    MeterDropped {
        team: usize,
    },
    Pocket {
        team: usize,
    },
    Cancel {
        team: usize,
    },
    /// A gamebreaker shot went up.
    Gamebreaker {
        player: usize,
        level: u8,
    },
    /// One newly applied staged frame; freeze ticks do not repeat it.
    GamebreakerFrame {
        script: usize,
        frame: u32,
        mirrored: bool,
    },
    Layup {
        player: usize,
    },
    PumpFake {
        player: usize,
    },
    /// A defender jumped at a pump fake: `FUN_0013f950`'s slot 73, the
    /// post the Pump Fake lesson passes on (`FUN_0018e990`).
    PumpFakeBite {
        player: usize,
    },
    /// A move asked more of `player`'s bar than he has: the "no turbo"
    /// message (`0x3c6520`, his actor index), posted by the passout special
    /// (`0x146a14`), the pick press (`0x15b7a4`), the juke (`0x15ce04`),
    /// the turbo block (`0x15d448`) and the counter stance (`0x15e0b0`).
    /// The audio's slot 10 (`0x1a5ed8`) plays its HUD buzz.
    NoTurbo {
        player: usize,
    },
    /// A dunker or an alley-oop flier left the floor on his script's aimed
    /// jump (`9e`, `FUN_001988b0`, `0x199840..0x199890`: on the floor, the
    /// slot 4 message, class `0x3c64b0`). `leap`: the flier's branch of its
    /// handler (`0x1a4a50`: state bit 15 and a dunk id other than 30);
    /// `finish`: the dunk's finish (actor+0x24c, 0..4); `dunk`: the dunk id
    /// (actor+0x1e8), 0 for none.
    TakeOff {
        player: usize,
        leap: bool,
        finish: u8,
        dunk: u16,
    },
    /// The ball thrown from a holder's hands (`FUN_0014c0c0`,
    /// `0x14c290..0x14c2d8`: ball+0xf4 set; class `0x3c65a0`, slot 18):
    /// `from` the passer (ball+0xfc), `to` its target (ball+0x100); `kick`
    /// the passer's actor+0x268 5 (a kick pass), `leaper` the target in an
    /// alley-oop's leap (state bit 15, `FUN_0016e9e0`).
    Launched {
        from: usize,
        to: usize,
        kick: bool,
        leaper: bool,
    },
    /// The free ball met a surface (`FUN_0014d1f8`'s contacts), `speed` the
    /// velocity it took off the ball per update (the net: its speed
    /// through it): the listener's slots 29 to 31 and 37.
    BallHit {
        surface: BallSurface,
        speed: f32,
    },
    /// A dunker took hold of the rim (`on`, slot 42, `0x15734c`) or let it
    /// go (slot 43, `0x1573a8`), on the hoop at `hoop`'s side.
    RimHold {
        player: usize,
        on: bool,
    },
    /// A turbo block swatted a shot on its way down.
    Goaltend {
        player: usize,
        shooter: usize,
    },
    Dive {
        player: usize,
    },
    /// The dribbled ball meets the floor (`0x3c6670` from the held ball's
    /// update, [`World::dribble_bounce`]): the sound listener's slot 31,
    /// the floor's, `speed` twice the height it fell this update
    /// (`0x14f588..0x14f5a4`).
    Dribble {
        holder: usize,
        speed: f32,
    },
    /// A player's head into the board, rising (`FUN_001389a8`, class
    /// `0x3c6920`): the listeners' slot 75, the rim's sway of 1.5 and the
    /// sound listener's 0x36 at him.
    RimBump {
        player: usize,
    },
    /// A passout's first leg ended and the ball goes on to its second
    /// (`FUN_00148378`, class `0x3c66f0` at `0x14862c`/`0x1486cc`): off the
    /// board (word 1 = 1) or off a defender's head (`head`, word 1 = 0).
    /// The listeners' slot 39.
    PassoutBounce {
        head: bool,
    },
    /// A hand took the ball: every take (`FUN_0014cb28`'s tail, class
    /// `0x3c6600` at `0x14d160`, whatever else it posted), the sound
    /// listener's slot 24.
    Take {
        player: usize,
    },
    /// Callback 27 after a slam (`FUN_001720a8`, class `0x3c6730`): the
    /// sound listener's slot 44 at the dunker; the pole's sway when he is
    /// the ball's last shooter.
    SlamShake {
        player: usize,
    },
    /// A screen on the holder's own defender by the arc (`0x3c6910`'s
    /// kind 3, [`World::post_contact`]'s 500): `defender` was screened.
    Pick {
        screener: usize,
        defender: usize,
    },
    /// The steal button without the ball: a reach for it, or with `counter`
    /// the trick-counter stance (the game's swipe and counter-stance
    /// scripts, `0x15da28`).
    Reach {
        player: usize,
        counter: bool,
    },
    /// A jump began. `block` unless the ball is loose: the game takes its
    /// block jumps (`0x15d3a0`) while the ball is held or in the air, its
    /// rebound jumps (`0x15ce50`) for a loose ball.
    Jump {
        player: usize,
        block: bool,
    },
    /// A dunker lets go of the ball at the rim, in or not (the game's shot
    /// release `0x14aaf8` for a dunk or an alley-oop dunk).
    Slam {
        player: usize,
        hoop: usize,
    },
    /// The replay director's draw at a basket (`FUN_003248d8`, raw
    /// `0x324bac`): one value of the shared generator (`FUN_003a16b8`)
    /// whose `% 100` under the basket's chance plays the instant replay.
    /// It follows the [`Event::Score`] it was drawn for.
    ReplayRoll {
        draw: u32,
    },
    /// A staged Level 2 gamebreaker's script reached the end of its replay
    /// command's span (`FUN_003355c8` dispatches category 1 opcode 0 at its
    /// frame plus its span, `FUN_00334b30`): the script manager replays the
    /// span on the command's camera (its state 5, `FUN_00336188`) and asks
    /// the replay manager for it (`crate::replay`, mode 7). The span's
    /// `frames`, `from` its first frame; `speed` in percent.
    StagedRerun {
        script: usize,
        mirrored: bool,
        from: u32,
        frames: u32,
        speed: u8,
        camera: u8,
    },
}

/// [`World::shown_start`]: taken afresh at the start of each actor's update
/// before anything reads it, so it is not part of the world's state (two
/// worlds that differ only here are the same game).
#[derive(Clone, Debug, Default)]
pub(crate) struct ShownStart(
    pub Vec<Option<(u64, pose::Held)>>,
    pub Vec<Option<(u64, u16, f32)>>,
    /// The first output of a stand begun this update (tick, actor, pose,
    /// the model as it was last posed: its pelvis's word and the facing it
    /// was posed at): its script ran at once (`FUN_0019c2f8`), its blend's
    /// first step posed; a script started over it holds that.
    pub Option<(u64, usize, pose::Held, Option<i16>, i32)>,
    /// A trick that ended this update (tick, actor, the clip and model it
    /// left): its callback 1 runs the locomotion in this channel step.
    pub Option<(u64, usize, ScriptShown)>,
    /// A trick move whose script ended this update (tick, actor, move,
    /// faked): `0x157dd0` posts its points after the head's look, past
    /// the locomotion its callback 1 ran.
    pub Option<(u64, usize, crate::player::TrickIdentity, Option<u8>)>,
    /// A computer's trick pass pressed this update (tick, passer, receiver,
    /// the head's defender, the board's point): it starts with the pass
    /// press after his locomotion ([`World::computer_trick_pass`]).
    pub Option<PendingTrickPass>,
    /// The actor whose update is running (none between them).
    pub Option<usize>,
    /// A heading match that turned the holder this update before his
    /// blend stored the ball's offset (tick, holder, the facing before and
    /// after): `FUN_00193300` stores it in the frame he faces then.
    pub Option<(u64, usize, i32, i32)>,
);

/// [`ShownStart`]'s computer trick pass: tick, passer, receiver, the
/// head's defender, the board's point.
pub(crate) type PendingTrickPass = (u64, usize, usize, Option<usize>, [f32; 3]);

impl PartialEq for ShownStart {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A scripted channel as it shows when its script calls the locomotion
/// (callback 1): the model, its local pose and its clip.
#[derive(Clone, Debug)]
struct ScriptShown {
    pose: pose::Pose,
    held: pose::Held,
    from: (u16, f32),
}

/// Opcode `92 00 05 00` at a running pass row's end (`FUN_00198540`):
/// channel 2, linked to channel 0, blends from the row's last pose into
/// the run over `length` updates, the counter 1 on the update the script
/// ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassTail {
    pub player: usize,
    /// The row's clip as its script ended (record and frame).
    pub record: u16,
    pub frame: f32,
    /// The world's tick of the update the script ended in.
    pub tick: u64,
    /// The blend's length (`92`'s second byte: 5, `pass_allyoop_run_1` 8).
    pub length: u8,
}

/// The receiver of a caught pass and the tick his catch animation ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Catch {
    pub player: usize,
    pub until: u64,
    /// The catch row whose script holds him ([`timing::CATCH_ROWS`]).
    pub row: u8,
    /// The pass's nominal flight in updates (`ball+0x64`), which the
    /// script's flight wait lasts the rest of.
    pub flight: u8,
    /// The update the pass was released in, when the script started.
    pub since: u64,
    /// Caught on the run (the row on channel 2 over his run, its lock of
    /// channel 0 held while bit 9 is).
    pub running: bool,
}

/// [`World::update_order`] of a world made by [`World::new`]: the
/// rewrite's own, the highest index first.
pub const HIGHEST_FIRST: [u8; 6] = [5, 4, 3, 2, 1, 0];

/// The construction's draws that place actors 1 to 5 in the update order
/// (`FUN_0033cf98`, each AIPhysPlayer after the first at a random place
/// among those in, `r % (k + 1)`), counted from one after the reseed's
/// state, for a court of `spectators` seats ([`construction_draws`]):
/// the first team's second and third players' inserts, then the second
/// team's three. Logged live in the original (every shared draw's caller,
/// docs/TRACE.md "The game's construction, draw by draw"): it reproduces
/// save state 1's order (5, 0, 4, 3, 1, 2, Uptown) and save state 9's (4,
/// 0, 5, 3, 1, 2, NYC Rec Center) from their reseeds, and two attract
/// matches' registries.
pub fn order_draws(spectators: u32) -> [u32; 5] {
    let s = spectators;
    let t = team_draw(spectators);
    [s + 3, s + 6, s + 15 + t, s + 18 + t, s + 21 + t]
}

/// Whether each team's construction makes `FUN_0018b490`'s draw (its
/// pick among the team's players, `r % n` or `r % 3`): only for a side
/// whose person count (game+0x9a + side) is 0, which `FUN_0013cf58`
/// writes after the teams are built, so the draw reads whatever the
/// game object's memory held. Every game logged or captured with
/// spectators drew it for both teams (two attract matches, the fresh
/// boot's Pick Up game, a story game, save states 1 and 9); the attract
/// match on Broad Street, which has none, drew it for neither. The
/// rewrite's own rule from those: both teams draw when the court built
/// spectators, neither when it built none.
fn team_draw(spectators: u32) -> u32 {
    u32::from(spectators > 0)
}

/// The shared generator's draws from the reseed to `FUN_0012e798`'s pair
/// when the game is built straight after it (`FUN_002f3000`): the crowd's
/// one height a seat (`FUN_0030b9b8`, `0x30c478`; no spectators on Broad
/// Street, nor in the School, whose front-end mode 1 skips them at
/// `0x30ac08`), then the two teams (`FUN_00189cf0`): each player's
/// standing clip (`FUN_001563a8`, `r % 5`) and his blend's heading
/// (`FUN_00196698`), after the first player an insert into the update
/// order ([`order_draws`]), the team's pick ([`team_draw`]), and the
/// three players' placements (`FUN_00189bc0`: `FUN_00156ab0`'s clip and
/// its heading each). 29 draws for the teams.
pub const fn construction_draws(spectators: u32) -> u32 {
    let t = if spectators > 0 { 1 } else { 0 };
    spectators + 29 + 2 * t
}

/// Uptown's seats (`FOREST`'s plan): the fresh boot's Pick Up game and
/// save state 1's court.
pub const UPTOWN_SPECTATORS: u32 = 15;

/// [`World::stage_bounds`] of a world made by [`World::new`]: the
/// rewrite's own pair for the two draws of `FUN_0012e798` (`rand() % 6`,
/// 0..5, and `15 + rand() % 3`, 15..17), near their means. The original
/// draws a pair every game, the shared generator's two outputs when the
/// game is built (ten captured games hold nine pairs: docs/TRACE.md "Held
/// side fades and the stage bounds across games"); a game built on the
/// session's generator ([`World::from_generator`]) draws them so. A world
/// from a bare seed keeps this pair: its generator was never run, and the
/// first two draws of [`rng::Rng::new`] are 5 and 16 for every seed below
/// a wrap (docs/TRACE.md "The session's generator").
pub const STAGE_BOUNDS: [u32; 2] = [2, 16];

/// [`construction_draws`] on Uptown: 46, as the fresh boot's Pick Up game
/// drew from Choose Team's reseed to its pair.
pub const CONSTRUCTION_DRAWS: u32 = construction_draws(UPTOWN_SPECTATORS);

/// [`World::side_teams`] for a side whose team the game doesn't name.
pub const NO_TEAM: u16 = u16::MAX;

/// The updates every actor is barred after a basket (`FUN_00141818`,
/// `0x141970`: actor+0x1a8 = 0x28).
pub const BASKET_BAR: u16 = 40;
/// Team Whitewater (database team 44, `0x2c`), the boss of the tournament
/// at event 5: the type the points, lesson and trick-point games' pocket
/// and cancel checks test (`FUN_0012ebf0`, `FUN_0012ed28`, `FUN_0018c8e0`,
/// `FUN_0018ca20`).
pub const WHITEWATER: u16 = 0x2c;

#[derive(Clone, Debug, PartialEq)]
/// The game: the players, the ball, the score and the dice. The same inputs
/// and seed give the same game (see the module docs) â€” which is what a
/// replay is: restore an older snapshot and re-step it with the recorded
/// inputs ([`World`] is [`Clone`] exactly for that).
pub struct World {
    pub tick: u64,
    /// The baskets by the team that attacks each ([`target_hoop`]): the
    /// +x one first.
    pub hoops: [Hoop; 2],
    pub players: Vec<Player>,
    pub ball: Ball,
    pub rules: Rules,
    /// Points per team.
    pub score: [u32; 2],
    /// game+0x4b0/+0x4b4 of a points game: the bounds of the catch-up
    /// tables' three stages ([`shooting::catch_up_cell`]). The original's
    /// constructor draws them once a game from the shared generator
    /// (`FUN_0012e750` -> `FUN_0012e798`: `rand() % 6`, then
    /// `15 + rand() % 3`), whose state then carries the boot, the front
    /// end and the earlier games' draws. A game built on the session's
    /// generator ([`World::from_generator`]) draws them so; one from a bare
    /// seed ([`World::new`]) keeps [`STAGE_BOUNDS`], the rewrite's own
    /// (docs/TRACE.md "The session's generator"). A replay of a captured
    /// match sets them. The trick-point and Gamebreaker Wins games derive
    /// theirs from the target (`FUN_0018c5c0`, `FUN_001457f8`) and do not
    /// read these.
    pub stage_bounds: [u32; 2],
    /// The order the six actors update in each frame, first to last: the
    /// process registry's (`FUN_0033ce00` runs it front to back), where
    /// `FUN_0033cf98` puts each AIPhysPlayer the AITeams build at a random
    /// place among those already in, `rand() % (k + 1)` for the k in so
    /// far. A game built on the session's generator
    /// ([`World::from_generator`]) draws it so; one from a bare seed
    /// ([`World::new`]) keeps [`HIGHEST_FIRST`]. Each computer actor's AI
    /// frame runs in his update, so what one reads of another (a shot let
    /// go, a lob's leaper, a spot pass's receiver) is that update's for an
    /// actor earlier in the order and the last update's for one later.
    pub update_order: [u8; 6],
    /// Trick points, combos and gamebreakers per team.
    pub teams: [TeamState; 2],
    /// The team on offense: holding the ball, or the last to have held it.
    pub possession: usize,
    /// Seconds left to shoot.
    pub shot_clock: f32,
    pub phase: Phase,
    /// The original's game phase and the fields its transitions keep
    /// (game+0xf4, +0x110, +0x440, +0x104, +0x448; [`game_phase`]), which
    /// the computer players and the restarts read. [`World::phase`] moves
    /// with it: its phase 6 is [`Phase::DeadBall`], its 9 follows
    /// [`Phase::Over`].
    pub game_phase: game_phase::GamePhase,
    /// What happened in the last tick.
    pub events: Vec<Event>,
    /// A give 'n go in progress: (passer, receiver). The passer gets it back
    /// by calling for it.
    pub give_and_go: Option<(usize, usize)>,
    /// game+0x94: the ball has changed sides at a take (`FUN_001415c0`)
    /// and nobody has shot, passed or juked since (`0x15b204`, the pass
    /// start `0x15fa20`, the trick press `0x15f1c8`; the actors' reset
    /// `0x1569c0`). While it is set a person's shot needs the button
    /// pressed; otherwise holding it is enough ([`World::shoots`]).
    pub fresh_take: bool,
    /// `0x3d7080`: the restart's count of updates a recovering man's
    /// stick is held, shared by all ([`World::recover_hold`]).
    pub recover_count: i32,
    /// `DAT_003d5600`: the dribble's bounce sound is armed
    /// ([`World::dribble_bounce`]).
    pub dribble_armed: bool,
    /// The hoops' give ([`rim`]): index 0 the hoop at -x, 1 at +x.
    pub rims: [rim::Rim; 2],
    /// Their models' bones (the court's hoop skeletons; Rucker's without
    /// the disc). Not part of a snapshot: every peer loads the same court.
    pub rim_rigs: [rim::Rig; 2],
    /// A pass pressed and still in the passer's hands until its animation
    /// lets go ([`passing::Windup`]).
    pub windup: Option<passing::Windup>,
    /// `DAT_003d65a0`: the last pass's flight in updates, the press's
    /// estimate (stored truncated at `0x160010`) until the release puts
    /// the receiver's count there (`0x162330`); callback 39 leads a moving
    /// target by it.
    pub pass_flight: i32,
    /// A caught pass still holding its receiver in the catch animation
    /// (actor+0xa4 bit 9) until `until` ([`timing::catch_hold`]).
    pub catch: Option<Catch>,
    /// A running pass row's end on channel 2 (opcode `92`): its upper body
    /// blending back into the run ([`PassTail`]).
    pub pass_tail: Option<PassTail>,
    /// Inside the contact manager (`FUN_00133bb0`, after the actors): a
    /// reaction it starts runs its first update at once and none in the
    /// actor's next update (the channel was stepped this frame: the third
    /// attract match's knocked blocker holds his blend's counter at 1 for
    /// update 971). Never set between updates.
    pub(crate) contact_phase: bool,
    /// The tick each player last let go of each turbo button (L1, R1, L2,
    /// R2; `FUN_00130a28`'s controller+0xec), `u64::MAX` for none: one
    /// pressed again soon after dives ([`dive`]).
    turbo_releases: Vec<[u64; 4]>,
    rng: rng::Rng,
    previous_inputs: Vec<Input>,
    /// The disc's staged Level 2 gamebreakers, when the match has them
    /// (`street-game`'s `staged::config`). Fixed for the match.
    pub staged: Option<std::sync::Arc<gamebreaker::Config>>,
    /// The original's gait records and each player's profile, when the
    /// match has them (`street-game` reads them from the disc). Fixed for
    /// the match; without them the generic walk and run stand in.
    pub gait: Option<std::sync::Arc<gait_select::GaitConfig>>,
    /// Which variants of each staged family have played.
    pub variety: gamebreaker::Variety,
    /// A staged gamebreaker playing: the players and ball follow its
    /// script, the clocks stop, and no input counts until it ends.
    pub sequence: Option<gamebreaker::Sequence>,
    /// A staged gamebreaker asked for and not yet posed, with the updates
    /// left before it is: the gamebreaker task's first update starts its
    /// script (`FUN_00144ef8` state 0, `FUN_00335e90`), the script manager
    /// poses its frame 0 the update after (the School's Level 2 capture:
    /// two updates after the press). Play goes on meanwhile.
    pub staged_start: Option<(gamebreaker::Sequence, u8)>,
    /// The court's crowd groups and this update's calls to them
    /// ([`crowd`]).
    pub crowd: crowd::Crowd,
    /// This update's draws for the camera's courtside eyes ([`camera`]).
    pub camera_draws: Vec<u32>,
    /// The camera manager's +0x4c: the attract's cuts are on (its handlers
    /// toss a coin for a courtside eye at a launch, [`camera`]). Not
    /// saved: the game sets it before each update.
    pub attract_cuts: bool,
    /// Whether the attract camera is currently on a courtside (`Positioned`)
    /// helper, so slot 24 (`FUN_00302f00`) may flip its coin on a take; not saved.
    pub attract_positioned: bool,
    /// This update's launch cut to a courtside eye (slot 11's handler,
    /// `FUN_00302a78`), its four values in [`World::camera_draws`].
    pub shot_cut: bool,
    /// This update's take cut to a new courtside eye (slot 24's handler,
    /// `FUN_00302f00`), its four values in [`World::camera_draws`].
    pub take_cut: bool,
    /// Each actor's pose as his channel showed it when his update began
    /// (the output `FUN_001935c8` copies at a blend's start, whatever this
    /// update's locomotion has since asked for), with the tick it was
    /// taken; not saved (it is taken again each update).
    pub(crate) shown_start: ShownStart,
    /// The pelvis word (`FUN_00154230`) of a holder whose pass press goes
    /// in out of another move, taken on the model his move showed before
    /// the press cleared it, for the pass filter's yaw
    /// ([`timing::pass_verdicts`]); not saved (within the press).
    pub(crate) pass_yaw: Option<(usize, i32)>,
    /// The clip and frame channel 0 showed before a pass press cleared
    /// another move, so the pass script's blend and `RESYNC` (`0x10000`)
    /// start from that move's clip instead of the walk underneath; not saved.
    pub(crate) pass_from: Option<(usize, (u16, f32))>,
    /// `actor+0x2b4`, `+0x2c0`, `+0x2d0`: set by `snap_formation` (`FUN_001704e0`),
    /// consumed at the end of the actor's next update (`0x157a0c..0x157ad4`) to
    /// re-snap position, heading, and channel 0 (`0x4574e2`).
    pub(crate) snap_hold: Vec<Option<([f32; 2], f32)>>,
    /// The combo manager (game+0xd0, [`combo::Manager`]): the match's one
    /// ring of events and the words its dispatchers keep ([`scoring`]).
    pub combo: combo::Manager,
    /// Ball+0x10c and +0x158: the last holder a teammate's take keeps as
    /// the assister, and the held updates left before he is forgotten
    /// ([`scoring::ASSIST_UPDATES`]; `FUN_0014cb28`, `FUN_0014e060`).
    pub assist: Option<(usize, u16)>,
    /// Game+0x44c..+0x460: the block jumpers watched for a pump fake's
    /// points ([`World::step_pump_fake_watch`]).
    pub pump_fake_watch: Vec<bool>,
    /// Game+0x494: the count when the holder was last in a jump shot on
    /// the floor (0 once he is in the air).
    pub pump_fake_left: i32,
    /// Game+0x498: the updates the holder has been in his jump shot.
    pub pump_fake_shot: i32,
    /// The shot clock's words beside its time ([`shot_clock::ShotClock`]).
    pub clock: shot_clock::ShotClock,
    /// A Street School lesson's id (game+0x9c 4, the game's vt+0xb4), when
    /// the match is one: the meter stops at 49,999 outside the
    /// gamebreaker lessons ([`World::fill_meter`]).
    pub lesson: Option<u8>,
    /// `DAT_003c7af8` clear: a tutorial page was due at the lesson's
    /// launch (`FUN_0018ec28`), and the inbound waits `fps Ã— 0.5`, not
    /// `fps Ã— 2` ([`crate::ai`]'s "throw inbound").
    pub lesson_page: bool,
    /// The story modes' outer weight (the game record's mode 4, the league
    /// Challenge, or 5, Be A Legend: `FUN_00140a30` and `FUN_00143458`
    /// recompute their mix's weight from the run's progress,
    /// [`crate::meter::league_weight`], [`crate::meter::legend_weight`]); `None`
    /// in the other modes. Set with the meters' fill
    /// ([`World::configure_meter_fill`]).
    pub scenario: Option<f32>,
    /// The database team each side plays as ([`NO_TEAM`] when the game
    /// doesn't say): game+0x184 by side, its team record (+0x40) and the
    /// record's index across the team tables (`FUN_001ecdb8`, vt+0x14 of
    /// `0x461030`). A story game's career is its own record (49 in save
    /// state 4's), its crews the generic ballers' (36). Only Team
    /// Whitewater's ([`WHITEWATER`]) is read: the points, lesson and
    /// trick-point games' pocket checks never pocket for it and their
    /// cancel checks always cancel ([`crate::ai`]).
    pub side_teams: [u16; 2],
    /// The referee's toss that opens a match ([`World::start_opening_toss`]).
    pub opening_toss: OpeningToss,
    /// The jumpers' contest for the toss ([`Tip`]).
    pub tip: Tip,
    /// The dead ball is the rewrite's timed one ([`World::stage_dead_ball`],
    /// the lessons' entry): nobody walks to a restart spot.
    pub timed_dead_ball: bool,
    /// The game listener's +4: the last basket's scorer (`FUN_00141818`
    /// outside phase 9), whom the hold and the win celebrate.
    pub scorer: Option<usize>,
    /// game+0x10c: the win's celebration waits for the scorer to leave
    /// his dunk or leap ([`World::won_celebration`]).
    pub celebrate_pending: bool,
    /// The C library's generator (`FUN_003b42a0`'s word) as the stand
    /// scripts' callback 3 steps it ([`crate::stand`]). The original's is
    /// one with the presentation's and the speech's; the simulation keeps
    /// its own.
    pub libc: u32,
    /// The save's Replays option as the replay director reads it at a
    /// basket (`+0xc42f0`: 0 Always, 1 Automatic, 2 Manual), which decides
    /// whether its roll draws from the shared generator
    /// ([`Event::ReplayRoll`]). The game sets it each update; online peers
    /// share it.
    pub replays: u8,
    /// The contact manager's pushing counts ([`contact::Contacts`]).
    pub contacts: contact::Contacts,
    /// The computer players' state ([`ai`]).
    pub ai: ai::State,
    /// Game+0x4a4: the meters run ([`street::MeterClock`]).
    pub meter_clock: street::MeterClock,
    /// The match's statistics ([`stats::Stats`]).
    pub stats: stats::Stats,
    /// The disc's animations, for the rules that read bones ([`pose`]):
    /// not game state ([`pose::Bank`]).
    pub poses: pose::Bank,
    /// `0x3d75bc`: the last trick script the draw picked, which the next
    /// draw leaves out ([`World::start_trick`]); 255 for none yet.
    pub last_trick: u8,
    /// The receiver's catch row playing while a pass flies
    /// ([`touch::Catching`]), with the disc's animations.
    pub catching: Option<touch::Catching>,
    /// `DAT_003d70b4` and its spot: the pass's receiver runs to the spot
    /// and stops there ([`receiver::SpotRun`]).
    pub spot_run: receiver::SpotRun,
    /// The passout identity through its catch, with the board route's
    /// row and return leg ([`passout::Passout`], game+0x140..+0x160).
    pub passout: Option<passout::Passout>,
    /// The advanced dunk under way ([`advanced::Advanced`]).
    pub advanced: Option<advanced::Advanced>,
    /// The ball's offset its holder's blend stored (channel +0xa0 while
    /// +0xb0): the held ball eases from it to the new clip's hand over the
    /// blend ([`held`]).
    pub held_anchor: Option<held::Anchor>,
    /// Game+0xb0: the six turbo bars, a computer side's three sharing one
    /// ([`turbo`]).
    pub turbo: [f32; turbo::SLOTS],
    /// Actor+0x2ac by player: his update fills or drains his bar
    /// ([`World::update_turbo_owner`]).
    pub turbo_owner: Vec<bool>,
    /// The players a person controls (`FUN_00156d98` below 4): as this
    /// update's inputs had them, moved where the game moves them
    /// ([`control`]); a client drives the players it names next.
    pub people: Vec<bool>,
    /// What the game keeps of the people's control between updates
    /// ([`control::Control`]).
    pub control: control::Control,
    /// The gamebreaker task (game+0x434, [`street::GamebreakerTask`]): its
    /// end empties the meter whose gamebreaker it was.
    pub gamebreaker_task: Option<street::GamebreakerTask>,
}

/// The referee's jump ball that opens a match in the original (game phase
/// 1, `FUN_00141fd8`): the players wait at their tip-off spots while the
/// referee holds the ball, then his toss sends it up from the centre
/// circle (`FUN_0014c858`, ball state 7). The phase ends when someone has
/// the ball (`FUN_0013ee10`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpeningToss {
    /// No toss: play starts with an inbound, or the toss is over.
    #[default]
    None,
    /// The referee holds the ball; it goes up after this many more updates.
    Waiting(u16),
    /// The ball is up and nobody has caught it yet.
    Flight,
}

/// The jump ball's contest (`FUN_0015eaa0`, the actor's update while
/// the toss is up): each side's timing (`DAT_003d6578`, 1..20, -1 not
/// yet) and the winning jumper's side (`DAT_003d6570`, the winner's
/// actor index; -1 not decided). `FUN_00156870` clears both when the
/// actors are set up for a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tip {
    pub timing: [i32; 2],
    pub winner: i32,
    /// Each side's jumper has started his jump (the script lock, the
    /// animation's flag 2, keeps it from starting again).
    pub jumped: [bool; 2],
    /// `DAT_003d65b8`: the actors' reset for a match (`FUN_00156870`)
    /// sets it, and the next pass's catch draw flies that pass
    /// [`FIRST_PASS_FLIGHT`] updates and clears it: the tip.
    pub first_pass: bool,
    /// The toss's ball+0x64: the updates of its fall to its resting
    /// height, set as it goes free (`FUN_0014f6a0`, [`toss::fall_updates`]).
    pub toss_flight: i32,
    /// The toss's ball+0x60: the ball's updates since (one each ball
    /// update).
    pub toss_flown: i32,
}

impl Default for Tip {
    fn default() -> Self {
        Self {
            timing: [-1; 2],
            winner: -1,
            jumped: [false; 2],
            first_pass: false,
            toss_flight: 0,
            toss_flown: 0,
        }
    }
}

/// The opening toss's numbers.
pub mod toss {
    /// Updates from the intro's end to the launch. The original counts
    /// `DAT_004b5270` (the frame rate, 60, written at `0x11b230`) once all
    /// six players stand ready (`FUN_0011aea0`), then the referee's toss
    /// script (`0x44cb8f`) blends over 8 frames and reaches frame 6 over 50
    /// updates before its callback 44 (`0x17d278`) launches the ball:
    /// 60 + 8 + 50. A retained attract capture puts the launch 118 updates
    /// (within 2) after the intro cut.
    pub const WAIT_UPDATES: u16 = 118;
    /// Updates before that from the intro's end: the AI and the actors
    /// run one (their first draws, the teams' timers), then the intro
    /// task's end (`FUN_001855c8`) starts the tip (game vt+0x15c,
    /// `FUN_00141fd8`) and the six take their stands (`FUN_0018af20`,
    /// [`World::tip_stands`]). A live log of the attract's draws (615,
    /// 616, the launch at 734).
    pub const PREGAME_UPDATES: u16 = 2;
    /// The whole wait [`World::start_opening_toss`] starts.
    pub const OPENING_UPDATES: u16 = WAIT_UPDATES + PREGAME_UPDATES;
    /// The toss's apex (`FUN_0014c858`: 20.0).
    pub const APEX: f32 = 20.0;
    /// The tip-off spots by slot (`0x3cfbb0`, `FUN_0012e418`): x, times the
    /// team's side (the direction it attacks, [`crate::restart::side`]:
    /// the jumper and the man behind him stand in the half the team
    /// defends), and z. `FUN_0018af20` stands each player there facing the
    /// centre (`FUN_00170608`).
    pub const SPOTS: [[f32; 2]; 3] = [[-3.25, 0.0], [3.25, 7.0], [-7.0, 0.0]];
    /// Where the referee's hand lets the ball go: the retained attract
    /// capture's held ball in the update before its state-7 toss (sample
    /// 583). The ball waits there for the launch (the renderer puts it in
    /// the drawn referee's hands, `street-game`'s `referee`).
    pub const RELEASE: [f32; 3] = [
        f32::from_bits(0xbea4_b79a),
        f32::from_bits(0x40cb_d176),
        f32::from_bits(0xbf48_0b87),
    ];
    /// Where the referee stands while he holds the ball: `FUN_0017cf28`
    /// stores the vector (-0.9, 0, -3.0, 1) (raw `0x17cf2c..0x17cf7c`), as
    /// the retained attract capture shows at the intro cut.
    pub const REFEREE: [f32; 3] = [-0.9, 0.0, -3.0];
    /// The toss's spin, radians per update: `DAT_004b854c`, which the ball
    /// constants' initializer writes at `0x154020` as
    /// `(1 / 60) * 2pi * 0.5` (the config's frame rate `+0x28`, `0x40c90fdb`
    /// and `0x3f000000`), half a turn a second.
    pub const SPIN: f32 = (1.0_f32 / 60.0) * f32::from_bits(0x40c9_0fdb) * 0.5;
    /// The axis a degenerate random draw spins about: `0x4b83b0`, which
    /// the same initializer fills with (0, 1, 0, 0) at `0x153c00`.
    pub const SPIN_FALLBACK: [f32; 3] = [0.0, 1.0, 0.0];
    /// The jumpers' scripts (`FUN_0015eaa0`, raw `0x15edc4..0x15ee10`):
    /// the winner's `tipoff_jump_2` (`0x457a7b`), and the loser's
    /// `tipoff_jump_1` (`0x457a12`) or `tipoff_jump_3` (`0x457ae4`) as
    /// `r & 1` is 0 or 1 (the pair at `0x43f078`).
    pub const TIP_SCRIPTS: [u32; 3] = [0x457a7b, 0x457a12, 0x457ae4];
    /// The jumper's tick at the update of each script's jump (`a1 ef`,
    /// handler `FUN_00194d58`), whose channel step is the script's ninth:
    /// the script steps in the actor's update after his side's, the
    /// press's own update its first (step `tick + 1`), and a 3-update
    /// blend and a 5-update wait come first in all three (the third
    /// attract's jumpers, place and height, within 0.03 an update).
    pub const JUMP_TICK: u16 = 8;
    /// The script step the wait before the jump ends on (`8d ee s 05`
    /// after the 3-update blend).
    pub const WAIT_END: u16 = 8;
    /// `a1 ef`'s first operand (25.0, times fps / 60): the updates until
    /// the hand, posed at the clip frame of its second operand
    /// ([`JUMP_FRAMES`]), meets the ball. The jump aims it there
    /// (`0x19537c..0x1956a4`): the ball's place that many updates on
    /// (`FUN_001537d0`, its own path stepped ahead) less the hand's, over
    /// the updates, plus half the actor's gravity times them upward.
    pub const JUMP_UPDATES: f32 = 25.0;
    /// `a1 ef`'s second operand per script: the clip frame the hand is
    /// posed at for the aim (`FUN_0019bda8`; bones `0x13` and `0xf`, or
    /// their midpoint, by the pose's flags). The audit read these as
    /// heights; the jumpers rise 3.75 to 4.23 in the captured openings.
    pub const JUMP_FRAMES: [f32; 3] = [15.0, 10.0, 11.0];
    /// Each script's clip, which its first opcode blends to over three
    /// updates (`8e 03 00 00 00 00 r`): `tipoff_jump_2` 380,
    /// `tipoff_jump_1` 384, `tipoff_jump_3` 382. The jump's aim poses it
    /// at [`JUMP_FRAMES`].
    pub const JUMP_RECORDS: [u16; 3] = [380, 384, 382];
    /// The clip frame each script's wait before the jump reaches over its
    /// five updates (`8d ee s 05`); the jump's next wait then runs the clip
    /// from it to [`JUMP_FRAMES`] over the [`JUMP_UPDATES`] to the meet
    /// (`8d ee F 19`).
    pub const JUMP_START_FRAMES: [f32; 3] = [4.0, 3.0, 2.0];
    /// The updates each script holds him after he lands: `8c 2.0` plays
    /// the clip from the landing's frame (`8d ee F fe`: 25, 23, 24) to its
    /// last (35, 33, 35) at a frame each 2 updates, its locomotion barred
    /// (`91 2`).
    pub const PLAYOUT_UPDATES: [u16; 3] = [20, 20, 22];
    /// Each script's landing frame (`8d ee F fe`), where the play-out
    /// starts.
    pub const LAND_FRAMES: [f32; 3] = [25.0, 23.0, 24.0];
    /// Each clip's last frame, where the play-out stops.
    pub const LAST_FRAMES: [f32; 3] = [35.0, 33.0, 35.0];
    /// The script step its first blend (`8e 03`) is over.
    pub const BLEND_TICKS: u16 = 3;
    /// The script steps the clip's root moves the jumper on the floor
    /// (the blend's and the wait's, under `91 02 00 02 00`, before the
    /// jump's `91 02 10 01 00`).
    pub const ROOT_TICKS: u16 = 8;
    /// The clip frame a tip script shows after `t` channel steps: the
    /// blend's [`BLEND_TICKS`] on the first frame, the wait toward `start`
    /// ([`JUMP_START_FRAMES`]) by [`WAIT_END`], then toward `aim`
    /// ([`JUMP_FRAMES`]) over [`JUMP_UPDATES`].
    pub fn script_frame(start: f32, aim: f32, t: f32) -> f32 {
        let blend = f32::from(BLEND_TICKS);
        let jump = f32::from(WAIT_END);
        if t < blend {
            0.0
        } else if t < jump {
            start * (t - blend) / (jump - blend)
        } else {
            (start + (aim - start) * (t - jump) / JUMP_UPDATES).min(aim)
        }
    }
    /// The actor's gravity, units per update squared (the jump's
    /// `32.152233 / fpsÂ² Ã— 1.2596`, the ball's too).
    pub const JUMP_GRAVITY: f32 =
        f32::from_bits(0x4200_9be3) / (60.0 * 60.0) * -f32::from_bits(0xbfa1_3ba4);
    /// The tip: the winner holds the ball once either hand bone is within
    /// 1.25 of it (`0x15eec4`), the ball where the last update left it,
    /// and passes at once (`FUN_0014cb08`, `FUN_0015f930(actor, 0)`). The
    /// rewrite has no bones: its hand is the aimed one, the jumper's
    /// standing reach above his feet ([`crate::Ratings::reach`]), carried
    /// rigidly on the jump that brings it to the ball.
    pub const TIP_REACH: f32 = 1.25;
    /// The taker's bar from the ball after the tip (actor+0x1a8, `0x46` at
    /// `0x15efb8`).
    pub const TAKE_BAR: u16 = 70;

    /// `FUN_0014f6a0`, which every ball let go free runs (`FUN_0014c408`):
    /// the updates until a ball at height `y` rising `vy` an update falls
    /// to its resting height `radius` under gravity `g` an update²,
    /// `(vy + √(vy² + 2g(y − radius))) / g` rounded up; 0 when it never
    /// gets there.
    pub fn fall_updates(y: f32, vy: f32, radius: f32, g: f32) -> i32 {
        let d = vy * vy + (g + g) * (y - radius);
        if d < 0.0 {
            return 0;
        }
        let t = (vy + d.sqrt()) / g;
        let n = t as i32;
        if (n as f32) < t { n + 1 } else { n }
    }
    /// The person's timing window: a press of shoot with the toss above
    /// this share of its apex scores 1..20 by how near the apex
    /// (`FUN_0015eaa0`: `(y - 0.8 apex) / (0.2 apex) Ã— 20`, rounded, plus
    /// one).
    pub const TIMING_SHARE: f32 = 0.8;
}

/// The basket `team` shoots at: team 0 attacks +x (hoop 0), team 1 -x (hoop 1).
pub fn target_hoop(team: usize) -> usize {
    team.min(1)
}

/// The basket `team` defends.
pub fn defended_hoop(team: usize) -> usize {
    1 - team.min(1)
}

impl World {
    /// The catch row's tail still holds `i`, who has the ball: bit 9 after
    /// the catch, for [`timing::catch_hold`] updates, until a move of his
    /// replaces the row (the new script's `9b` replaces the state word:
    /// a computer's shot 4 updates into `catch_stand_3r`'s 16, the shot
    /// clock's violation 9 in; docs/TRACE.md "The pass captures' five
    /// checks").
    pub(crate) fn catch_holds(&self, i: usize) -> bool {
        self.ball.state == BallState::Held(i)
            && self
                .players
                .get(i)
                .is_some_and(|p| matches!(p.action, Action::None))
            && self
                .catch
                .is_some_and(|c| c.player == i && self.tick < c.until)
    }

    /// [`World::catch_holds`] as `i`'s own think reads it: the catch row's
    /// `9c 0x200` clears bit 9 in his channel's step, after his think, so
    /// his think sees it an update longer (the attract capture's receiver
    /// stands at 871 and dribbles only at 872).
    pub(crate) fn catch_holds_thinking(&self, i: usize) -> bool {
        self.ball.state == BallState::Held(i)
            && self
                .players
                .get(i)
                .is_some_and(|p| matches!(p.action, Action::None))
            && self
                .catch
                .is_some_and(|c| c.player == i && self.tick <= c.until)
    }

    /// Actor `i`'s state bits (actor+0xa4) as the simulation's actions show
    /// them: 2 a move's script playing its landing out
    /// ([`jump::Flight::recover`]), 3 a jump shot or a lay-up, 4 a pass's
    /// throw, 6 a swipe or the take after a counter (`FUN_0016e9a0`), 7 a
    /// dunk, 8 a rebound jump, 9 a pass's catch, 10 a trick, 11 posting up
    /// (`FUN_0016ea20`), 12 a block jump, 13 a lay-up, 14 hands on the rim
    /// (`FUN_0016ea50`), 15 an alley-oop's leap, 16 the counter stance, 17
    /// boxing out (`FUN_0016e970`), 18 boxed out (`FUN_0016e980`).
    pub fn actor_state_bits(&self, i: usize) -> u32 {
        let Some(p) = self.players.get(i) else {
            return 0;
        };
        let mut bits = 0;
        let scripted = jump::scripted(&p.action);
        let mut set = |bit: u32, on: bool| {
            if on {
                bits |= 1 << bit;
            }
        };
        set(
            3,
            matches!(
                p.action,
                Action::Shooting { .. }
                    | Action::Layup { .. }
                    | Action::Dunking { layup: true, .. }
            ),
        );
        // Bit 2: a move's script playing its landing out ([`jump::Flight::recover`]).
        set(2, scripted && p.flight.recover);
        set(4, matches!(p.action, Action::Passing { .. }));
        set(
            6,
            match p.action {
                Action::Stealing {
                    counter: false,
                    swipe: Some(s),
                    ..
                } => s.tick <= s.span(),
                Action::Stealing { counter: false, .. } => true,
                Action::Stealing {
                    stance: Some(s), ..
                } => s.take(),
                _ => false,
            },
        );
        set(7, p.dunk_bit());
        set(8, matches!(p.action, Action::ReboundJump { .. }));
        set(
            9,
            match self.ball.state {
                // A row parked for its own count sets it when its script
                // starts ([`touch::Catching::parked`]).
                BallState::Pass => {
                    self.ball.pass.is_some_and(|q| q.to == i)
                        && !self.catching.is_some_and(|c| c.player == i && c.parked)
                }
                _ => self.catch_holds(i),
            },
        );
        set(10, p.action.juking());
        set(11, p.posting);
        set(12, matches!(p.action, Action::Jumping { .. }));
        set(
            13,
            matches!(
                p.action,
                Action::Layup { .. } | Action::Dunking { layup: true, .. }
            ),
        );
        set(14, p.on_rim);
        set(15, p.leaping());
        set(
            16,
            matches!(p.action, Action::Stealing { counter: true, .. }),
        );
        set(17, p.boxing);
        set(18, p.boxed);
        bits
    }

    /// Actor `i`'s physical vector (actor+0x40) as his update leaves it,
    /// units an update (`FUN_00156f48` adds it to his place): his flight's
    /// on a shot's, dunk's, lay-up's, leap's or dive's script
    /// ([`jump::scripted`]); none on a trick's or a reaction's, whose `97`
    /// zeroes it while the clip's root carries him; else his locomotion's
    /// speed along his course (no rise on the floor).
    pub fn actor_motion(&self, i: usize) -> [f32; 3] {
        let Some(p) = self.players.get(i) else {
            return [0.0; 3];
        };
        if jump::scripted(&p.action) {
            return p.flight.velocity;
        }
        if matches!(
            p.action,
            Action::Trick { .. }
                | Action::Stumbling {
                    reaction: Some(_),
                    ..
                }
        ) {
            return [0.0; 3];
        }
        let [x, z] = p.velocity();
        [x * TICK_SECONDS, 0.0, z * TICK_SECONDS]
    }

    /// A checksum of the settled state, for net play: peers compare this
    /// after the same tick and re-sync a drifter (the roadmap's "state
    /// checksums"). FNV-1a, bit-exact, over everything the game can act on:
    /// the score, the possession, every player's placement and the ball's.
    pub fn checksum(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325;
        // The canonical snapshot includes the RNG, actions, meters, rules,
        // clocks and previous input, using fixed-width/varint encodings.
        // Hashing a subset allowed divergent games to report equal checksums.
        for byte in self.snapshot_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash
    }
    /// A game between `players` (each knows its team). The ball starts dead,
    /// and team 0 inbounds it from under its own basket.
    pub fn new(hoops: [Hoop; 2], players: Vec<Player>, rules: Rules, seed: u32) -> Self {
        let n = players.len();
        Self {
            tick: 0,
            hoops,
            players,
            ball: Ball::loose_at([0.0, ball::RADIUS, 0.0]),
            rules,
            score: rules.start_score(),
            stage_bounds: STAGE_BOUNDS,
            update_order: HIGHEST_FIRST,
            teams: [0, 1].map(|side| {
                let (pocketed, meter) = rules.meter_spot(side);
                TeamState {
                    trick_points: rules.spot_trick_points[side],
                    meter,
                    pocketed,
                    ..Default::default()
                }
            }),
            possession: 0,
            shot_clock: rules.shot_clock.unwrap_or(0.0),
            // The six walk to their restart spots (the computer's
            // `ai::inbound`); otherwise a second to the rewrite's inbound.
            phase: Phase::DeadBall {
                left: if n == 6 { tuning::RESTART_LIMIT } else { 1.0 },
                team: 0,
            },
            game_phase: game_phase::GamePhase::restarting(0),
            events: Vec::new(),
            give_and_go: None,
            fresh_take: false,
            recover_count: 0,
            dribble_armed: false,
            rims: [rim::Rim::default(); 2],
            rim_rigs: [rim::Rig::default(); 2],
            windup: None,
            pass_flight: 0,
            catch: None,
            pass_tail: None,
            contact_phase: false,
            turbo_releases: vec![[u64::MAX; 4]; n],
            rng: rng::Rng::new(seed),
            previous_inputs: vec![Input::default(); n],
            staged: None,
            gait: None,
            variety: gamebreaker::Variety::default(),
            sequence: None,
            combo: combo::Manager::default(),
            assist: None,
            pump_fake_watch: vec![false; n],
            pump_fake_left: 0,
            pump_fake_shot: 0,
            clock: shot_clock::ShotClock::default(),
            lesson: None,
            lesson_page: false,
            scenario: None,
            side_teams: [NO_TEAM; 2],
            opening_toss: OpeningToss::None,
            tip: Tip::default(),
            timed_dead_ball: false,
            scorer: None,
            celebrate_pending: false,
            libc: 1,
            replays: 1,
            contacts: contact::Contacts::default(),
            ai: ai::State::default(),
            meter_clock: street::MeterClock::Off,
            stats: stats::Stats::new(n),
            poses: pose::Bank::default(),
            last_trick: u8::MAX,
            catching: None,
            spot_run: receiver::SpotRun::default(),
            passout: None,
            advanced: None,
            held_anchor: None,
            turbo: [1.0; turbo::SLOTS],
            turbo_owner: vec![false; n],
            people: vec![true; n],
            control: control::Control::default(),
            gamebreaker_task: None,
            staged_start: None,
            crowd: crowd::Crowd::default(),
            camera_draws: Vec::new(),
            attract_cuts: false,
            attract_positioned: false,
            shot_cut: false,
            take_cut: false,
            shown_start: ShownStart::default(),
            pass_yaw: None,
            pass_from: None,
            snap_hold: Vec::new(),
        }
    }

    /// A game built on the session's generator, as the original builds its
    /// game object on the shared one (`FUN_002f3000`) on a court whose
    /// crowd has `spectators` seats: the construction's
    /// [`construction_draws`], then, for a points game (`FUN_0012e750`,
    /// which the factory uses for every game but the trick-point and
    /// Gamebreaker Wins ones, `config+0xe8` 1 and 6), `FUN_0012e798`'s pair
    /// into [`World::stage_bounds`]. Five of the construction's draws place
    /// the actors in the update order ([`order_draws`],
    /// [`World::update_order`]). The game runs on from that state;
    /// [`World::generator`] hands it back when the match is over, for the
    /// next.
    pub fn from_generator(
        hoops: [Hoop; 2],
        players: Vec<Player>,
        rules: Rules,
        generator: rng::Rng,
        spectators: u32,
    ) -> Self {
        let mut world = Self::new(hoops, players, rules, 0);
        world.rng = generator;
        let mut order = vec![0u8];
        let inserts = order_draws(spectators);
        for draw in 1..=construction_draws(spectators) {
            let r = world.rng.next_u32();
            if let Some(k) = inserts.iter().position(|&d| d == draw) {
                let at = (r % (k as u32 + 2)) as usize;
                order.insert(at, k as u8 + 1);
            }
        }
        world.update_order = order.try_into().unwrap_or(HIGHEST_FIRST);
        if matches!(rules.goal, Goal::Points(_)) {
            let early = world.rng.next_u32() % 6;
            let late = 15 + world.rng.next_u32() % 3;
            world.stage_bounds = [early, late];
        }
        world
    }

    /// The generator as the game has left it (the session's, which runs on
    /// from game to game: docs/TRACE.md "The session's generator").
    pub fn generator(&self) -> &rng::Rng {
        &self.rng
    }

    /// [`World::generator`], for the presentation's callers that keep a
    /// working copy (the camera's placements, `street-game`'s `view.rs`):
    /// they draw from it and hand it back.
    pub fn generator_mut(&mut self) -> &mut rng::Rng {
        &mut self.rng
    }

    /// One value of the shared generator (`FUN_003a16b8`) for the game's
    /// presentation: the court's effects and the crowd take theirs from it
    /// after each update's gameplay, as the original's do (docs/TRACE.md
    /// "The game's construction, draw by draw").
    pub fn shared_draw(&mut self) -> u32 {
        self.rng.next_u32()
    }

    /// One `rand()` of the C library's generator (`FUN_003b42a0`, the word
    /// [`World::libc`]) for the presentation: the litter's.
    pub fn libc_rand(&mut self) -> i32 {
        self.libc = self.libc.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.libc & 0x7fff_ffff) as i32
    }

    /// The player holding the ball.
    pub fn handler(&self) -> Option<usize> {
        match self.ball.state {
            BallState::Held(i) => Some(i),
            _ => None,
        }
    }

    pub fn team_of(&self, player: usize) -> usize {
        self.players[player].team
    }

    /// Where `hoop`'s rim is over the floor, (x, z).
    pub fn rim_spot(&self, hoop: usize) -> [f32; 2] {
        let r = self.hoops[hoop].rim;
        [r[0], r[2]]
    }

    /// True when a shot from `at` at `hoop` is from beyond the long-range arc
    /// (`FUN_0016c908`: `|z| >= 22.5` or distance `>= 23.75`).
    pub fn is_long_range(&self, at: [f32; 2], hoop: usize) -> bool {
        let rim = self.rim_spot(hoop);
        distance(at, rim) >= tuning::ARC_RADIUS || at[1].abs() >= tuning::ARC_CORNER
    }

    /// Advance one tick. `inputs[i]` drives `players[i]`; missing inputs
    /// count as no input.
    ///
    /// # Panics
    ///
    /// Without the disc's data installed ([`World::install`]): a match never
    /// plays on without the disc's animations, gait and staged plans, as a
    /// match on other rules would ([`pose::Bank`]).
    pub fn step(&mut self, inputs: &[Input]) {
        assert!(
            !self.poses.is_missing(),
            "a match can't play without the disc's animations (World::install)"
        );
        self.events.clear();
        self.crowd.calls.clear();
        self.camera_draws.clear();
        self.shot_cut = false;
        self.take_cut = false;
        // `FUN_00131560`, before the game's count moves on.
        self.combo_update();
        // The pad each side's one person plays, as the client gave it: the
        // pad's own last word for the next update ([`control`]).
        let pads = self.side_pads(inputs);
        // A staged gamebreaker's script poses its frame 0 two updates after
        // the press ([`World::staged_start`]).
        if let Some((sequence, wait)) = self.staged_start {
            if wait > 1 {
                self.staged_start = Some((sequence, wait - 1));
            } else {
                self.staged_start = None;
                self.begin_staged(sequence);
            }
        }
        if self.sequence.is_some() {
            // The game's update runs on through a staged gamebreaker: its
            // hand-off gives the pad to the computer holder the update
            // after a staged catch (`FUN_0013d868`; the staged pass is no
            // row's callback 38 and its catch no take, so nothing else
            // moves it: the School's Level 2 capture).
            let mut held: Vec<Input> = (0..self.players.len())
                .map(|i| inputs.get(i).copied().unwrap_or_default())
                .collect();
            self.game_hand_off(&mut held);
            self.step_staged();
            self.step_gamebreaker_task();
            // Buttons held through the sequence don't count as presses
            // when it ends. (A computer marker counts as no buttons.)
            for (i, previous) in self.previous_inputs.iter_mut().enumerate() {
                let input = inputs.get(i).copied().unwrap_or_default();
                *previous = if input.is_computer() {
                    Input::default()
                } else {
                    input
                };
            }
            self.remember_pads(pads);
            self.tick += 1;
            return;
        }
        self.sync_game_phase();
        // vt+0xbc as the game's update reads it: won by an earlier
        // update's basket (the hoop posts a basket after that update).
        let won = matches!(self.phase, Phase::Over { .. });
        // Which sides a person plays (game+0x9a), for the tip-off.
        let mut people = [false; 2];
        for (i, p) in self.players.iter().enumerate() {
            if !inputs.get(i).is_some_and(Input::is_computer) {
                people[p.team.min(1)] = true;
            }
        }
        // Who holds a controller, for the turbo bars ([`turbo`]).
        self.set_people(inputs);
        let n = self.players.len();
        let mut inputs: Vec<Input> = (0..n)
            .map(|i| inputs.get(i).copied().unwrap_or_default())
            .collect();
        // The action tap's pass messages (a person's switch), then the
        // game's update's hand-off to the holder and the team's update's
        // end of a give 'n go off the ball ([`control`]).
        self.action_tap(&mut inputs);
        self.game_hand_off(&mut inputs);
        self.hold_without_ball();
        let holder_before = self.handler();
        // A pass's receiver keeps his stick from the press, and a person's
        // runs on his AI's frame while he is one ([`World::pad_off`]).
        self.freeze_receiver();
        let off: Vec<bool> = (0..n).map(|i| self.pad_off(i)).collect();
        // The game's distance table (`FUN_0013fbc8`) is the AI's too: its
        // frame reads this update's places (the third attract match's
        // playbook at update 731 finds the holder's defender within 8 as
        // he stood then, `FUN_0017fd90`).
        self.control.tables = Some(control::Tables {
            places: self.floor_positions(),
            ball: self.ball.position,
        });
        // The AI's frame up to the players' ([`ai`]); each computer
        // player's own runs at the start of his actor's update below.
        let frame = self.ai_begin(&inputs, &off);
        // The launch's update has run the actors frozen already.
        let mut frozen = false;
        // The opening toss: until the referee lets go, the players stand
        // frozen at their spots (`FUN_00140880` clears `actor+0x298` only
        // once the ball is in state 7) and no button counts.
        if self.phase == Phase::Live
            && let OpeningToss::Waiting(left) = self.opening_toss
        {
            let order = self.actor_order();
            self.ai_players(frame.as_ref(), &mut inputs, &order);
            for (i, previous) in self.previous_inputs.iter_mut().enumerate() {
                *previous = inputs.get(i).copied().unwrap_or_default();
            }
            self.remember_pads(pads);
            // The actors update frozen (`actor+0x298`): the face counts
            // (`FUN_00159240`) and the stand plays on his channel.
            for &i in &order {
                self.idle_face(i);
                self.stand_tick(i);
            }
            if left == toss::WAIT_UPDATES + 1 {
                self.tip_stands();
                // The placement starts each stand on his channel before
                // the channel's step, so its first step comes in this
                // update (the log's blend counter is 1 the update after;
                // a step later, every stand's clock ran a frame behind).
                for &i in &order {
                    self.stand_tick(i);
                }
            }
            frozen = true;
            if left > 1 {
                self.opening_toss = OpeningToss::Waiting(left - 1);
                self.tick += 1;
                return;
            }
            self.launch_opening_toss();
        }
        if let Phase::DeadBall { left, team } = &mut self.phase {
            *left -= TICK_SECONDS;
            let (left, team) = (*left, *team);
            // The six's restart ends in the game's update
            // ([`World::step_game_phase`]); past the rewrite's limit, or
            // without the six, the rewrite inbounds.
            if left <= 0.0 {
                self.inbound(team);
            }
        }
        let restarting = self.restarting();
        // The game's distance table (`FUN_0013fbc8`) is built before the
        // actors update: a release times a led pass on these places (and the
        // next update's action tap switches on them).
        let start = self.floor_positions();
        self.control.tables = Some(control::Tables {
            places: start.clone(),
            ball: self.ball.position,
        });
        // Where the held ball lies against its holder as the actors begin
        // (what a blend starting in his update stores, [`held`]).
        let held_before = self.held_offset();
        let words_before: Vec<i32> = self
            .players
            .iter()
            .map(|p| timing::facing_word(p.heading))
            .collect();
        // The actors update in the match's order ([`World::update_order`]):
        // what one reads of another in his update (a shot let go, a lob's
        // leaper, a spot pass's receiver) is that update's state for one
        // earlier in it and the last update's for one later.
        let order = self.actor_order();
        for (k, &i) in order.iter().enumerate() {
            self.shown_start.6 = Some(i);
            let shown = self.shown_local(i).map(|h| (self.tick, h));
            if self.shown_start.0.len() < self.players.len() {
                self.shown_start.0.resize(self.players.len(), None);
            }
            self.shown_start.0[i] = shown;
            // The clip a scripted channel showed (+0x54, +0x64), out of its
            // blend: what a stand started after the script ends this update
            // blends from ([`World::start_stand`]).
            let clip = self
                .channel(i)
                .filter(|c| !c.gait && self.players[i].stand.is_none() && c.shown.blend.is_none())
                .and_then(|c| c.shown.record.map(|r| (self.tick, r, c.shown.frame)));
            if self.shown_start.1.len() < self.players.len() {
                self.shown_start.1.resize(self.players.len(), None);
            }
            self.shown_start.1[i] = clip;
            // A pass pressed earlier in this update freezes its receiver's
            // stick before his own update.
            self.freeze_receiver();
            // His AI's frame (`FUN_001587d8`'s `FUN_0013a970`), on the
            // others as their updates left them.
            if let Some(input) = frame.as_ref().and_then(|f| self.ai_player(f, i)) {
                inputs[i] = input;
            }
            let input = self.frozen_input(i, inputs.get(i).copied().unwrap_or_default());
            // A person's presses are his pad's own ([`World::pad_before`]),
            // unless his AI's frame drives him.
            let before = if off[i] {
                self.previous_inputs[i]
            } else {
                self.pad_before(i)
            };
            let pressed = input.pressed_since(&before);
            self.passer_faces_receiver(i, &start);
            if self.windup.is_some_and(|w| w.from == i) {
                // The passer's animation: the ball leaves his hands at
                // the pass script's callback 38.
                self.step_windup(&start);
            }
            if self.opening_toss == OpeningToss::Flight {
                self.tip_off(i, pressed, people);
            }
            // A person's dive is a turbo tapped again (the controller's
            // word, kept every update).
            let released = before.buttons & !input.buttons;
            let tapped = !input.is_computer() && self.dive_tap(i, pressed, released);
            let pressed = if tapped {
                pressed | button::DIVE
            } else {
                pressed
            };
            // The turbo bar's owner and its update (`FUN_001587d8`,
            // `0x1588f0..0x1589d0`), before his side's update reads it.
            self.update_turbo_owner(i);
            self.hold_turbo(i, &input);
            // The person's pad off the ball: the give 'n go's call or its
            // end (`FUN_001587d8`).
            let calls = if self.people[i] && !off[i] && self.ball.state != BallState::Held(i) {
                self.off_ball_call(i, &input, &before)
            } else {
                Vec::new()
            };
            if let Some(f) = frame.as_ref() {
                for &call in &calls {
                    self.call_for_ball(i, call, f);
                }
            }
            let calls = !calls.is_empty();
            // The Dive lesson takes the dive from the computer's pads while
            // the ball is loose (`0x157188..0x1571f4`).
            let pressed = if self.lesson == Some(16)
                && !self.people[i]
                && self.native_ball_state() == game_phase::ball::LOOSE
            {
                pressed & !button::DIVE
            } else {
                pressed
            };
            // `FUN_00156f48` counts the fumble's wait down before the
            // dispatch (`0x157168`).
            self.players[i].fumble_timer = self.players[i].fumble_timer.saturating_sub(1);
            let press_input = input;
            let mut late_pass = None;
            if self.phase == Phase::Live && self.fumble_tick(i) {
                // The fumble ends his update (`0x15a3ec`).
            } else if self.phase == Phase::Live {
                // `bbpass_1` on the upper body: its tick, then nothing the
                // buttons start while it plays ([`advanced`]).
                self.advanced_tick(i);
                if !self.advanced.is_some_and(|a| a.player == i && !a.finishing) {
                    late_pass = self.buttons(i, &input, pressed, &before, calls, &start);
                }
            } else if restarting
                && pressed & button::PASS != 0
                && self.ball.state == BallState::Held(i)
                && self.players[i].free()
            {
                // The inbound pass ("throw inbound" presses only pass;
                // nobody else presses anything in phase 6).
                self.pass_button(i, &input, false, &start);
            }
            if self.sequence.is_some() {
                self.count_down_bars(i);
                self.ai_players(frame.as_ref(), &mut inputs, &order[k + 1..]);
                for (j, previous) in self.previous_inputs.iter_mut().enumerate() {
                    let input = inputs.get(j).copied().unwrap_or_default();
                    *previous = if input.is_computer() {
                        Input::default()
                    } else {
                        input
                    };
                }
                self.remember_pads(pads);
                self.step_staged();
                self.step_gamebreaker_task();
                self.tick += 1;
                return;
            }
            let held = self.ball.state == BallState::Held(i);
            // `FUN_0016d888` for a block jumper: his hands as the last
            // update posed them (the model is posed after the actor's
            // tests) against the ball the last ball update left.
            self.block_test(i);
            // The receiver's run to the pass: the court's edges and the
            // spot run's stop ([`receiver`]); then his parked catch row
            // starts before his tests ([`touch::Catching`]); its channel
            // steps after them.
            // Waiting in `breathe_1` since an earlier update (the update it
            // starts still runs his stand path).
            let waiting = self.spot_run.waiting == Some(i);
            let started_at_once = self.receiver_run(i);
            // A running catch (its row on channel 2) leaves channel 0 on his
            // run, cycling at its rate, and his velocity as it was
            // (`0x15aacc`, a2 = 2): the walk under the row's lock changes
            // neither, from the update it starts through bit 9's hold after
            // the catch (the row's play-out on channel 2: the PS2's receiver
            // ran on at 139 to his bit 9's end, his pad's heading turning
            // meanwhile).
            let running = |w: &World| {
                let caught = w
                    .catch
                    .is_some_and(|c| c.player == i && c.running && w.tick <= c.until);
                (caught || w.catch_row_playing(i).is_some_and(|c| c.lower.is_some())).then(|| {
                    let p = &w.players[i];
                    (
                        p.gait,
                        p.gait_channel,
                        p.speed,
                        p.course,
                        p.wanted,
                        p.heading,
                    )
                })
            };
            let run_kept = running(self);
            let caught_started = self.catching_start(i, &input) || started_at_once;
            let run_kept = run_kept.or_else(|| running(self));
            // A receiver on a standing catch row (0x4000) stands for it:
            // the row's script, started at the release (`FUN_001611d8`),
            // holds him through the flight whatever his behaviour asks. With
            // the disc's animations every row's script takes him from his
            // stick from the update it starts in ([`touch::Catching::holds`];
            // while it is parked his behaviour still moves him).
            let standing = self.ball.state == BallState::Pass
                && self.ball.pass.is_some_and(|p| {
                    p.to == i
                        && if self.poses.get().is_some() {
                            self.catch_row_playing(i).is_some()
                        } else {
                            timing::CATCH_ROWS
                                .get(usize::from(p.catch))
                                .is_some_and(|r| r.flags & 0x4000 != 0)
                        }
                });
            let steered = self.receiver_stick(i);
            // The pad's own buttons, turbo as it is now.
            let pad_buttons = input.buttons;
            let input = match steered {
                // His run is the one the pass start gave him (`FUN_0016c970`
                // ran his locomotion then): his own update runs none, so its
                // speed, turbo and all, carries on whatever his pad's turbo
                // does now (the third attract match's receiver lets go of
                // turbo at update 1088 and keeps his 0.330 an update).
                Some(stick) => {
                    let turbo = self.players[i].gait == Gait::Turbo;
                    let buttons = if turbo {
                        input.buttons | button::R1
                    } else {
                        input.buttons & !button::TURBOS
                    };
                    Input {
                        stick,
                        word: self.steer_word(i),
                        buttons,
                        ..input
                    }
                }
                None => input,
            };
            let standing = standing || self.receiver_holds(i) || self.caught_row_holds(i);
            // `FUN_001587d8` (`0x158a64..0x158b20`): in a restart a man still
            // in a move's landing (state bit 2) reads no stick strength,
            // for up to fps × 4 of such updates on the one shared count
            // (`0x3d7080`, cleared outside a restart), then the bit goes:
            // the third attract match's dunker, his landing over at update
            // 432, runs his stand path there and walks from 433.
            let stick_run_strength =
                if press_input.is_computer() && press_input.buttons & button::PASS != 0 {
                    Input {
                        stick: self.ai.pad_stick(i).unwrap_or(input.stick),
                        ..input
                    }
                    .strength()
                } else {
                    input.strength()
                };
            let standing = self.recover_hold(i) || standing;
            let input = if standing {
                Input {
                    stick: [0, 0],
                    ..input
                }
            } else {
                input
            };
            // A computer's pass button points the stick at its receiver
            // ([`ai`]'s pad, for the sim's pick by the stick); his
            // locomotion reads his pad's own stick (the pass node's `stop`
            // leaves it at rest, its press and the windup's alike).
            let input = if press_input.is_computer() && press_input.buttons & button::PASS != 0 {
                Input {
                    stick: self.ai.pad_stick(i).unwrap_or(input.stick),
                    ..input
                }
            } else {
                input
            };
            // His side's update (`FUN_0015a060`, `FUN_0015da28`): its first
            // test, a celebration due in the restart; the post moves; the
            // locomotion (`FUN_00163d40`: the guard's mode, the gait record,
            // the stand path), whose draws come before the tail's.
            self.celebrate_due(i);
            // The tail reads the model as the last update posed it (the pose
            // step runs after it): the gait's record as it was before this
            // update's locomotion.
            let tail_pose = self.tail_pose(i);
            // Any move's script but the stands' and the gait's replaces
            // the state word (`9b`), and none of them posts up (bit 11).
            if !matches!(self.players[i].action, Action::None) {
                self.players[i].posting = false;
            }
            // The defence's update keeps a post defender round the posting
            // holder; the offence's lets a man off the ball post for it
            // ([`backdown`]).
            if self.players[i].team != self.possession {
                self.post_slide(i, &start);
            }
            self.post_call_release(i, &input);
            self.pick_stance_release(i, &input);
            self.players[i].restart_walk = self.game_phase.phase == game_phase::phase::RESTART;
            // A computer's pad points its stick at the receiver on a pass
            // press only so the sim's pick finds him ([`crate::ai`]); its
            // locomotion reads the pad's own stick, which the original's
            // pass node lets go (strength 0, actor+0x90): the stand path
            // stops a walking passer in the press's update and the pass
            // row then blends from that stand's first pose (the third
            // attract match's passer at update 874, records 673/672).
            let input = match self.ai.pad_stick(i) {
                Some(stick) if input.is_computer() && pressed & button::PASS != 0 => Input {
                    stick,
                    word: None,
                    ..input
                },
                _ => input,
            };
            // `FUN_00163d40`: a guard's mode and the gait record, before
            // the walk sets the speed from it.
            // A move still running finds no mode here; the locomotion its
            // callback 1 runs at its end works the mode out then.
            // A jump shot's tail hands the locomotion back here, before it
            // runs ([`Player::shot_tail_over`]).
            // The record it starts blends from the shot's clip as the last
            // update left it (`+0x50`), its heading matched on that pose.
            let tail_shown = matches!(self.players[i].action, Action::Shooting { .. })
                .then(|| self.script_shown_on(i, true))
                .flatten();
            let tail_over = self.players[i].shot_tail_over(&input);
            let tail_shown = tail_shown
                .filter(|_| tail_over)
                .or_else(|| self.swipe_hand_over(i, &input).flatten());
            let stance_busy = self.players[i].action != Action::None;
            let stance = self.guard_stance(i, &input, &start);
            // A holder who picked up his dribble does not move: his stick
            // only turns him on the stand path.
            let mut walk = if self.held_still(i) {
                Input {
                    stick: [0, 0],
                    ..input
                }
            } else {
                input
            };
            let mut stand_input = input;
            // The velocity the stop takes away: the stand path sets none,
            // so a stand that starts on it coasts on it ([`stand`]).
            let carried = {
                let v = self.players[i].velocity();
                [v[0] / 60.0, v[1] / 60.0]
            };
            // The receiver's own update steers him while the pass is his
            // (`0x15a4a8..0x15ab50`): his record is kept, no selection draws
            // (the attract capture's receiver at updates 873 and 874).
            // Channel 0 locked under a running catch's row (its flag 2,
            // `0x15b084`): no locomotion at all.
            if steered.is_none() && run_kept.is_none() {
                if let Some(deflected) =
                    self.select_gait_edge(i, &walk, held, stance, false, tail_shown)
                {
                    walk = deflected;
                    stand_input = deflected;
                }
            } else if steered.is_some() && run_kept.is_none() && self.ball.state == BallState::Pass
            {
                // Once the ball is in the air his locomotion runs its
                // record's selection alone (its first argument 1): the run
                // stays the pass start's (the third attract match's
                // receiver draws it from update 1090, his speed kept).
                self.select_gait_with(i, &input, held, stance, false, None);
                // That run writes the speed the stick and the pad's turbo
                // ask for (actor+0x32c), which the clip's rate (+0x68) is
                // taken from, but not his velocity (the third attract
                // match's receiver, turbo let go at 1088: his run's rate
                // 0.7752 -> 0.6659 at 1090, his 0.330 an update kept).
                let mut ran = self.players[i].clone();
                let pad = Input {
                    buttons: pad_buttons,
                    ..input
                };
                ran.walk(&pad, 1.0, held, stance);
                self.players[i].gait_channel.rate_speed = Some(ran.speed);
            }
            // The receiver waiting in `breathe_1` draws no stand: the pass's
            // receiver keeps the stick the pass start gave him (the pad
            // builder `FUN_001587d8` leaves it, `0x158adc..0x158af8`), so the
            // stand path's picks pass him by (the third attract match's
            // inbound receiver from update 534: one offence draw an update,
            // not two). Nor does one the pass's run steers: his
            // locomotion ran in the passer's update
            // ([`World::spot_at_press`]; the third attract match's receiver
            // at update 950 runs none of his own).
            if run_kept.is_none() && !waiting && steered.is_none() {
                self.stand_path(i, &stand_input, &start);
            }
            // `0x15b544..0x15b5bc`: starting `post_call_for_ball_2` comes after
            // locomotion (`0x15b084`), so `stand_path` still runs on the press
            // update before the post call locks the channel.
            self.post_call_start(i, &press_input);
            // A free holder's pass goes in after his locomotion
            // (`FUN_0015a060` calls `FUN_0015f930` at `0x15b9c0`, after its
            // `FUN_00163d40`): the stand or walk his stick asked for draws
            // first and the pass row replaces it.
            if let Some(LatePress::Shoot) = late_pass {
                self.shoot_button(i, &press_input);
            }
            if let Some(LatePress::Jump(turbos)) = late_pass {
                self.jump_press(i, turbos);
            }
            if let Some(LatePress::Trick(turbos)) = late_pass {
                self.juke_press(i, &press_input, turbos);
            }
            if let Some(LatePress::Swipe) = late_pass {
                self.swipe_press(i);
            }
            if let Some(LatePress::Pick) = late_pass {
                // `FUN_00163d40` (`0x167d34..0x167d38`) ran before
                // `0x15b6c0` (`pick_press`), updating `wanted` (+0xb0) and
                // `course` (+0xb4) from the moving stick before the pick
                // reaction skips `Player::walk`.
                if walk.moves() && !self.backdown_holds(i) && !self.pick_busy(i) {
                    let course = walk.heading();
                    self.players[i].course = course;
                    self.players[i].wanted = match stance {
                        Some(s) => restart::heading_radians(s.toward),
                        None => course,
                    };
                }
                self.pick_press(i);
            }
            self.pick_stance_hold(i, &press_input);
            if let Some(LatePress::Pass(aimed)) = late_pass {
                // `FUN_0015f930` (`0x15faf0..0x15fbe4`): a passer still
                // moving (actor+0x40; zeroed first on the floor with the
                // stick's last strength, +0x90, under 16) and his channel
                // free runs the locomotion with its first argument 1, the
                // gait record's selection alone.
                // `+0x90` is this update's stick strength (the computer's
                // pad: zero once his pass behaviour stopped him, all 25 of
                // the third attract match's passes).
                let pad = if press_input.is_computer() {
                    Input {
                        stick: self.ai.pad_stick(i).unwrap_or(press_input.stick),
                        ..press_input
                    }
                } else {
                    press_input
                };
                let strength = crate::timing::stick_strength(self, i, &pad);
                let moving = carried != [0.0; 2]
                    && (self.players[i].height > 0.0 || strength >= crate::input::MOVES);
                if moving && !self.caught_row_holds(i) {
                    self.select_gait_with(i, &walk, held, stance, true, None);
                }
                // A stand the stand path just started ran its script at
                // once (`FUN_0019c2f8`), its blend's first step posed, and
                // the pass row's blend holds that (the third attract
                // match's passer at update 874: 1/6 of the way to record
                // 673 from what he showed).
                // Its heading match turns the facing (the third attract
                // match's passer at update 949: 249 -> 275); the pass start
                // reads the pelvis off the model as the last update posed it
                // (`FUN_00154230` at `0x16010c`), before that turn.
                if !frozen && self.players[i].stand.is_some_and(|s| s.run.tick < 0) {
                    let pelvis = self
                        .actor_pose(i)
                        .map(|pose| trick::pelvis_word(&pose) as i16);
                    let posed = timing::facing_word(self.players[i].heading);
                    if let Some(h) = self.stand_first_output(i) {
                        self.shown_start.2 = Some((self.tick, i, h, pelvis, posed));
                        let now = timing::facing_word(self.players[i].heading);
                        if now != posed {
                            self.shown_start.7 = Some((self.tick, i, posed, now));
                        }
                    }
                }
                let trick = self
                    .shown_start
                    .5
                    .take()
                    .filter(|&(tick, t, ..)| tick == self.tick && t == i);
                if !trick.is_some_and(|(_, t, to, defender, point)| {
                    self.computer_trick_pass(t, to, defender, point)
                }) {
                    self.pass_button(i, &press_input, aimed, &start);
                }
            }
            let p = &mut self.players[i];
            if let Some(s) = p.stand.as_mut()
                && s.run.tick < 0
                && s.script != stand::SWITCH
            {
                // A stand starting takes the velocity over from the walk
                // (the hand switch's locomotion runs on: its `91` has 0x10).
                s.coast = carried;
                p.speed = 0.0;
            }
            // The tail's catches, pickups and knocks off the body, on his
            // bones as his channel showed them at his place before he
            // moves, against the ball the last ball update left ([`touch`]);
            // a diver's catch first, which ends his tests when it meets the
            // ball (`FUN_0015c598`, [`dive`]).
            if !self.dive_catch(i) {
                self.touch_ball_posed(i, tail_pose);
            }
            if !caught_started {
                self.catching_tick(i);
            }
            self.caught_root(i);
            // A passout row's last wait out: its `83 01` runs the
            // locomotion in this channel step (the third attract match's
            // Back 2 Papa at update 821 draws its holder's stand), from the
            // clip it left.
            let tossing = self
                .passout
                .is_some_and(|po| po.passer == i && po.tossed && po.tail == Some(0))
                && matches!(self.players[i].action, Action::Passing { .. });
            let toss_shown = tossing.then(|| self.script_shown_on(i, true)).flatten();
            // The row's tail: callback 7 before its callback 1 (`83 07;
            // 83 01`, the passout rows' `S45612B`).
            let toss_faces = match self.players[i].action {
                Action::Passing { row, .. } if tossing => held::PASS_STEPS
                    .get(usize::from(row))
                    .is_some_and(|steps| steps.contains(&trick::Step::Call(7))),
                _ => false,
            };
            self.passout_tick(i);
            let called_passout = tossing && self.players[i].action == Action::None;
            // The face's count after his side's update (`0x157270`), before
            // the channel's step whose callbacks set faces: the block aim's
            // face for the airtime runs out the update after the landing
            // (the third attract match's rebounder at update 1043).
            if !frozen {
                self.idle_face(i);
            }
            // A rebound jump's callback 36 at its script's jump tick; a
            // block jump's callback 35 at its own.
            self.rebound_jump_tick(i);
            self.block_jump_tick(i);
            // A trick's or a reaction's script moves him ([`trick`]).
            let trick = match self.players[i].action {
                Action::Trick { id, .. } => Some(id.script),
                _ => None,
            };
            // Actor+0xa0 (`FUN_001587d8`, `0x1589d0..0x1589e8`): the stick's
            // run from `actor+0x90`, for the next update's stand path. A
            // standing catch (`0x15ab08`) and a restart recovery hold
            // (`0x158a64`) clear `+0x90`, while a running catch (`run_kept`,
            // `0x15aabc..0x15aae0`) leaves `+0x90` intact.
            let p = &mut self.players[i];
            let run_strength = if run_kept.is_some() {
                stick_run_strength
            } else {
                input.strength()
            };
            p.stick_run = if run_strength >= 16 {
                p.stick_run.saturating_add(1)
            } else {
                0
            };
            let input = walk;
            // A backdown move holds his walk until it ends (its `91`'s 0x2:
            // the locomotion is not called, `0x15b084`), as does the post
            // defence's hold. In `FUN_00163d40`, a guarding defender's
            // `wanted` (`actor+0xb0`) is updated to `pair_word(i,
            // nearest_opponent)` at `0x167848..0x16785c` *before*
            // `holds_post` (`0x167d10`) redirects to the still path.
            let post_held = !self.backdown_holds(i)
                && input.moves()
                && self.holds_post(i, backdown::stick_word(&input));
            if post_held
                && stance.is_some()
                && self.players[i].action == Action::None
                && let Some(o) = self.nearest_opponent(i)
            {
                let to = self.pair_word(i, o, &start);
                self.players[i].wanted = restart::heading_radians(to);
            }
            let box_held = !self.backdown_holds(i)
                && !post_held
                && input.moves()
                && self.holds_box_out(i, backdown::stick_word(&input));
            let moved = if self.backdown_holds(i) || post_held || box_held {
                Input {
                    stick: [0, 0],
                    ..input
                }
            } else {
                input
            };
            let ended = self.trick_tick(i, &input, held);
            let trick_shown = self
                .shown_start
                .3
                .take()
                .filter(|(tick, k, _)| *tick == self.tick && *k == i)
                .map(|(_, _, s)| s);
            // A reaction ending here on callback 1 runs the locomotion in
            // this channel step (the third attract match's knocked man gets
            // up into his walk at update 482), from the model it left.
            let reaction_shown = self.reaction_shown(i);
            let called_reaction = self.reaction_tick(i);
            let reaction_shown = reaction_shown.filter(|_| called_reaction);
            // The stand's channel as the last update left it, for a record
            // its callback 1 starts.
            let stand_shown = self.players[i].stand.and_then(|s| {
                let poses = self.poses.get()?;
                let shown = s.run.shown();
                let record = shown.record?;
                Some(ScriptShown {
                    pose: self.actor_pose(i)?,
                    held: s.local(poses)?,
                    from: (record, shown.frame),
                })
            });
            let stand_was_switch = self.players[i]
                .stand
                .is_some_and(|s| s.script == stand::SWITCH);
            let called_stand = !frozen && self.stand_tick_turning(i, true);
            self.counter_tick(i);
            self.scoop_tick(i);
            let facing = self.players[i].heading;
            self.catching_coast(i);
            // The swipe's test (`FUN_0015da28` after its presses, while bit
            // 6 is set): in his side's update, before his channel steps and
            // he moves, on the clock, place and speed the last update left;
            // then the channel's step (its play-out hands locomotion back above
            // before `select_gait_edge` and `touch_ball_posed`).
            self.swipe_due(i);
            self.swipe_tick(i);
            let rebound = match self.players[i].action {
                Action::ReboundJump { script, .. } => Some(script),
                _ => None,
            };
            self.tip_root(i);
            let facing_before = self.players[i].heading;
            let gait_before = {
                let c = &self.players[i].gait_channel;
                (c.row, c.phase, c.blend_counter, c.moving)
            };
            let placed = self.players[i].position;
            // A tip jump's script ending this update calls the locomotion
            // (callback 1) on the model it left.
            let tip_shown = if matches!(self.players[i].action, Action::TipJump { .. }) {
                self.tip_shown(i)
            } else {
                None
            };
            // A block jump's script ending this update hands him back the
            // same way (`83 07; 83 01`), from its clip.
            let block_shown = if matches!(
                self.players[i].action,
                Action::Jumping { block: Some(_), .. }
            ) {
                self.block_shown(i)
            } else {
                None
            };
            // A reaction ending on callback 1 this update runs his
            // locomotion in the channel step (below): the actor's own
            // locomotion has already passed him by in the reaction (the
            // third attract match's knocked blocker running out at 482).
            // So does a trick's (its `83 01`).
            let stepped = if called_reaction || trick_shown.is_some() {
                None
            } else {
                self.players[i].step(&moved, held, stance)
            };
            if let Some((gait, mut channel, speed, course, wanted, heading)) = run_kept {
                let frames = self
                    .poses
                    .get()
                    .and_then(|poses| poses.frames(channel.row))
                    .map_or(f32::MAX, |n| n.max(1) as f32);
                channel.phase = (channel.phase + channel.frame_step).rem_euclid(frames);
                channel.integer = channel.phase as i32;
                let p = &mut self.players[i];
                p.gait = gait;
                p.gait_channel = channel;
                p.speed = speed;
                p.course = course;
                p.wanted = wanted;
                p.heading = heading;
                // His walk moves him nowhere: under the row he coasted
                // ([`World::catching_coast`]); after the catch, through the
                // row's play-out, he coasts on the velocity he kept
                // (`FUN_00156f48`'s position += velocity).
                p.position = placed;
                if self.catch_row_playing(i).is_none() {
                    let p = &mut self.players[i];
                    let v = p.velocity_step();
                    let from = p.position;
                    p.position[0] = math::vu_add(p.position[0], v[0]);
                    p.position[1] = math::vu_add(p.position[1], v[1]);
                    p.clamp_to_court();
                    p.moved = Some([from, v, p.position]);
                }
            }
            match stepped {
                Some(player::Moment::Release(hoop)) => self.release_shot(i, hoop),
                Some(player::Moment::Slam(hoop)) => self.slam(i, hoop),
                Some(player::Moment::Swipe(_)) => self.swipe(i),
                Some(player::Moment::LayupRelease(hoop)) => self.release_layup(i, hoop),
                None => {}
            }
            if !frozen && self.players[i].heading != facing_before {
                self.stand_replant(i);
            }
            // A stand handing the channel to a record on callback 1: the
            // record's blend starts in this channel step, no clip root.
            if !frozen && !called_stand {
                self.gait_root(i, gait_before, facing_before);
            }
            self.contain(i);
            // A block jumper's play-out after his landing (`91 2`,
            // [`block::Script::out`]): the stick moves him no more, but
            // holding the ball it still sets his wanted facing
            // (`0x15abb4`: +0xb0 = the stick's word +0x88 while it is
            // pushed and he holds the ball) and he turns to it (the third
            // attract match's rebounder faces his walk from update 1044:
            // 388, 402, 408). The defence's update runs no locomotion under
            // `91 2` (`0x15dd84..0x15de58`, but for a post), so a blocker
            // keeps his facing (a5 at 1221 stays 509).
            // Not on the play-out's first update: its `8c` starts in the
            // channel step after this update's locomotion (the wanted
            // facing still the jump's at 1043, the counter 1 there).
            if let Action::Jumping { block: Some(j), .. } = self.players[i].action
                && held
                && j.playing_out()
                && (block::Jump {
                    tick: j.tick.wrapping_sub(1),
                    ..j
                })
                .playing_out()
            {
                let mut ran = self.players[i].clone();
                ran.walk(&walk, 1.0, held, stance);
                let p = &mut self.players[i];
                p.wanted = ran.wanted;
                p.turn_to_wanted(held);
            }
            if let Some(script) = rebound
                && self.players[i].action == Action::None
            {
                self.rebound_landed(i, script, &start);
            }
            self.catching_turn(i, facing);
            // `FUN_0015da28`'s catch for a rebound jumper (`FUN_0016ed18`).
            self.rebound_catch(i);
            let channel = &mut self.players[i].gait_channel;
            if !channel.moving || channel.family == 0 {
                channel.record = None;
            }
            self.follow_hand(i, trick.zip(ended));
            self.check_pump_fake(i, &input);
            // A shot's, dunk's or lay-up's flight on its script ([`jump`]),
            // after the release and the fadeaway's switch, then the court's
            // bound again.
            let before = self.players[i].position;
            // Callback 1 at the script's end this update runs his
            // locomotion in the channel's step (`FUN_001722c0`): the
            // record's selection and the stand path on this update's stick.
            let (called, faced) = {
                let f = self.players[i].flight;
                self.move_steps(i, f.landing)
                    .filter(|m| !(m.script == f.script && m.updates == f.updates))
                    .map_or((false, false), |m| (m.ran.locomotion, m.ran.face))
            };
            // The model as the script left it, for the new record's start
            // (its row, its blend's held pose, the heading match).
            let called_tip = tip_shown.is_some() && self.players[i].action == Action::None;
            let called_block = block_shown.is_some() && self.players[i].action == Action::None;
            // A trick's script ends on callback 1 too (`83 01`): channel 0
            // shows its clip, so no gait record still plays (the third
            // attract match's holder at update 725 draws his record anew).
            let called_trick = trick_shown.is_some() && self.players[i].action == Action::None;
            if called_trick {
                self.players[i].gait_channel.record = None;
            }
            let shown = if called {
                self.script_shown(i)
            } else if called_passout {
                toss_shown
            } else if called_stand {
                stand_shown
            } else if called_trick {
                trick_shown
            } else if reaction_shown.is_some() {
                reaction_shown
            } else {
                tip_shown
                    .filter(|_| called_tip)
                    .or(block_shown.filter(|_| called_block))
            };
            self.flight_tick(i, start.get(i).copied().unwrap_or(before));
            self.passer_turn(i);
            // Callback 7 (`0x174e80`) before callback 1: his wanted facing
            // (+0xb0) the pelvis's the script left (`FUN_00154230`), which
            // the update's turn then faces (the third attract match's
            // dunker at update 1049: 352 to 394).
            // A passout row's last wait out runs the same tail (the third
            // attract match's passer at update 821: 794, his pelvis's).
            if (faced || called_block || (called_passout && toss_faces))
                && matches!(self.players[i].action, Action::None)
                && let Some(s) = shown.as_ref()
            {
                self.players[i].wanted = restart::heading_radians(trick::pelvis_word(&s.pose));
            }
            if (called
                || called_tip
                || called_reaction
                || called_block
                || called_trick
                || called_passout
                || called_stand)
                && matches!(self.players[i].action, Action::None)
            {
                // `FUN_00163d40` picks the record and sets his velocity and
                // wanted facing; the motion step after the channel's moves
                // him on it.
                // The record first, its motion range then sets the speed.
                // The guard's mode as that locomotion finds it (the third
                // attract match's defender out of his look behind at
                // update 812: a shuffle, not a run).
                let stance = if stance_busy {
                    self.guard_stance(i, &walk, &start)
                } else {
                    stance
                };
                let script_row = shown.as_ref().map(|s| s.from.0);
                self.select_gait_with(i, &walk, held, stance, false, shown);
                // The record's blend (counted from 7 for the update's step
                // to take to 6) begins in this channel step, after the
                // locomotion's step: its first update is this one (the third
                // attract match's tip jumper starts his run at update 871,
                // the counter 1 there, 6 at 876).
                let channel = &mut self.players[i].gait_channel;
                if channel.blend_counter == 7 {
                    channel.blend_counter = 6;
                }
                let mut ran = self.players[i].clone();
                ran.walk(&walk, 1.0, held, stance);
                let p = &mut self.players[i];
                (p.speed, p.course, p.wanted, p.gait, p.step) =
                    (ran.speed, ran.course, ran.wanted, ran.gait, ran.step);
                let stood = self.players[i].stand.map(|s| s.script);
                self.stand_path_with(i, &input, &start, script_row);
                // A stand it starts runs on in this channel step (the third
                // attract match's dunker into his flair at update 1049: its
                // blend and its turn there, not an update later).
                if !frozen
                    && let Some(s) = self.players[i].stand
                    && s.run.tick < 0
                    && stood != Some(s.script)
                {
                    let _ = self.stand_tick_turning(i, true);
                }
                // `FUN_00168ea8` after the channel's step: toward the wanted
                // facing the locomotion just set. If a stand just planted a
                // foot above, turning swings him around the planted foot
                // (`FUN_00156f48`, `0x157800..0x157954`), as at line 2398.
                let facing_before_turn = self.players[i].heading;
                self.players[i].turn_to_wanted(held);
                if !frozen && self.players[i].heading != facing_before_turn {
                    self.stand_replant(i);
                }
                let p = &mut self.players[i];
                // `FUN_00156f48`'s position += velocity, VU0's `vadd`: a hand
                // switch (`stand::SWITCH`) runs over his walk and has already
                // moved him in `step`; any other stand ending on callback 1
                // stood still in `step` and moves on the new velocity here.
                if !(called_stand && stand_was_switch) {
                    let v = p.velocity_step();
                    p.position[0] = math::vu_add(p.position[0], v[0]);
                    p.position[1] = math::vu_add(p.position[1], v[1]);
                    p.clamp_to_court();
                }
            }
            self.contain(i);
            // `0x157a0c..0x157ad4`: one update after `snap_formation`
            // (`actor+0x2b4`), re-snap position, heading, velocity, and
            // channel 0 (`0x4574e2`, clearing any stand/flair started during
            // the first update).
            if let Some((pos, heading)) = self.snap_hold.get_mut(i).and_then(Option::take) {
                let p = &mut self.players[i];
                p.position = pos;
                p.set_heading(heading);
                p.speed = 0.0;
                p.height = 0.0;
                p.action = Action::None;
                p.stand = None;
                p.gait = Gait::Stand;
                p.gait_channel.record = None;
                p.gait_channel.row = 65;
                p.gait_channel.phase = 0.0;
                p.gait_channel.blend_counter = 0;
                p.barred = 0;
                self.start_stand(i, stand::PLACEMENT);
                if self.snap_hold.iter().all(Option::is_none) {
                    self.snap_hold.clear();
                }
            }
            // The head's look ([`look`], `0x157d9c`).
            self.head_look(i);
            // `0x157dd0`: bit 10 dropped this update, in live play, with
            // the ball still his (the third attract match's faker at update
            // 725: the crowd's gasp draws after his new record's).
            if let Some((_, _, id, faked)) = self
                .shown_start
                .4
                .take()
                .filter(|&(tick, k, ..)| tick == self.tick && k == i)
                && self.game_phase.live()
                && self.ball.state == BallState::Held(i)
            {
                self.score_trick(i, id, faked);
            }
            self.floor_contact(i);
            self.previous_inputs[i] = input;
            self.players[i].moved = None;
            self.players[i].gait_channel.rate_speed = None;
            // `0x167e8c` stores the rate in the update a record starts, on
            // its root distance at that update's speed (the locomotion's
            // +0x32c). A record started after this update's channel step
            // stores it here: the third attract match's passer setting off
            // at update 726 at 21.43 (1.5564, which his run's blend out of
            // a pass steps at 828, not the 1.81 of the turbo he took at
            // 727), the blocker out of his play-out at 1229 (1.1443).
            let p = &mut self.players[i];
            if p.gait_channel.store_rate {
                let scale = p.body().height;
                let c = &mut p.gait_channel;
                c.rate_store = ordinary::calculate_gait_frame_step(c.root_distance, p.speed, scale);
                c.store_rate = false;
            }
            self.count_down_bars(i);
        }
        self.shown_start.6 = None;
        // The passer stays in his pass animation (bit 4) for the whole
        // windup, however long the row's script holds the ball.
        if let Some(w) = self.windup
            && self.players[w.from].action == Action::None
        {
            let release = crate::passout::toss(w.row)
                .filter(|_| w.from == w.to)
                .map_or_else(|| timing::PASS_ROWS[usize::from(w.row)].release, |t| t.tick);
            self.players[w.from].action = Action::Passing {
                elapsed: 0.0,
                row: w.row,
                tick: u16::from(release.saturating_sub(w.left).saturating_add(1)),
            };
        }
        // The two AIPhysBackboards update after the players
        // (`FUN_001496c8`).
        for rim in &mut self.rims {
            rim.update();
        }
        // `FUN_00133bb0`: players in contact push apart.
        self.step_contacts(&start);
        if self.rules.unlimited_turbo {
            self.fill_turbo();
        }
        if self.ball.state == BallState::Shot {
            self.stats.rebound = true;
        }
        // `FUN_0014e060`: a held ball counts the assist window down.
        if matches!(self.ball.state, BallState::Held(_))
            && let Some((passer, left)) = self.assist
        {
            self.assist = (left > 1).then_some((passer, left - 1));
        }
        let before = self.ball.position;
        self.step_ball_with(held_before, &words_before);
        self.ball.moved = std::array::from_fn(|k| self.ball.position[k] - before[k]);
        // The gamebreaker task's process runs before the game's update.
        self.step_gamebreaker_task();
        self.step_game_phase(won);
        self.step_shot_clock();
        if self.game_phase.live() {
            // Actor+0x2a4 (`FUN_00156f48`): each actor's updates of live
            // play (`FUN_00140558`).
            for frames in &mut self.stats.on_court {
                *frames += 1;
            }
        }
        self.step_pump_fake_watch();
        self.step_meters();
        // The take's hand-off (`FUN_001415c0`, slot 24): whoever was given
        // the ball in this update.
        if let Some(h) = self.handler()
            && holder_before != Some(h)
        {
            self.take_hand_off(h);
        }
        self.remember_pads(pads);
        self.tick += 1;
    }

    /// The actors in the order they update ([`World::update_order`]; a
    /// world of other than six, the highest index first).
    pub fn actor_order(&self) -> Vec<usize> {
        if self.players.len() == 6 {
            self.update_order.iter().map(|&i| usize::from(i)).collect()
        } else {
            (0..self.players.len()).rev().collect()
        }
    }

    /// The AI frames of `players` ([`World::ai_player`]), for an update
    /// that stops before their actors' updates.
    fn ai_players(&mut self, frame: Option<&ai::Frame>, inputs: &mut [Input], players: &[usize]) {
        let Some(frame) = frame else {
            return;
        };
        for &i in players {
            if let Some(input) = self.ai_player(frame, i)
                && let Some(slot) = inputs.get_mut(i)
            {
                *slot = input;
            }
        }
    }

    /// Each side's one person's pad as `inputs` give it (none for a side
    /// with no person or several).
    fn side_pads(&self, inputs: &[Input]) -> [Option<Input>; 2] {
        let mut pads = [None; 2];
        for (side, pad) in pads.iter_mut().enumerate() {
            let mut theirs = (0..self.players.len()).filter(|&j| {
                self.players[j].team.min(1) == side
                    && !inputs.get(j).copied().unwrap_or_default().is_computer()
            });
            if let (Some(j), None) = (theirs.next(), theirs.next()) {
                *pad = inputs.get(j).copied();
            }
        }
        pads
    }

    /// [`control::Control::pad_before`] for the next update.
    /// The pads' presses start over (`FUN_00130b40`, the controllers'
    /// records cleared when Street School launches a lesson or opens a
    /// tutorial page over the held game): what `inputs` hold counts as held
    /// at the next update, not pressed.
    pub fn settle_presses(&mut self, inputs: &[Input]) {
        for (i, previous) in self.previous_inputs.iter_mut().enumerate() {
            *previous = inputs.get(i).copied().unwrap_or_default();
        }
        let pads = self.side_pads(inputs);
        self.remember_pads(pads);
    }

    fn remember_pads(&mut self, pads: [Option<Input>; 2]) {
        for (side, pad) in pads.into_iter().enumerate() {
            self.control.pad_before[side] = pad.unwrap_or_default();
        }
    }

    /// The live ball hand of a player holding the ball: from the frame of
    /// the gait row or standing dribble it plays, and from the frame a
    /// trick's clip shows (`ended`: the script and its last frame of a
    /// trick that ended this tick). Only clips the sim knows the frames of
    /// update it; the original also reads every other held clip.
    fn follow_hand(&mut self, i: usize, ended: Option<(u16, f32)>) {
        let Some(config) = self.gait.clone() else {
            return;
        };
        if self.ball.state != BallState::Held(i) {
            return;
        }
        // A caught pass's row plays out on channel 2 (or channel 0 when
        // standing) while the receiver holds the ball: `0x14cc40..0x14cd54`
        // reads the ball-holding channel's clip hand flags every update.
        let clip_flags = if matches!(self.players[i].action, Action::None)
            && let Some(poses) = self.poses.get()
        {
            if let Some(c) = self.catch.filter(|c| c.player == i && self.tick <= c.until)
                && let Some(row) = timing::CATCH_ROWS.get(usize::from(c.row))
            {
                let steps = crate::touch::CATCH_SCRIPTS[usize::from(c.row)];
                let first = self.players[i]
                    .channel_start
                    .filter(|s| s.script == row.script);
                let (left, side) = first.map_or((false, false), |s| (s.left, s.side));
                let updates = (self.tick as i64 - c.since as i64 + 1).clamp(0, 600) as i32;
                let flight = i32::from(c.flight);
                let shown = crate::held::replay(steps, updates, left, false, side, -1, None, |k| {
                    (flight - k).clamp(1, 255) as u8
                })
                .0
                .shown();
                Some(shown.record.filter(|_| shown.blend.is_none()).map(|rec| {
                    gait_select::hand_flags(poses.state(rec, shown.frame.max(0.0) as i32))
                }))
            } else if let Some(s) = self.players[i].stand {
                let shown = s.run.shown();
                Some(shown.record.filter(|_| shown.blend.is_none()).map(|rec| {
                    gait_select::hand_flags(poses.state(rec, shown.frame.max(0.0) as i32))
                }))
            } else {
                None
            }
        } else {
            None
        };
        let p = &mut self.players[i];
        let channel = &mut p.gait_channel;
        let flags = if let Some(flags) = clip_flags {
            flags
        } else {
            match (ended, &p.action) {
                // A trick ends on its last wait's frame.
                (Some((script, frame)), action) if !matches!(action, Action::Trick { .. }) => {
                    config.trick_hand_at(script, channel.trick_side, frame as usize)
                }
                // Under way: the frame its script shows, on the side the live
                // hand picked when it started (`FUN_001978b0`'s 0xf8).
                (_, Action::Trick { id, play }) => {
                    channel.trick_side = u8::from(play.run.left);
                    let shown = play.run.shown();
                    config.trick_hand_at(id.script, channel.trick_side, shown.frame as usize)
                }
                // Through a gait blend channel 0 still shows the outgoing
                // clip (`0x14cc90..0x14cd54` read `+0x50`).
                (_, Action::None) if channel.moving && channel.blend_counter > 0 => None,
                (_, Action::None) if channel.moving && channel.record.is_some() => {
                    config.row_hand(channel.record_row(), channel.phase.max(0.0) as usize)
                }
                (_, Action::None)
                    if !channel.moving && p.stand.is_none() && !config.stand_hands.is_empty() =>
                {
                    let frames = &config.stand_hands;
                    Some(frames[channel.phase.max(0.0) as usize % frames.len()])
                }
                _ => None,
            }
        };
        if let Some(flags) = flags {
            channel.hand = gait_select::live_hand(channel.hand, flags);
        }
    }

    /// `FUN_00168b30` for player `i`, before his walk sets the speed from
    /// it (`FUN_00163d40` picks the record and then the speed): with his
    /// stick out, the gait record for the family his stick asks for and
    /// whether he holds the ball, or a guard's record, kept while still
    /// eligible.
    fn select_gait(&mut self, i: usize, input: &Input, held: bool, stance: Option<guard::Stance>) {
        self.select_gait_with(i, input, held, stance, false, None);
    }

    /// `i`'s pose in local terms as his channel shows it: a stand's, a
    /// script's (its first blend from the pose it held), else his gait's.
    pub(crate) fn shown_local(&self, i: usize) -> Option<pose::Held> {
        let poses = self.poses.get()?;
        if let Some(s) = self.players[i].stand {
            return s.local(poses);
        }
        let c = self.channel(i)?;
        if c.gait {
            return self.gait_local(i);
        }
        let to = pose::Frame {
            record: c.shown.record?,
            time: c.shown.frame,
            looping: false,
        };
        match (c.shown.blend, c.held, c.from) {
            (Some(w), Some(h), _) => poses.mixed(&h.turned(c.turn), to, w),
            (Some(w), None, Some((record, time))) => {
                let from = poses.held(
                    pose::Frame {
                        record,
                        time,
                        looping: true,
                    },
                    c.turn,
                )?;
                poses.mixed(&from, to, w)
            }
            _ => poses.held(to, 0),
        }
    }

    /// The scripted clip `i`'s channel showed as his update began, when a
    /// script (out of its blend) was running then ([`World::shown_start`]).
    pub(crate) fn clip_at_start(&self, i: usize) -> Option<(u16, f32)> {
        self.shown_start
            .1
            .get(i)
            .copied()
            .flatten()
            .filter(|&(tick, ..)| tick == self.tick)
            .map(|(_, r, f)| (r, f))
    }

    /// The first output of `i`'s stand begun this update, if a pass is
    /// starting over it ([`ShownStart`]).
    pub(crate) fn stand_begun_now(&self, i: usize) -> Option<pose::Held> {
        match self.shown_start.2 {
            Some((tick, k, h, ..)) if tick == self.tick && k == i => Some(h),
            _ => None,
        }
    }

    /// The pelvis's word as the model was last posed, for a stand begun
    /// this update that a pass starts over ([`ShownStart`]).
    pub(crate) fn stand_begun_pelvis(&self, i: usize) -> Option<i16> {
        match self.shown_start.2 {
            Some((tick, k, _, p, ..)) if tick == self.tick && k == i => p,
            _ => None,
        }
    }

    /// The facing word the model was last posed at, for a stand begun
    /// this update that a pass starts over ([`ShownStart`]).
    pub(crate) fn stand_begun_facing(&self, i: usize) -> Option<i32> {
        match self.shown_start.2 {
            Some((tick, k, .., w)) if tick == self.tick && k == i => Some(w),
            _ => None,
        }
    }

    /// The facings before and after a heading match that turned holder
    /// `h` this update ahead of his blend's store ([`ShownStart`]).
    pub(crate) fn matched_before_store(&self, h: usize) -> Option<(i32, i32)> {
        match self.shown_start.7 {
            Some((tick, k, from, to)) if tick == self.tick && k == h => Some((from, to)),
            _ => None,
        }
    }

    /// `i`'s shown pose as his update began ([`World::shown_start`]).
    pub(crate) fn shown_at_start(&self, i: usize) -> Option<pose::Held> {
        self.shown_start
            .0
            .get(i)
            .copied()
            .flatten()
            .filter(|&(tick, _)| tick == self.tick)
            .map(|(_, h)| h)
    }

    /// What `i`'s scripted channel showed ([`ScriptShown`]).
    /// A swipe in its play-out past the `9c`'s update: over, the
    /// locomotion taking the channel (a pushed stick's record from channel
    /// 0 as the last update left it, a still one's stand: the third attract
    /// match's swiper at update 1053 stands at once, his clip at 23.5).
    fn swipe_hand_over(&mut self, i: usize, input: &Input) -> Option<Option<ScriptShown>> {
        let Action::Stealing {
            counter: false,
            swipe: Some(s),
            ..
        } = self.players[i].action
        else {
            return None;
        };
        if s.tick <= s.span() || self.locomotion_held(i, input) {
            return None;
        }
        let shown = self.swipe_shown(i, s);
        self.players[i].action = Action::None;
        Some(shown)
    }

    /// A swipe's channel 0 as the last update left it.
    fn swipe_shown(&self, i: usize, s: swipe::Swipe) -> Option<ScriptShown> {
        let poses = self.poses.get()?;
        let last = swipe::Swipe {
            tick: s.tick.saturating_sub(1),
            ..s
        };
        let p = &self.players[i];
        let held = self.swipe_held(i, &s);
        let pose = last.pose(poses, p.body(), self.place(i), held.as_ref())?;
        let frame = last.frame();
        let held = poses.held(
            pose::Frame {
                record: s.record,
                time: frame,
                looping: false,
            },
            0,
        )?;
        Some(ScriptShown {
            pose,
            held,
            from: (s.record, frame),
        })
    }

    fn script_shown(&self, i: usize) -> Option<ScriptShown> {
        self.script_shown_on(i, false)
    }

    /// [`World::script_shown`], before this update's step has run
    /// (`current`): the script's clock not yet moved on, the last update's
    /// frame is the one it has reached (the third attract match's passer
    /// out of his passout row at update 821: frame 35, not 34.67).
    fn script_shown_on(&self, i: usize, current: bool) -> Option<ScriptShown> {
        // The channel as the last update left it (this update's steps end
        // the script): the model the matrices hold, its clip.
        let poses = self.poses.get()?;
        let m = self.move_steps(i, self.players[i].flight.landing)?;
        let shown = if current { Some(m.after) } else { m.before }?;
        let record = shown.record?;
        let p = &self.players[i];
        let pose = trick::pose_from(
            poses,
            shown,
            m.from,
            m.held.as_ref(),
            m.turn,
            p.body(),
            self.place(i),
        )?;
        let held = poses.held(
            pose::Frame {
                record,
                time: shown.frame,
                looping: false,
            },
            0,
        )?;
        Some(ScriptShown {
            pose,
            held,
            from: (record, shown.frame),
        })
    }

    /// [`World::select_gait`]; `forced` is the locomotion called with its
    /// first argument 1 (`FUN_00163d40(actor, 1, 1)`, `0x167570`): the
    /// `FUN_00163d40(actor, 0, 1)` with boundary deflection (`FUN_0016fa68`,
    /// `0x167d10..0x167d2c`): returns the deflected stick when a step would
    /// leave ±40.5 by ±25 and the locomotion recursed on the new stick.
    pub(crate) fn select_gait_edge(
        &mut self,
        i: usize,
        input: &Input,
        held: bool,
        stance: Option<guard::Stance>,
        forced: bool,
        script: Option<ScriptShown>,
    ) -> Option<Input> {
        self.select_gait_inner(i, input, held, stance, forced, script, true)
    }

    /// `FUN_00163d40` without boundary deflection (`a2 = 0` or `a1 = 1`).
    pub(crate) fn select_gait_with(
        &mut self,
        i: usize,
        input: &Input,
        held: bool,
        stance: Option<guard::Stance>,
        forced: bool,
        script: Option<ScriptShown>,
    ) {
        self.select_gait_inner(i, input, held, stance, forced, script, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn select_gait_inner(
        &mut self,
        i: usize,
        input: &Input,
        held: bool,
        stance: Option<guard::Stance>,
        forced: bool,
        script: Option<ScriptShown>,
        allow_edge: bool,
    ) -> Option<Input> {
        let p = &self.players[i];
        let walks = match p.action {
            // A swipe's script holds the channel: no record's selection
            // while it plays (the third attract match's swiper at 890);
            // its play-out hands the channel over in the channel's step
            // ([`World::swipe_hand_over`]).
            Action::Stealing {
                counter: false,
                swipe: Some(_),
                ..
            } => false,
            Action::None | Action::Stealing { .. } => true,
            // A pass row's `91` turns the locomotion off (flag 0x2 without
            // 0x10, `0x15b084`) from its first update to its `91 0`.
            Action::Passing { .. } => jump::walks(p.flight.flags),
            // A trick's press update: its gait still runs.
            Action::Trick { play, .. } => play.run.tick < 0,
            _ => false,
        };
        if !walks || !(forced || input.moves()) || self.locomotion_held(i, input) {
            return None;
        }
        // A pass row given back to the locomotion (its `91` without 0x2)
        // with the ball gone: the record the stick asks for takes channel 0
        // from the row's clip, which callback 52 reads (the third attract
        // match's passer at update 619 starts his run from clip 495 at its
        // still frame, not the gait row under it). He coasts on into the
        // walk at the velocity the row gave him.
        // A passout's row holds him through its toss's flight and its last
        // wait ([`World::passout_tick`]).
        let script = if matches!(p.action, Action::Passing { .. })
            && p.height <= 0.0
            && self.windup.is_none_or(|w| w.from != i)
            && self.passout.is_none_or(|po| po.passer != i)
        {
            let shown = self.script_shown(i);
            let p = &mut self.players[i];
            let v = p.flight.velocity;
            p.speed = math::len(v[0], v[2]) * TICK_HZ as f32;
            p.action = Action::None;
            script.or(shown)
        } else {
            script
        };
        // `0x167480..0x1674d0`: the band comes from the flags of the
        // first record in the table holding the row the channel plays
        // (`FUN_00168e38`), not the record playing: row 957 is BPJOG's
        // (0x201) before the run's record 49 (0x1001), so a runner on it
        // has the default band (the third attract match's receiver at
        // update 1080, his run at 59 a jog).
        let row_flags = self.gait.as_ref().and_then(|config| {
            let c = &self.players[i].gait_channel;
            let row = if c.record.is_some() {
                c.record_row()
            } else {
                c.row
            };
            config
                .records
                .iter()
                .find(|r| r.rows.contains(&row))
                .map(|r| r.flags)
        });
        if let Some(flags) = row_flags {
            self.players[i].gait_channel.family = flags & 0x1c00;
        }
        let p = &self.players[i];
        let channel = &p.gait_channel;
        let intensity = input.strength().clamp(0, 64) as u32;
        let family = input::evaluate_gait_family_hysteresis(channel.family, intensity) as u32;
        let mut request = match stance {
            Some(s) => s.flags,
            None => gait_select::locomotion_flags(family, held),
        };
        // A holder's backdown ([`backdown`], `0x167564..0x16780c`): a
        // script takes the update, or the backdown's records.
        if held && stance.is_none() {
            let stick = backdown::stick_word(input);
            if self.backdown_move(i, input, stick, &mut request) {
                return None;
            }
        }
        let config = self.gait.clone()?;
        // A holder walking in a restart (`0x1676a4`, game+0xf4 6) asks
        // 0x201, the one record BPJOG (957): he carries the ball to his
        // spot without a dribble (the held ball stays 2 or more up through
        // every captured restart) and cradles it there ([`stand`]); its
        // motion by the stick is the captured inbounders' 0.218, 0.281
        // and 0.300 an update at strengths 38, 58 and 64.
        if held && stance.is_none() && self.game_phase.phase == game_phase::phase::RESTART {
            request = 0x201;
        }
        let switching = self.switching(i);
        let profile = config.profiles.get(i).copied().unwrap_or_default();
        // A script's clip the channel shows as callback 1 calls (`s3`, its
        // `+0x50`): none of the gait records' rows (the third attract
        // match's faker at update 866, out of his hand switch on 198).
        let current = if let Some(s) = script.as_ref() {
            Some(s.from.0)
        } else if switching {
            Some(self.channel_row(i))
        } else {
            let channel = &self.players[i].gait_channel;
            channel.record.map(|_| channel.record_row())
        };
        let rng = &mut self.rng;
        let index = gait_select::select_drawing(&config.records, current, request, profile, || {
            rng.next_u32()
        });
        // The hand switch's 0x10: no record takes the channel from it.
        if switching {
            return None;
        }
        // `FUN_0016fa68` (`0x167d10..0x167d2c`): after selecting the record
        // and computing its per-update step (`0x167bb4..0x167cb0`), test
        // whether stepping along the wanted heading leaves ±40.5 by ±25.
        // If so, project the stick along the boundary, clamp position when
        // on court (`actor+0x324`), and recurse `FUN_00163d40(actor, 0, 0)`.
        if allow_edge
            && let Some(rec) = config.records.get(index)
            && let Some(deflected) = self.locomotion_edge_deflect(i, input, stance, request, rec)
        {
            self.select_gait_inner(i, &deflected, held, stance, forced, script, false);
            return Some(deflected);
        }
        let kept = current.is_some_and(|row| {
            config
                .records
                .get(index)
                .is_some_and(|r| r.rows.contains(&row))
        });
        self.start_gait_record(i, index, request, script.as_ref());
        if kept && !forced && self.hand_switch(i, input, request, profile.handles, stance) {
            self.start_stand(i, stand::SWITCH);
        }
        None
    }

    /// `FUN_0016fa68(actor, wanted_word)` (`0x16fa68..0x16fed0`): if a moving
    /// actor's next step along `wanted_word` would cross ±40.5 in x or ±25.0
    /// in z while moving outward, project his stick (`actor+0x90`, `+0x88`)
    /// along the wall, clamp his position when `on_court` (`actor+0x324`),
    /// and return the deflected [`Input`] for the recursive `FUN_00163d40`
    /// call (`0x167d24`).
    fn locomotion_edge_deflect(
        &mut self,
        i: usize,
        input: &Input,
        stance: Option<guard::Stance>,
        request: u32,
        rec: &gait_select::GaitRecord,
    ) -> Option<Input> {
        let phase = self.game_phase.phase;
        // `0x16fa8c..0x16fab8`: skip when actor+0x194 == 0 (intro/tip-off)
        // or game+0xf4 is 6 (restart) or 9.
        if phase == 0 || phase == 1 || phase == game_phase::phase::RESTART || phase == 9 {
            return None;
        }
        let p = &self.players[i];
        let orig_mag = input.strength();
        let intensity = orig_mag.clamp(0, 64) as u32;
        let speed_rating = (p.ratings.speed * 99.0).round() as u32;
        let rated = math::ee_div(speed_rating as f32, 99.0).min(1.0);
        let [lo, hi] = rec.motion;
        let f = if stance.is_none()
            && (request & (input::GaitFamily::Run as u32)) != 0
            && phase != game_phase::phase::RESTART
        {
            rated
        } else {
            math::ee_mul(intensity as f32, 1.0 / 64.0).min(1.0)
        };
        let mut step = math::ee_add(lo, math::ee_mul(math::ee_add(hi, -lo), f));
        let turbo_on = input.turbo() && p.turbo > 0.0;
        if turbo_on && stance.is_none() {
            step = math::ee_mul(
                step,
                math::ee_add(1.25, -math::ee_mul(rated, f32::from_bits(0x3dcc_cccd))),
            );
        }
        let w = match stance {
            Some(s) => s.toward & 0x3ff,
            None => backdown::stick_word(input) & 0x3ff,
        };
        let sin_w = input::native_sin_1024(w);
        let cos_w = input::native_cos_1024(w);
        let dx = math::ee_mul(-step, sin_w);
        let dz = math::ee_mul(-step, cos_w);
        let mag_x = math::ee_mul(-(orig_mag as f32), sin_w) as i32;
        let mut mag_z = math::ee_mul(-(orig_mag as f32), cos_w) as i32;

        let [mut x, mut z] = p.position;
        let on_court = p.on_court;
        let mut mag = orig_mag;
        let mut new_w = w;
        let mut hit = false;

        // `0x16fb48..0x16fc14`: +z wall (25.0).
        if z + dz > 25.0 && 256 < w && w < 768 {
            mag = mag_x;
            hit = true;
            mag_z = 0;
            new_w = if w < 512 { 256 } else { 768 };
            if on_court {
                z = 25.0;
            }
        } else if z + dz < -25.0 && ((769..1024).contains(&w) || w < 256) {
            // `0x16fc18..0x16fcc0`: -z wall (-25.0).
            mag = mag_x;
            hit = true;
            mag_z = 0;
            new_w = if w < 512 { 256 } else { 768 };
            if on_court {
                z = -25.0;
            }
        }
        // `0x16fcc0..0x16fd64`: +x wall (40.5).
        if x + dx > 40.5 && 512 < w && w < 1023 {
            mag = mag_z;
            hit = true;
            new_w = if w < 768 { 512 } else { 0 };
            if on_court {
                x = 40.5;
            }
        } else if x + dx < -40.5 && 0 < w && w < 512 {
            // `0x16fd68..0x16fdfc`: -x wall (-40.5).
            mag = mag_z;
            hit = true;
            new_w = if w < 256 { 0 } else { 512 };
            if on_court {
                x = -40.5;
            }
        }
        if !hit {
            return None;
        }
        // `0x16fe00..0x16fecc`: human players (`FUN_00156d98` != 4) holding
        // turbo with meter > 0 keep their original stick strength if not
        // pinned in a corner (`|x| < 40.5 || |z| < 25.0`) and `|mag| >= 16`.
        let is_human = self.people.get(i).copied().unwrap_or(false);
        let final_mag =
            if is_human && mag.abs() >= 16 && turbo_on && (x.abs() < 40.5 || z.abs() < 25.0) {
                orig_mag
            } else {
                mag.abs()
            };
        self.players[i].position = [x, z];
        let mut deflected = *input;
        deflected.set_words(new_w, final_mag);
        deflected.word = Some(new_w as u16);
        Some(deflected)
    }

    /// The gait record `index` (of [`GaitConfig::records`], table
    /// `0x3e7370`) on his channel: a record started anew runs its script
    /// (a blend of 6 from the pose the channel shows, the clip's start by
    /// its branch), a record already playing goes on. `request` the flags
    /// asked for.
    pub(crate) fn start_gait_record(
        &mut self,
        i: usize,
        index: usize,
        request: u32,
        script: Option<&ScriptShown>,
    ) {
        let Some(config) = self.gait.clone() else {
            return;
        };
        // The row his channel plays (a blend's incoming one), as callback
        // 52 reads it (`FUN_00177270`).
        let playing = {
            let p = &self.players[i];
            match p.stand {
                _ if script.is_some() => script.map(|s| s.from.0),
                // A stand still blending in from the gait: the row it
                // leaves (`+0x50`; the third attract match's holder at
                // update 936 starts his dribble at the stand blend's share).
                Some(s) if stand_blend_from_gait(&s) => s.base.or(s.from.map(|f| f.0)),
                Some(s) => s.run.shown().record,
                // A gait blend under way: the row it leaves (`+0x50`; the
                // third attract match's runner at update 752, blending from
                // his shuffle into a run, starts his walk at its still
                // frame, not the run's share).
                None if p.gait_channel.moving
                    && p.gait_channel.blend_counter > 0
                    && let Some((row, _)) = p.gait_channel.blend_from =>
                {
                    Some(p.gait_channel.base.unwrap_or(row))
                }
                None if p.gait_channel.moving => {
                    p.gait_channel.record.map(|_| p.gait_channel.record_row())
                }
                None => Some(p.gait_channel.row),
            }
        };
        // The clip channel 0 shows with no blend running (record and
        // frame), as callback 15 reads it (`FUN_00177208`).
        let still = {
            let p = &self.players[i];
            match p.stand {
                _ if script.is_some() => script.map(|s| s.from),
                Some(s) => {
                    let shown = s.run.shown();
                    shown
                        .record
                        .filter(|_| shown.blend.is_none())
                        .map(|r| (r, shown.frame))
                }
                None => {
                    let c = &p.gait_channel;
                    (c.blend_counter == 0).then(|| {
                        let row = if c.record.is_some() && c.moving {
                            c.record_row()
                        } else {
                            c.row
                        };
                        (row, c.phase)
                    })
                }
            }
        };
        // A record started anew runs its script (table `0x3e7370`): a blend
        // of 6 from the pose the channel shows (`FUN_001935c8`: a stand's,
        // else the gait's own), the incoming clip held at its start frame.
        let mut walk_from = None;
        let p = &self.players[i];
        let channel = &p.gait_channel;
        let channel_clip = gait_select::guard_clip(
            p.stand.is_some(),
            channel.blend_counter,
            channel.moving,
            channel.row,
            playing,
        );
        if let Some(record) = config.records.get(index)
            // A script's clip on the channel: the record's script runs anew
            // even when it was the gait's before (the third attract match's
            // faker out of his hand switch at 866 blends back into 103).
            && (channel.record != Some(index as u16) || script.is_some())
            && !(channel_clip.is_some_and(|r| record.rows.contains(&r)) && p.stand.is_none())
            && p.action == Action::None
            && let Some(how) = gait_select::record_start(
                gait_select::script_rows(index, record.rows, false)[0],
                playing,
                still.map(|s| s.0),
                channel.hand == 1,
            )
            && let Some(poses) = self.poses.arc()
        {
            let row =
                channel.record_row_of(gait_select::script_rows(index, record.rows, p.left_handed));
            let body = p.body();
            // From a moving row: the step's share (`-19`), the gait's clip
            // (or its running blend's start) looked ahead at the rate the
            // update's step sets.
            let mut share = None;
            let start = match how {
                gait_select::RecordStart::Frame { frame, .. } => frame,
                // `-9`: the step of the clip channel 0 shows matched.
                gait_select::RecordStart::Sync => {
                    let (r, f) = still.unwrap_or((row, 0.0));
                    f32::from(crate::held::foot_sync(&poses, (r, f as i32), row))
                }
                gait_select::RecordStart::Share => {
                    let frames =
                        |r: u16| poses.frames(r).unwrap_or(1).min(usize::from(u16::MAX)) as u16;
                    // The channel's frame (`+0x64`) wraps by the clip's
                    // length as it steps; ours runs on, so it is wrapped
                    // here.
                    let wrapped = {
                        let n = f32::from(frames(channel.row).max(1));
                        let mut f = channel.phase;
                        while n <= f {
                            f -= n;
                        }
                        f
                    };
                    // A stand blending in: its blend's start frame
                    // (`+0x60`) of its clip (`+0x54`) at 0.8.
                    let stand_blend = p
                        .stand
                        .filter(stand_blend_from_gait)
                        .and_then(|s| stand_blend_start(&s))
                        .or_else(|| {
                            // A stand blending in from a script's clip: that
                            // clip (+0x54) at the blend's start frame, the
                            // third attract match's dunker at update 1050
                            // (record 790 -> start 4; the stand's clip gave 6).
                            let s = p.stand.filter(stand_blend_from_script)?;
                            let (clip, _) = s.from?;
                            stand_blend_start(&s).map(|(_, start)| (clip, start))
                        });
                    share = Some(match stand_blend {
                        Some((clip, start)) => ordinary::Share {
                            frame: start,
                            rate: Some(gait_select::SHARE_BLEND_RATE),
                            frames: [frames(clip), frames(row)],
                        },
                        // Past the clip's last frame its loop is pending
                        // (`ab`: `+0x54` the clip again from `+0x60` 0, the
                        // third attract match's defender at update 905), read
                        // as a running blend: frame 0 at 0.8.
                        None if channel.blend_counter == 0
                            && f32::from(frames(channel.row)) - 1.0 < wrapped =>
                        {
                            ordinary::Share {
                                frame: 0.0,
                                rate: Some(gait_select::SHARE_BLEND_RATE),
                                frames: [frames(channel.row), frames(row)],
                            }
                        }
                        None => ordinary::Share {
                            frame: if channel.blend_counter > 0 {
                                wrapped.trunc()
                            } else {
                                wrapped
                            },
                            rate: (channel.blend_counter > 0)
                                .then_some(gait_select::SHARE_BLEND_RATE),
                            frames: [frames(channel.row), frames(row)],
                        },
                    });
                    0.0
                }
            };
            let held = match p.stand {
                _ if script.is_some() => script.map(|s| (Some(s.from), s.held)),
                Some(s) => s.local(&poses).map(|h| {
                    let shown = s.run.shown();
                    (shown.record.map(|r| (r, shown.frame)).or(s.from), h)
                }),
                // A catch row's play-out on channel 0 (its clip, `+0x50`):
                // the blend holds the pose it shows, not the gait's under it
                // (the third attract match's catcher into his walk at update
                // 1142 from clip 565).
                None if let Some(c) = self.channel(i).filter(|c| !c.gait)
                    && let Some(record) = c.shown.record =>
                {
                    self.shown_at_start(i)
                        .or_else(|| self.shown_local(i))
                        .map(|h| (Some((record, c.shown.frame)), h))
                }
                None => {
                    let from = (channel.row, channel.phase);
                    self.gait_local(i).map(|h| (Some(from), h))
                }
            };
            let mut turn = 0;
            // From a still clip the blend matches his facing to the
            // incoming clip (`91 0x820000`, `FUN_00196698`), before this
            // update's turn.
            if let gait_select::RecordStart::Frame { heading: true, .. }
            | gait_select::RecordStart::Sync = how
                && let Some(shown) = script
                    .as_ref()
                    .map(|s| s.pose)
                    .or_else(|| self.actor_pose(i))
                && let Some(new) = trick::matched_word(&poses, &shown, row, start, body)
            {
                // The shown pose already turns by the word halved
                // ([`crate::pose::actor_turn`]): an odd word shows a unit short.
                let p = &mut self.players[i];
                let word = timing::facing_word(p.heading);
                let matched = trick::heading_match(word, new);
                if matched != word {
                    p.heading = restart::heading_radians(matched);
                    turn = word - matched;
                    if self.ball.state == BallState::Held(i) {
                        self.shown_start.7 = Some((self.tick, i, word, matched));
                    }
                }
            }
            if let Some((Some(from), held)) = held {
                walk_from = Some((from, held.turned(turn), start, share));
            }
        }
        // The locomotion stores this update's rate (+0x3c) unless the
        // channel was blending as it ran: a gait blend, or a stand's
        // (the third attract match's actors 3 and 5 at update 999, a
        // one-update stand blending in: their runs' first steps take the
        // rates stored before it).
        // From a script's end its clip played out (the gait channel's
        // counter is stale): no blend (the third attract match's rebounder
        // into his run at update 1093, 0.803).
        let channel_blending = script.is_none() && {
            let p = &self.players[i];
            p.gait_channel.blend_counter > 0
                || p.stand
                    .is_some_and(|s| s.run.tick <= 0 || s.run.blend_counter().is_some())
        };
        let p = &mut self.players[i];
        let channel = &mut p.gait_channel;
        if let Some(record) = config.records.get(index) {
            // A record started anew runs its script's `9b`: only the
            // backdown's (`dribble_backdown_1`, `9b 0x820`) posts up.
            if channel.record != Some(index as u16) {
                p.posting = record.rows[0] == 704;
                // `0x167f40..0x167f54`: a record whose script starts anew
                // with the ball (or a post-up's) is a dribble; the row
                // kept (`0x167eb0`) starts nothing.
                if request & 0x102 != 0 {
                    p.dribble = 1;
                }
            }
            channel.record = Some(index as u16);
            channel.rows = gait_select::script_rows(index, record.rows, p.left_handed);
            channel.root_distance = record.root_distance;
            channel.motion = record.motion;
            // The record's blend (the channel's own row change would start
            // its clip at 0 from the gait's row): the update's step counts
            // it from 6.
            if let Some((from, held, start, share)) = walk_from {
                // `+0x50` as this blend starts ([`PlayerGaitChannel::base`]).
                channel.base = match p.stand {
                    _ if script.is_some() => None,
                    Some(s) if stand_blend_from_gait(&s) => s.base.or(s.from.map(|f| f.0)),
                    Some(_) => None,
                    None if channel.blend_counter > 0 => {
                        channel.base.or(channel.blend_from.map(|f| f.0))
                    }
                    None => None,
                };
                channel.row = channel.record_row();
                channel.blend_from = Some(from);
                channel.blend_held = Some(held);
                channel.blend_counter = 7;
                channel.store_rate = !channel_blending;
                channel.phase = start;
                channel.integer = start as i32;
                channel.share = share;
            }
        }
    }

    /// The swipe's press (`FUN_0015da28`, raw `0x15e0e4..0x15e378`): its
    /// script, the face, the wanted facing at the holder.
    fn swipe_press(&mut self, i: usize) {
        let swipe = self.start_swipe(i);
        // The swiper's face (`FUN_00159190(swiper, 2, fps Ã— 2)`,
        // `0x15e364..0x15e378`).
        self.face(i, 2 * TICK_HZ as i32);
        // The press faces him at the holder (actor+0xb0 and the stick,
        // in every played capture's swipe); he turns to it 46 an
        // update ([`World::swipe_tick`]).
        if swipe.is_some()
            && let BallState::Held(h) = self.ball.state
        {
            let word = contact::angle(self.players[i].position, self.players[h].position);
            self.players[i].wanted = restart::heading_radians(word);
        }
        self.players[i].action = Action::Stealing {
            elapsed: 0.0,
            counter: false,
            swipe,
            stance: None,
        };
        self.events.push(Event::Reach {
            player: i,
            counter: false,
        });
    }

    /// Start whatever the newly `pressed` buttons ask for.
    ///
    /// With the ball: shoot (two turbos: gamebreaker; turbo near the basket:
    /// dunk, all four for an advanced dunk), pass, trick move (level by the
    /// turbos held), pocket or cancel a gamebreaker. Without: steal (two
    /// turbos: trick counter), jump to block or rebound.
    ///
    /// `before` is the input the presses are taken against
    /// ([`World::pad_before`]); `calls` that a person off the ball calls for
    /// it ([`World::off_ball_call`]).
    fn buttons(
        &mut self,
        i: usize,
        input: &Input,
        pressed: u16,
        before: &Input,
        calls: bool,
        start: &[[f32; 2]],
    ) -> Option<LatePress> {
        // The right stick pushed home is a pass press of its own (the
        // held word's 0x400, [`passing::aim_pressed`]): the give 'n go.
        let aimed = passing::aim_pressed(input, before);
        let pass_press = pressed & button::PASS != 0 || aimed;
        if !self.players[i].free() {
            // The holder's ball update (`FUN_0015a060`) tests the pocket
            // press (`FUN_00159eb8`: pad +0x7c & 0x8000000 and
            // `FUN_00141098`) every update he holds the ball, whatever move
            // he is in: a pocket pressed during a trick or a pass still
            // goes in. (Before, a busy holder dropped it, and a computer
            // handler, whose `pocket_check` keeps pressing while it holds,
            // never pressed it anew.)
            if self.ball.state == BallState::Held(i)
                && pressed & button::SELECT != 0
                && (self.players[i].turbo <= 0.0 || input.turbos() == 0)
            {
                self.pocket(i, 0);
            }
            // The holder's pass press goes in whatever move he is in
            // ([`World::passes_out`]): the move gives way to the pass row.
            if self.ball.state == BallState::Held(i) && pass_press && self.passes_out(i) {
                let before = self.players[i].action;
                // A jumper's motion is his velocity (actor+0x40) as the
                // pass filter reads it: the passer a quarter second ahead
                // on his jump's drift (the third attract match's rebounder
                // at update 1307: the receiver behind and to his side,
                // `pass_air_4`).
                let (speed, course) = (self.players[i].speed, self.players[i].course);
                let drift = match before {
                    Action::ReboundJump {
                        drift, up: true, ..
                    } => Some(drift),
                    Action::Jumping { block: Some(j), .. } if j.up => Some(j.drift),
                    _ => None,
                };
                if let Some(d) = drift {
                    let p = &mut self.players[i];
                    p.speed = math::len(d[0], d[1]) * TICK_HZ as f32;
                    p.course = math::atan2(d[0], d[1]);
                }
                self.pass_yaw = self
                    .actor_pose(i)
                    .map(|pose| (i, trick::pelvis_word(&pose)));
                self.pass_from = self
                    .channel(i)
                    .and_then(|c| match c.shown.blend {
                        Some(_) => c.from,
                        None => c.shown.record.map(|r| (r, c.shown.frame)),
                    })
                    .map(|f| (i, f));
                self.players[i].action = Action::None;
                self.pass_button(i, input, aimed, start);
                self.pass_yaw = None;
                self.pass_from = None;
                let went = self.windup.is_some_and(|w| w.from == i)
                    || self.ball.state != BallState::Held(i);
                if drift.is_some() {
                    let p = &mut self.players[i];
                    (p.speed, p.course) = (speed, course);
                }
                if !went {
                    self.players[i].action = before;
                } else {
                    self.air_pass_flight(i, before);
                }
                return None;
            }
            // The give 'n go's call is the pad builder's (`FUN_001587d8`),
            // not the actor's: it went in whatever move the caller is in,
            // his pass's follow-through included ([`World::call_for_ball`]).
            if calls {
                return None;
            }
            self.busy_buttons(i, pressed, input);
            return None;
        }
        self.players[i].action_buttons = input.buttons;
        let turbos = if self.players[i].turbo > 0.0 {
            input.turbos()
        } else {
            0
        };
        if self.ball.state == BallState::Held(i) {
            if self.shoots(input, pressed) {
                // After his locomotion, as the pass (`FUN_0015a060`:
                // `FUN_00163d40` at `0x15b0d0`, the shoot press's move at
                // `0x15b2f0`; the third attract match's dunker at update
                // 945 draws his gait record's pick first).
                return Some(LatePress::Shoot);
            } else if pass_press {
                return Some(LatePress::Pass(aimed));
            } else if pressed & button::TRICK != 0 {
                // After his locomotion too (the third attract match's
                // holder at update 666 draws his gait record's pick before
                // the trick's face and draw).
                return Some(LatePress::Trick(turbos));
            } else if pressed & button::SELECT != 0 {
                self.pocket(i, turbos);
            }
        } else if self.players[i].team == self.possession
            && pressed & button::SHOOT != 0
            && self.leap_press(i, input, turbos)
        {
            // Shoot with a turbo off the ball on the side with it: the
            // alley-oop's leap (`FUN_0015a060`, [`leap`]).
        } else if pressed & button::DIVE != 0 && self.dive_press(i) {
            // The dive for a loose ball ([`dive`]).
        } else if pressed & button::PICK != 0 && input.is_computer() {
            // A computer screener's pick (`0x15b6c0`, after his locomotion).
            return Some(LatePress::Pick);
        } else if pressed & button::R3 != 0 && !input.is_computer() && self.person_pick(i, input) {
            // A person's strategy press off the ball: his own pick with
            // both turbos ([`World::person_pick`]).
        } else if calls {
            // The call's node is pushed in his controller's update
            // ([`World::call_for_ball`]); the press starts nothing else.
        } else if self.attacking(i) && pressed & button::JUMP != 0 {
            // A teammate holds the ball: Triangle starts nothing
            // (`FUN_0015a060` takes the rebound press only while nobody
            // holds it, `0x15b49c..0x15b4c0`).
        } else if self.attacking(i) && pressed & button::TRICK != 0 {
            // A teammate holds the ball: no swipe (it is the defence's,
            // `FUN_0015da28`); the held juke is the post call
            // ([`World::post_call`]).
        } else if pressed & button::TRICK != 0 {
            // `FUN_0015da28` (raw `0x15df60..0x15e0e4`): two turbos held
            // (actor+0x78 & 0x40000) without the No Counters cheat
            // (`FUN_00131208()+0x78`) ask for the counter stance, which
            // [`turbo::MOVE`] of the bar buys ([`World::start_counter`]);
            // short of it, the "no turbo" message and nothing. Otherwise
            // the swipe.
            if input.turbos() >= 2 && !self.rules.no_counters {
                if self.spend_turbo(i, turbo::MOVE) {
                    let word = self.wanted_facing(i, input);
                    self.start_counter(i, word);
                    self.events.push(Event::Reach {
                        player: i,
                        counter: true,
                    });
                } else {
                    self.no_turbo(i);
                }
                return None;
            }
            // After his locomotion, as the pass and the shot (the third
            // attract match's swiper at update 889 picks his record first).
            return Some(LatePress::Swipe);
        } else if pressed & button::JUMP != 0
            && self.players[i].team == self.possession
            && self.players[i].height == 0.0
            && !matches!(self.players[i].action, Action::ReboundJump { .. })
            && !self
                .ball
                .pass
                .is_some_and(|p| self.ball.state == BallState::Pass && p.to == i)
            && self.putback(i, input)
        {
            // `FUN_0015a060`'s rebound press with two turbos: the putback
            // ([`putback`], `0x15b4c0..0x15b52c`).
        } else if pressed & button::JUMP != 0 {
            // After his locomotion (`FUN_0015da28`: `FUN_00163d40` at
            // `0x15de58`, the block jump at `0x15e434`; the third attract
            // match's blocker at update 960 draws his gait record's pick
            // first).
            return Some(LatePress::Jump(turbos));
        }
        None
    }

    /// The jump press off the ball, after the locomotion
    /// ([`LatePress::Jump`]).
    fn jump_press(&mut self, i: usize, turbos: u32) -> Option<()> {
        use tuning::*;
        // `FUN_0015da28`: at a rebound coming off (ball+0x180 0), a
        // shot on the hoop (6) or a loose ball (1) a rebound jump
        // (`FUN_0015ce50`, [`rebound`]); at any other a block jump
        // (`FUN_0015d3a0`, the rewrite's own jump).
        let rebound = matches!(
            self.native_ball_state(),
            game_phase::ball::REBOUND | game_phase::ball::RIM | game_phase::ball::LOOSE
        );
        if rebound {
            // `FUN_0019c2f8` replaces the stand's script: its step this
            // update is the jump's (the third attract match's rebounder
            // at update 1272 takes no stand root step).
            self.release_box_out(i);
            let p = &mut self.players[i];
            p.stand = None;
            p.boxing = false;
            p.boxed = false;
            self.start_rebound_jump(i);
        } else if self.poses.get().is_some() {
            // `FUN_0015d3a0`'s script ([`block`]); the turbo block
            // without half a bar is no jump at all.
            let jump = self.start_block_jump(i, turbos)?;
            self.release_box_out(i);
            let p = &mut self.players[i];
            p.stand = None;
            p.boxing = false;
            p.boxed = false;
            p.action = Action::Jumping {
                elapsed: 0.0,
                high: jump.turbo,
                block: Some(jump),
            };
        } else {
            let high = turbos >= 2 && self.spend_turbo(i, TURBO_BLOCK_TURBO);
            self.release_box_out(i);
            let p = &mut self.players[i];
            p.stand = None;
            p.boxing = false;
            p.boxed = false;
            p.action = Action::Jumping {
                elapsed: 0.0,
                high,
                block: None,
            };
        }
        self.events.push(Event::Jump {
            player: i,
            block: !rebound,
        });
        Some(())
    }

    /// `FUN_0015a060`'s pick press off the ball (pad +0x7c & 0x4000000,
    /// raw `0x15b5c4..0x15b6e8`): for a computer's actor (`FUN_00172220`:
    /// its controller type 4) on the floor (+0x34 0), outside a restart
    /// (game+0xf4 not 6) and in none of a shot, a dunk, a rebound jump,
    /// his catch row, a block jump or a leap (+0xa4 & 0x9388), one of
    /// [`trick::PICKS`] by `r % 3` on his channel: setroughpick past its
    /// callback 16, whose clearout's arms ([`trick::CLEAROUT_ARMS`], `a6 2
    /// 1`) knock the defender he steps into. (A person's is the strategy
    /// press, [`World::person_pick`].) True when it played.
    pub(crate) fn pick_press(&mut self, i: usize) -> bool {
        if self.pick_busy(i) {
            return false;
        }
        let k = (self.rng.next_u32() % 3) as usize;
        if self.shown_start.6 == Some(i) {
            self.begin_reaction(i, trick::PICKS[k]);
        } else {
            self.react(i, trick::PICKS[k]);
        }
        true
    }

    /// `FUN_0015a060`'s strategy press off the ball for a person (pad
    /// +0x7c & 0x2000000, raw `0x15b5f0..0x15b7d0`): with the same tests
    /// as [`World::pick_press`] passed, two turbos held (actor+0x78 &
    /// 0x40000) and half the bar (`FUN_00142098`) buy the whole
    /// setroughpick script (`0x43f038[r % 3]`, [`trick::SCREENER`]);
    /// short of the bar, the "no turbo" message (`0x3c6520`) and nothing;
    /// without two turbos, nothing. True when the tests passed (the
    /// press ends his buttons for the update), whatever it bought.
    pub(crate) fn person_pick(&mut self, i: usize, input: &Input) -> bool {
        if self.pick_busy(i) {
            return false;
        }
        if input.turbos() >= 2 {
            if self.spend_turbo(i, 0.5) {
                let k = (self.rng.next_u32() % 3) as usize;
                if self.shown_start.6 == Some(i) {
                    self.begin_reaction(i, trick::SCREENER[k]);
                } else {
                    self.react(i, trick::SCREENER[k]);
                }
            } else {
                self.no_turbo(i);
            }
        }
        true
    }

    /// A jumper passing in the air: his jump's motion is the velocity his
    /// pass row's script starts from (actor+0x40, and the last update's
    /// move for its `aa`; the third attract match's rebounder passing out
    /// at update 1307 flies on at half his jump's drift that update, not
    /// still). The rewrite's jumps keep their motion in their own fields.
    fn air_pass_flight(&mut self, i: usize, before: Action) {
        let g = crate::toss::JUMP_GRAVITY;
        let jump = match before {
            Action::ReboundJump {
                drift,
                vy,
                up: true,
                ..
            } => ([drift[0], vy, drift[1]], vy + 0.5 * g),
            Action::Jumping { block: Some(j), .. } if j.up => {
                ([j.drift[0], j.vy, j.drift[1]], j.vy + 0.5 * g)
            }
            _ => return,
        };
        let p = &mut self.players[i];
        let Action::Passing { row, .. } = p.action else {
            return;
        };
        if timing::PASS_ROWS
            .get(usize::from(row))
            .is_none_or(|r| r.flags & 0x400 == 0)
        {
            return;
        }
        let (v, rose) = jump;
        p.flight = jump::Flight::new(v);
        p.flight.moved = [v[0], rose, v[2]];
    }

    /// The pick press's tests (`0x15b61c..0x15b654`): in a shot, a dunk, a
    /// rebound jump, his catch row, a block jump or a leap (+0xa4 &
    /// 0x9388), off the floor (+0x34) or in a restart (game+0xf4 6).
    fn pick_busy(&self, i: usize) -> bool {
        let p = &self.players[i];
        block::holder_bits(&p.action) & 0x9388 != 0
            || matches!(
                p.action,
                Action::ReboundJump { .. } | Action::Jumping { .. }
            )
            || self.catch_row_playing(i).is_some_and(|c| c.catching)
            || p.height != 0.0
            || self.game_phase.phase == game_phase::phase::RESTART
    }

    /// `FUN_0015a060`'s pick stance release (`0x15add8..0x15ae14`, every
    /// actor, before his ball and his presses): on record 64
    /// (`FUN_0016eb18`, the blend's target while one runs) without the
    /// pad's 0x400000 held, the ready stand (`0x4570bb`).
    pub(crate) fn pick_stance_release(&mut self, i: usize, input: &Input) {
        if self.catch_row_playing(i).is_some() {
            return;
        }
        if !input.held(button::PICK_STANCE) && self.channel_row(i) == 64 {
            self.start_stand(i, stand::READY);
        }
    }

    /// `FUN_0015a060`'s pick stance hold (`0x15b7d4..0x15b85c`, after
    /// locomotion, the off-ball presses' last): reached only when channel 0's
    /// bit 0x2 is clear (`0x15b084..0x15b088` jumps past `0x15b7d4` to
    /// `0x15b864` while [`World::backdown_holds`] holds); a computer's actor
    /// (`FUN_00172220`) on the floor, outside a restart and neither in a
    /// rebound jump, catching nor posting (+0xa4 & 0xb00) starts
    /// [`stand::PICK_STANCE`].
    pub(crate) fn pick_stance_hold(&mut self, i: usize, input: &Input) {
        if self.catch_row_playing(i).is_some()
            || !input.held(button::PICK_STANCE)
            || self.backdown_holds(i)
        {
            return;
        }
        let p = &self.players[i];
        if !input.is_computer()
            || !matches!(p.action, Action::None)
            || self.ball.state == BallState::Held(i)
            || p.height != 0.0
            || self.game_phase.phase == game_phase::phase::RESTART
            || p.posting
        {
            return;
        }
        self.start_stand(i, stand::PICK_STANCE);
    }

    /// Both halves of `FUN_0015a060`'s pick stance, for unit tests.
    #[cfg(test)]
    pub(crate) fn pick_stance(&mut self, i: usize, input: &Input) {
        self.pick_stance_release(i, input);
        self.pick_stance_hold(i, input);
    }

    /// `FUN_0015a060` (raw `0x15b860..0x15b944`): the holder's pass press
    /// is taken in any move unless he is passing already (bit 4,
    /// `FUN_00154680`), down or on no clip (`FUN_0015f898`: the channel's
    /// 0x40, `FUN_0016ea70`; its list `0x43f098` holds only -1), or the ball
    /// is a gamebreaker's (ball+0x178, `FUN_00141018`) and he is in a jump
    /// shot, a lay-up, a dunk or a leap (bits 3, 13, 7, 15). The rewrite's
    /// gamebreakers are jump shots: the flag stands set through one.
    pub(crate) fn passes_out(&self, i: usize) -> bool {
        let a = &self.players[i].action;
        if matches!(
            a,
            Action::Passing { .. } | Action::Stumbling { .. } | Action::Dive { .. }
        ) {
            return false;
        }
        let gamebreaker = matches!(
            a,
            Action::Shooting {
                gamebreaker: 1..,
                ..
            }
        );
        !(gamebreaker && block::holder_bits(a) & 0xa088 != 0)
    }

    /// `FUN_0015a060`'s shoot press for a free holder on the floor (raw
    /// `0x15b0f8..0x15b1ac`): a computer's held button (`FUN_00172220`); a
    /// person's held button, or right after the ball changed sides
    /// ([`World::fresh_take`]) a new press. So a person holding shoot
    /// through the end of a move or a catch shoots once he is free (the
    /// pads capture's rebound at update 2690: pressed in the jump's tail,
    /// the shot two updates later on the held button).
    pub(crate) fn shoots(&self, input: &Input, pressed: u16) -> bool {
        if input.is_computer() || !self.fresh_take {
            input.held(button::SHOOT)
        } else {
            pressed & button::SHOOT != 0
        }
    }

    /// True when a teammate of `i` (not `i`) holds the ball.
    pub fn attacking(&self, i: usize) -> bool {
        self.handler()
            .is_some_and(|h| h != i && self.team_of(h) == self.team_of(i))
    }

    /// The ball leaves `player`'s hands toward `hoop`, going in or not by the
    /// shot's chance, unless a defender blocks it.
    fn release_shot(&mut self, player: usize, hoop: usize) {
        use tuning::*;
        if self.ball.state != BallState::Held(player) {
            return;
        }
        let p = self.players[player].clone();
        let rim = self.rim_spot(hoop);
        let [fx, fz] = p.forward();
        // Callback 21 launches the ball from where it lies: in the shot
        // clip's hand, where the last ball update held it ([`held`]).
        // Without the disc's animations, the rewrite's own point.
        let from = if self.poses.get().is_some() {
            self.ball.position
        } else {
            [
                p.position[0] + fx * 0.5,
                RELEASE_HAND_HEIGHT + p.height + self.ball.radius,
                p.position[1] + fz * 0.5,
            ]
        };
        let long = self.is_long_range(p.position, hoop);
        // Slot 11: the shot is tried (the rewrite's blocks take it at the
        // release, where the original's catch it in flight).
        self.record_shot(player, long);
        let (gamebreaker, fade) = match p.action {
            Action::Shooting {
                gamebreaker, fade, ..
            } => (gamebreaker, fade),
            _ => (0, false),
        };
        // The rewrite's stand-in block, without the disc's animations
        // (with them the jumpers' hands meet the ball in flight,
        // [`World::block_test`]): Level 2 gamebreakers cannot be blocked;
        // turbo blocks reach further.
        if gamebreaker < 2
            && self.poses.get().is_none()
            && let Some(blocker) = self.blocker(player, BLOCK_RANGE * 1.25, 1.0)
        {
            let q = &self.players[blocker];
            let high = matches!(q.action, Action::Jumping { high: true, .. });
            let near = distance(q.position, p.position) < BLOCK_RANGE;
            let skill = q.ratings.blocks;
            let fade_cover = if fade { 0.6 } else { 1.0 };
            let chance =
                (BLOCK_BASE + BLOCK_SKILL * skill + if high { 0.15 } else { 0.0 }) * fade_cover;
            if (near || high) && self.rng.chance(chance) {
                self.swat(blocker, player, from, rim);
                return;
            }
        }
        let points = if long { 2 } else { 1 };
        // The original's release callback decides the make and how it goes
        // in or misses (on Shots, or Threes with the 2-pointer cheats), and
        // its launcher `FUN_0014aaf8` aims the ball
        // (`shooting::World::shot_call`, `launch_shot`). A fadeaway changes
        // nothing there.
        let call = self.shot_call(player, hoop, from, false, gamebreaker, long);
        self.launch_shot(
            hoop,
            from,
            call,
            Shot {
                shooter: player,
                hoop,
                made: call.made,
                points,
                gamebreaker,
                layup: false,
                tried: 0,
                slam: None,
            },
            None,
        );
        self.events.push(Event::Shot {
            player,
            hoop,
            points,
        });
    }

    /// The dunker reaches the rim (the dunk script's callback 21): the
    /// dunk leaves his hands unless a jumping defender at the rim rejects
    /// it (the rewrite's own block), made or not by the release callback's
    /// dunk odds, through the launcher's dunk path ([`World::launch_dunk`]):
    /// the basket comes when it drops through the ring. A leaper's
    /// callback 21 with the ball is an alley-oop finish (the launcher's
    /// kind 3, `0x14ad14..0x14ad3c`: not in bit 7, his dunk id's flag
    /// 0x800 at `0x43f5f0` clear); without it, nothing.
    fn slam(&mut self, player: usize, hoop: usize) {
        if self.ball.state != BallState::Held(player) {
            return;
        }
        let h = self.hoops[hoop];
        let rim = self.rim_spot(hoop);
        let at = [h.rim[0], h.rim[1] + 0.3, h.rim[2]];
        let (style, layup, oop) = match self.players[player].action {
            Action::Dunking {
                style, layup, row, ..
            } => (style, layup, leap::leap_row(row)),
            _ => (player::DunkStyle::Normal, false, false),
        };
        // Turned into a lay-up on the way up: laid in from just below the rim.
        if layup {
            self.lay_in(player, hoop, [h.rim[0], h.rim[1] - 0.3, h.rim[2]]);
            return;
        }
        // Slot 11: a dunk goes through the launcher too, base 2.
        self.record_shot(player, false);
        if self.poses.get().is_none()
            && let Some(blocker) = self.blocker(player, tuning::BLOCK_RANGE * 0.8, 1.5)
        {
            let b = self.players[blocker].ratings.blocks;
            let d = self.players[player].ratings.dunks;
            if self.rng.chance(0.15 + 0.35 * b - 0.2 * d) {
                self.swat(blocker, player, at, rim);
                return;
            }
        }
        // The release callback's dunk odds ("Performing an Advanced Dunk
        // requires a player with a high Dunks rating, or else you risk
        // missing the dunk!"), rolled as `rand() % 100 < percent`.
        let advanced = style == player::DunkStyle::Advanced;
        let percent = self.dunk_call(player, hoop, advanced);
        let made = (self.rng.next_u32() % 100) < percent as u32;
        self.ball.rolled = made;
        self.events.push(Event::Slam { player, hoop });
        // Slot 39 (`FUN_00187930`): the dunker's slam (gated by `FUN_00186fa8`).
        self.stat(player, stats::SLAMS, 1);
        // The dunk leaves the hands through the launcher (`FUN_0014aaf8`
        // posts slot 12 for a dunk, then slot 11 for every launch, raw
        // `0x14bf00..0x14bf80`): the game's phase 3 until the basket.
        let basket = if oop {
            street::Basket::AlleyOop {
                advanced: self.advanced_move(player),
            }
        } else {
            Self::dunk_basket(style)
        };
        self.launch_dunk(player, hoop, made, basket);
    }

    /// The nearest opponent of `shooter` in the air (at least `min_height`
    /// up) within `range`.
    fn blocker(&self, shooter: usize, range: f32, min_height: f32) -> Option<usize> {
        let s = &self.players[shooter];
        self.players
            .iter()
            .enumerate()
            .filter(|(_, q)| {
                q.team != s.team
                    && matches!(q.action, Action::Jumping { .. })
                    && q.height >= min_height
            })
            .map(|(j, q)| (j, distance(q.position, s.position)))
            .filter(|&(_, d)| d < range)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(j, _)| j)
    }

    /// A block, the rewrite's stand-in without the disc's animations: the
    /// ball is knocked away from the rim, loose. With them the original's
    /// block test ([`World::block_test`], `FUN_0016d888`) knocks it.
    fn swat(&mut self, blocker: usize, shooter: usize, at: [f32; 3], rim: [f32; 2]) {
        let away = normalize2(sub(self.players[shooter].position, rim));
        let side = self.rng.unit() - 0.5;
        // Forcing `Loose` must clear the flight payload: the snapshot
        // validator requires `Loose` with neither shot nor pass
        // (`validation.rs`). A goaltended shot otherwise survives as
        // `Loose` with `shot.is_some()`.
        self.ball.drop_loose();
        self.ball.position = at;
        self.ball.velocity = [
            away[0] * 14.0 - away[1] * side * 8.0,
            2.0,
            away[1] * 14.0 + away[0] * side * 8.0,
        ];
        self.credit_block(blocker, shooter, false);
    }

    /// Slot 16, posted by the knock `FUN_0014c408` when the side without
    /// the ball knocks a shot loose ([`World::post_block`]); `shooting`:
    /// the ball's holder at the knock was in his shot.
    pub(crate) fn credit_block(&mut self, blocker: usize, shooter: usize, shooting: bool) {
        self.post_block(blocker, shooting);
        self.post(Event::Block {
            player: blocker,
            shooter,
        });
    }

    /// The swipe's strip (`FUN_0016cf30`, from the actor's update
    /// `FUN_0015da28` while the swipe's bit 6 is set, once a swipe:
    /// actor+0x23c), here the stand-in's test without the disc's
    /// animations (with them, [`World::swipe_test`] poses the hand every
    /// update). The roll `r % 100` is drawn first; the swiping hand must
    /// reach the ball (the stand-in's [`tuning::HAND_REACH`] and
    /// [`tuning::HAND_RADIUS`]); then [`World::swipe_lands`]: the
    /// defender's Steals give
    /// `trunc(Steals / 99 Â· 64) + 20` (30 for a person's defender on Easy;
    /// 10 less for the computer's against a person's side on Easy), and it
    /// lands unless the roll is over that. Then `r % 100` at most
    /// `trunc((Steals âˆ’ 50) / 50 Â· 65)` catches the ball outright (a steal);
    /// otherwise it is knocked loose (`0x16d428`): 0.35 an update along the
    /// defender's facing turned by `r & 0x7f` (moving) or `(r & 0x7f) âˆ’
    /// 0x80`, rising 0.125, spinning (four more draws). The holder's face (`FUN_00159190`, 3 or 4
    /// by `r & 1`, which draws again); on the floor he reels on his
    /// channel ([`trick::STRIPPED`]), caught or knocked; knocked, he is
    /// barred from the ball `r % 5 + 25` updates and the swiper `fps ×
    /// 0.84`; a catch also gives the swiper face 2 (one more draw).
    /// Handles play no part.
    fn swipe(&mut self, i: usize) {
        use tuning::*;
        let Some(h) = self.handler() else {
            return;
        };
        if self.players[h].team == self.players[i].team {
            return;
        }
        let roll = (self.rng.next_u32() % 100) as i32;
        let p = &self.players[i];
        let f = p.forward();
        let hand = [
            p.position[0] + f[0] * HAND_REACH,
            3.0 + p.height,
            p.position[1] + f[1] * HAND_REACH,
        ];
        let b = self.ball.position;
        let reach = math::len(math::len(hand[0] - b[0], hand[2] - b[2]), hand[1] - b[1]);
        let moving = p.moving();
        if reach > HAND_RADIUS {
            return;
        }
        self.swipe_lands(i, h, roll, moving);
    }

    /// The swipe's hand reached the ball held by `h` with `roll` drawn
    /// (`FUN_0016cf30` from `0x16d1cc`): the odds, then the catch or the
    /// knock.
    fn swipe_lands(&mut self, i: usize, h: usize, roll: i32, moving: bool) {
        let (p, q) = (&self.players[i], &self.players[h]);
        // A person's swipe steals on 99 in the Steal and Dive lessons (game
        // vt+0xb4 8, 16, `0x16d0fc..0x16d15c`).
        let steals = if matches!(self.lesson, Some(8 | 16))
            && self.people.get(i).copied().unwrap_or(false)
        {
            99
        } else {
            (p.ratings.steals * 99.0).round().clamp(0.0, 99.0) as i32
        };
        let mut odds = (steals as f32 / 99.0 * 64.0) as i32 + 20;
        let (team, other) = (p.team, q.team);
        if self.rules.difficulty == Difficulty::Easy {
            if self.teams[team].human {
                odds += 10;
            } else if self.teams[other].human {
                odds -= 10;
            }
        }
        if odds < roll {
            return;
        }
        // The Dive lesson always knocks it loose (`0x16d2e8..0x16d300`).
        let caught = (self.rng.next_u32() % 100) as i32
            <= ((steals - 50) as f32 / 50.0 * 65.0) as i32
            && self.lesson != Some(16);
        // The holder's face (`FUN_00159190(holder, r & 1 ? 3 : 4, fps Ã—
        // 2)`, raw `0x16d318..0x16d33c`; not played): the `r & 1`, and the
        // reaction's own draw for its clip (its time is over 0).
        self.rng.next_u32();
        self.face(h, 2 * TICK_HZ as i32);
        // A holder on the floor (actor+0x34 0) reels on his channel by his
        // dribble hand, caught or knocked (`0x16d360`, `0x16d3f8`). Its
        // channel steps it in his own update, so its blend counter stays 0
        // until then (as [`World::react`] does at `trick.rs:2413`; the third
        // attract match's stripped holder at update 1571 finishes at 1610).
        if self.players[h].height == 0.0 {
            let shown = self.shown_local(h);
            let left = self.players[h].gait_channel.hand == 2;
            self.begin_reaction_by(h, trick::STRIPPED, left);
            self.reaction_tick(h);
            if let Action::Stumbling {
                reaction: Some(r), ..
            } = &mut self.players[h].action
            {
                r.run.count = r.run.count.saturating_add(1);
                self.players[h].reaction_held = shown;
            }
        }
        if !caught {
            let turn = (self.rng.next_u32() & 0x7f) as i32 - if moving { 0 } else { 0x80 };
            let facing = ((self.players[i].heading + std::f32::consts::PI) * 162.974_66 + 0.5)
                as i32
                & 0x3ff;
            let a = (facing - turn) & 0x3ff;
            let away = [-input::native_sin_1024(a), -input::native_cos_1024(a)];
            // The holder barred (actor+0x1a8) `r % 5 + 25` updates, the
            // swiper `fps × 0.84` (`fps × 0.17` in lesson 16,
            // `0x16d4b8..0x16d554`).
            self.players[h].barred = (self.rng.next_u32() % 5 + 25) as u16;
            let k = if self.lesson == Some(16) {
                f32::from_bits(0x3e2e_147b)
            } else {
                f32::from_bits(0x3f57_0a3d)
            };
            self.players[i].barred = (TICK_HZ as f32 * k) as u16;
            // Spinning about a random axis at `0.075 + u × 0.075`, free
            // (`FUN_0014c408`), as a block's knock.
            let mut axis = [0.0_f32; 3];
            for c in &mut axis {
                *c = (self.rng.next_u32() & 0x7fff_ffff) as f32 * f32::from_bits(0x3000_0000) - 0.5;
            }
            let l = math::len(math::len(axis[0], axis[1]), axis[2]);
            let axis = if l <= 0.0001 {
                [0.0, 1.0, 0.0]
            } else {
                axis.map(|c| c / l)
            };
            let u = (self.rng.next_u32() & 0x7fff_ffff) as f32 * f32::from_bits(0x3000_0000);
            self.ball.drop_loose();
            self.ball.velocity = [away[0] * 0.35 * 60.0, 0.125 * 60.0, away[1] * 0.35 * 60.0];
            self.ball.spin_axis = axis;
            self.ball.spin = u * 0.075 + 0.075;
            self.ball.airborne = true;
            self.ball.flight_left = 0.0;
            self.ball.flight_time = 0.0;
            self.ball.flight_start = 0.0;
            // Slot 7 for the swiper (`0x16d79c..0x16d7c8`).
            self.events.push(Event::Swing { player: i });
            return;
        }
        // The take of the held ball by the other side is slot 15's steal
        // ([`World::post_steal`]).
        self.take_ball(i);
        // The swiper's face (`FUN_00159190(swiper, 2, fps Ã— 2)`, raw
        // `0x16d3c4..0x16d3d0`, after the give; not played): its draw.
        self.face(i, 2 * TICK_HZ as i32);
        self.post(Event::Steal {
            player: i,
            from: h,
            intercepted_pass: false,
        });
    }

    /// `i` now holds the ball; their team has possession. The take posts
    /// its messages as `FUN_0014cb28` does ([`World::post_take`]): a pass
    /// caught or intercepted, a rebound, a block, a steal, and the catch.
    fn take_ball(&mut self, i: usize) {
        let state = self.native_ball_state();
        let possession = self.possession;
        let previous = match self.ball.pass {
            Some(pass) if self.ball.state == BallState::Pass => Some(pass.from),
            _ => self.ball.shooter.map(usize::from),
        };
        // FUN_0014c348's special flag survives both legs, including a
        // teammate's catch. Self throws retain the rewrite's fallback.
        let passout = self.ball.state == BallState::Pass
            && self.ball.pass.is_some_and(|p| {
                p.from == p.to
                    || self
                        .passout
                        .is_some_and(|po| po.passer == p.from && po.tossed)
            });
        let diving = matches!(self.players[i].action, Action::Dive { .. });
        // What the take reads of the ball before it is his: the holder in a
        // shot (bits 3, 7, 13, 15) and whether a loose ball came off the
        // other side's own shot.
        let shooting = self.holder_state().is_some_and(|b| b & 0xa088 != 0);
        let loose_steal = self.loose_steal(i);
        let blocked = self.game_phase.live()
            && self.players[i].team != possession
            && (state == game_phase::ball::SHOT || (state == game_phase::ball::HELD && shooting));
        let shooter = self.handler().or(previous);
        self.stats.rebound = false;
        // The dribble (actor+0x1a0): a take of a free ball starts it over
        // (`FUN_0014cb08`'s callers write 0); a pass's catch keeps the
        // receiver's; the ball changing sides clears everyone's
        // (`FUN_00169138`).
        if self.ball.state != BallState::Pass {
            self.players[i].dribble = 0;
        }
        if state == game_phase::ball::PASS || self.advanced.is_some_and(|a| a.player != i) {
            self.advanced = None;
        }
        self.catch = None;
        let clock_wait = self.clock.loose || self.clock.pass || self.clock.shot;
        self.ball.hold(i);
        let team = self.players[i].team;
        self.ball.touch[team.min(1)] = Some(i as u8);
        if !clock_wait && team != self.possession {
            for p in &mut self.players {
                p.dribble = 0;
            }
            self.clear_pump_fake();
            self.possession = team;
            self.fresh_take = true;
        }
        // Slot 24 (`FUN_001415c0`): the game's phase follows the catch
        // (outside shot-clock waits, `FUN_001405f0`).
        let x = self.players[i].position[0];
        let sides = self.sides();
        let scripted = self.sequence.is_some();
        if !clock_wait {
            self.game_phase.gained(team, x, sides, scripted);
        }
        self.post_take(scoring::Take {
            taker: i,
            state,
            previous,
            possession,
            diving,
            passout,
            shooting,
            loose_steal,
        });
        // The caught block's slot 16 is also heard by the HUD and audio;
        // its following generic pickup must not replace it with a rebound.
        if blocked && let Some(shooter) = shooter {
            self.post(Event::Block { player: i, shooter });
        }
        // `0x14d158..0x14d178`: every take ends posting slot 24.
        self.events.push(Event::Take { player: i });
        // Slot 24's camera handler (`FUN_00302f00`, `0x303024..0x30306c`):
        // in live play with the attract's cuts on (`manager+0x4c`) and the
        // courtside helper active (`0x402020 == manager+0x2c`), tosses the C
        // library's coin for a new courtside eye (four values in the update).
        let live = matches!(self.phase, Phase::Live) && self.opening_toss == OpeningToss::None;
        if live
            && self.attract_cuts
            && self.attract_positioned
            && self.sequence.is_none()
            && self.libc_rand() & 1 != 0
        {
            self.camera_courtside();
            self.take_cut = true;
        }
    }

    fn score_basket(&mut self, player: usize, basket: Basket) {
        let team = self.players[player].team;
        if self.phase != Phase::Live {
            return;
        }
        self.attract_positioned = false;
        let points = basket.points(&self.rules);
        let taken = basket.taken(&self.rules);
        self.score[team] += points;
        self.score[1 - team] = self.score[1 - team].saturating_sub(taken);
        let gamebreaker = match basket {
            Basket::Gamebreaker { level, .. } => level,
            _ => 0,
        };
        let (kind, long) = match basket {
            Basket::Jumper { long } => (2, long),
            // The ball's kind (+0x184): an alley-oop finish by a move
            // with 0x800 is a dunk's.
            Basket::AlleyOop { advanced } => (if advanced { 4 } else { 3 }, false),
            Basket::Dunk { .. } => (4, false),
            Basket::Layup => (5, false),
            Basket::Gamebreaker { dunk: true, .. } => (4, false),
            Basket::Gamebreaker { long, .. } => (2, long),
        };
        // Slot 26 (`FUN_00187c10`): the scorer's counts, gated by
        // `FUN_00186fa8` (none in phases 0/9; 0x15 biggest lead is also
        // blocked during staged sequences). Dunks-only games count dunks
        // and alley-oops alone.
        if (!self.rules.dunks_only || matches!(kind, 3 | 4))
            && !matches!(self.game_phase.phase, 0 | 9)
        {
            let saved_lead = self.sequence.is_some().then(|| {
                [
                    self.stats.sides[0][stats::BIGGEST_LEAD - 0x10],
                    self.stats.sides[1][stats::BIGGEST_LEAD - 0x10],
                ]
            });
            self.stats
                .basket(player, team, points, taken, kind, long, gamebreaker, 0);
            if let Some(lead) = saved_lead {
                self.stats.sides[0][stats::BIGGEST_LEAD - 0x10] = lead[0];
                self.stats.sides[1][stats::BIGGEST_LEAD - 0x10] = lead[1];
            }
        }
        // The dunker hangs on in his dunk as the ball goes through: his
        // dunk's finish (actor+0x24c, the turbo combo's level) and a tip
        // slam (actor+0x1e4 1, a putback).
        let p = &self.players[player];
        let tip_slam = matches!(
            p.action,
            Action::Dunking {
                style: player::DunkStyle::Putback,
                ..
            }
        );
        let finish = shooting::dunk_move_level(p.action_buttons).clamp(0, 4);
        let assister = self
            .assist
            .map(|(a, _)| a)
            .filter(|&a| self.players[a].team == team && a != player);
        let wins = self.basket_wins(team, basket);
        self.post_basket(scoring::BasketPost {
            shooter: player,
            assister,
            base: if long { 3 } else { 2 },
            kind: i32::from(kind),
            gamebreaker,
            wins,
            tip_slam,
            finish,
            style: 0,
        });
        self.events.push(Event::Score {
            team,
            player,
            points,
            basket,
        });
        // The basket's listeners in their order (the third attract's draw
        // log: the faces, then the replay director's roll, then the
        // crowd's picks): first the game's.
        let won = wins || matches!(self.phase, Phase::Over { .. });
        if self.game_phase.phase != game_phase::phase::WON {
            self.scorer = Some(player);
        }
        if matches!(self.phase, Phase::Over { .. }) {
            // The trick points just won it.
            self.clock.loose = false;
            self.clock.pass = false;
            self.clock.shot = false;
        } else if self.basket_wins(team, basket) {
            self.phase = Phase::Over { winner: team };
            self.clock.loose = false;
            self.clock.pass = false;
            self.clock.shot = false;
            self.events.push(Event::GameOver { winner: team });
            self.basket_bars_and_faces(player, kind);
        } else {
            self.start_restart(1 - team);
            // A gamebreaker's basket holds the restart through its replays
            // (`FUN_00141818`, `0x1419a4..0x141a38`: the basket's level and
            // the ball's gamebreaker flag +0x178 set, the game not won).
            if gamebreaker > 0 {
                self.game_phase.hold = game_phase::GAMEBREAKER_HOLD;
                self.game_phase.since = 0;
            }
            self.basket_bars_and_faces(player, kind);
        }
        // The replay director's basket handler (FUN_003248d8, raw
        // 0x3248d8..0x324be4): with points, unless the game is won (the
        // game's vt+0xbc) and unless Manual replays offer it instead (no
        // gamebreaker ball and no full meter), it draws once from the
        // shared generator.
        let meter_full = self.teams.iter().any(|t| t.meter_full());
        if points != 0 && !won && (self.replays != 2 || gamebreaker > 0 || meter_full) {
            let draw = self.rng.next_u32();
            self.events.push(Event::ReplayRoll { draw });
        }
        // The sound listener's crowd call (slot 26 `0x1a3b10`), and a
        // gamebreaker basket's second (`FUN_001a6b80`).
        self.crowd_call(true);
        if matches!(basket, Basket::Gamebreaker { .. }) {
            self.crowd_call(true);
        }
    }

    /// The game listener's slot 27 (`0x141c38`, a shot done without a
    /// basket): a face for each of the shooter's side by slot, his own 3
    /// or 4 by `r & 1` for fps Ã— 2, the others' 4 for fps Ã— 3.
    fn missed_faces(&mut self, shooter: usize) {
        let team = self.players[shooter].team;
        for i in 0..self.players.len() {
            if self.players[i].team != team {
                continue;
            }
            if i == shooter {
                self.rng.next_u32();
            }
            // `0x141cd4..0x141cdc`: `sll a2, v1, 1` then delay-slot `addu a2, a2, v1`
            // (fps * 3 for the shooter as well as his teammates).
            self.face(i, 3 * TICK_HZ as i32);
        }
    }

    /// `FUN_00159190(i, kind, duration)`: a face for `duration` updates
    /// (actor+0x240, +0x244), its clip drawn (`r %` the kind's count at
    /// `0x44f750`; the faces are not played, their draws kept). None for
    /// a duration under 1.
    pub(crate) fn face(&mut self, i: usize, duration: i32) {
        if duration <= 0 {
            return;
        }
        self.players[i].face_wait = duration;
        self.rng.next_u32();
    }

    /// A match intro's finishing body aiming `i`'s dunk (`FUN_00334178`
    /// hands him the body; its `9e`, `FUN_001988b0` `0x19981c`): `r & 1`
    /// for the face's kind, then the face for `updates`. The intro runs
    /// under the script manager, so the face keeps its time into the match.
    pub fn staged_take_off(&mut self, i: usize, updates: i32) {
        self.rng.next_u32();
        self.face(i, updates);
    }

    /// What a match intro's staged loop clocks leave on its cast's
    /// channels: each actor's last rate (`0x32c0a0`'s step, channel
    /// `+0x68`), which the channel keeps as its stored rate (`+0x3c`) until
    /// the locomotion writes one (the third attract match: actor 2's first
    /// walk out of a stand at update 824 steps 0.531915, the rate his intro
    /// record left).
    pub fn take_intro_rates(&mut self, rates: &[(usize, f32)]) {
        for &(i, rate) in rates {
            if let Some(p) = self.players.get_mut(i) {
                p.gait_channel.rate_store = rate;
            }
        }
    }

    /// The body's callback 21 (`FUN_001729f8`, `0x1731a8`): the make
    /// roll's draw, `r % 100` against odds of 100 or 0 the cue set.
    pub fn staged_release_roll(&mut self) -> u32 {
        self.rng.next_u32() % 100
    }

    /// `FUN_001587d8`'s hold on a recovering man's stick in a restart
    /// (`0x158a64..0x158ad8`): true while it holds.
    fn recover_hold(&mut self, i: usize) -> bool {
        if self.game_phase.phase != game_phase::phase::RESTART {
            self.recover_count = 0;
            return false;
        }
        if !jump::scripted(&self.players[i].action) || !self.players[i].flight.recover {
            return false;
        }
        self.recover_count += 1;
        if self.recover_count < 4 * TICK_HZ as i32 {
            return true;
        }
        self.recover_count = 0;
        self.players[i].flight.recover = false;
        false
    }

    /// `FUN_00159240` (the actor's update after his side's, `0x157270`;
    /// none under the script manager): his face's time counts down, and at
    /// 0 the idle face (kind 0) for `fps + r % fps` updates, its clip drawn.
    fn idle_face(&mut self, i: usize) {
        let p = &mut self.players[i];
        p.face_wait = (p.face_wait - 1).max(0);
        if p.face_wait != 0 {
            return;
        }
        let fps = TICK_HZ;
        let r = self.rng.next_u32();
        self.face(i, (fps + r % fps) as i32);
    }

    /// Actor+0x1a8 and +0x1cc count down each update (`FUN_00156f48`,
    /// `0x157300..0x157314`), after his press dispatch and his side's tests
    /// read them: a bar another actor or the ball set since his last update
    /// holds his next tests at its whole length.
    fn count_down_bars(&mut self, i: usize) {
        self.players[i].barred = self.players[i].barred.saturating_sub(1);
        self.players[i].cooldown = self.players[i].cooldown.saturating_sub(1);
        self.players[i].box_cooldown = self.players[i].box_cooldown.saturating_sub(1);
    }

    /// The end of the game's basket listener (`FUN_00141818`, raw
    /// `0x141968..0x141c08`), after the restart or the win: every actor
    /// barred [`BASKET_BAR`] updates (actor+0x1a8; nobody takes the ball as
    /// it comes down through the net, the restart's inbounder included),
    /// then a face for each (`FUN_00159190(actor, kind, fps Ã— 3)`, its own
    /// draw for the clip; the faces are not played, their draws kept): the
    /// scorer's side by index first, the scorer's 5 or 2 by `r & 1` after
    /// a dunk or an alley-oop (the ball's kind 3 or 4), else 6, his
    /// teammates' 9 or 6 by `r & 1`; then the other side's, the scorer's
    /// defender's (`FUN_0016e8f8`) 2 after a dunk or an alley-oop, else 3
    /// or 4 by `r & 1`, the others' 4. Nine draws in all.
    fn basket_bars_and_faces(&mut self, scorer: usize, kind: u8) {
        for p in &mut self.players {
            p.barred = BASKET_BAR;
        }
        let team = self.players[scorer].team;
        let slam = matches!(kind, 3 | 4);
        let defender = self.holder_defender(scorer);
        let sides = [team, 1 - team.min(1)];
        for (k, &side) in sides.iter().enumerate() {
            for i in 0..self.players.len() {
                if self.players[i].team != side {
                    continue;
                }
                let picked = if k == 0 {
                    i != scorer || slam
                } else {
                    Some(i) == defender && !slam
                };
                if picked {
                    self.rng.next_u32();
                }
                self.face(i, 3 * TICK_HZ as i32);
            }
        }
    }

    /// The game won at `team`'s `basket`, the scores as they stand (the
    /// game's vt+0xbc after the basket's listeners): the points game's
    /// `FUN_0012e800` (a side at the target, two apart); the trick-point
    /// game's `FUN_0018c620`, won once its basket listener (`FUN_0018c450`,
    /// slot 26, after the meters' and the statistics' listeners have paid
    /// the basket's trick points) found the scorer's side past the target
    /// and the other side's ([`World::basket_would_win`], game+0x4b8);
    /// Gamebreaker Wins' `FUN_00145940` on its listener's flags (a Level 1
    /// basket +0x4b8, a Level 2 +0x4bc, `0x1456f0`); the lesson game's
    /// never (`0x190b80`).
    fn basket_wins(&self, team: usize, basket: Basket) -> bool {
        let (us, them) = (self.score[team], self.score[1 - team]);
        match (self.class(), self.rules.goal) {
            (game_class::Class::Lesson, _) => false,
            (_, Goal::Points(n)) => us >= n && us >= them + self.rules.win_by,
            (_, Goal::TrickPoints(_)) => self.basket_would_win(team, 0, 0),
            (_, Goal::Gamebreaker(level)) => {
                matches!(basket, Basket::Gamebreaker { level: l, .. } if l >= level)
            }
        }
    }

    /// `FUN_001406b8`: the restart (game phase 6) with `team` to inbound.
    /// Every ready flag goes down, the computer drives all six
    /// ([`World::restarting`]), a ball the other team holds is let go
    /// (`FUN_0014c408`), and every controller's turbo is topped up by a
    /// whole bar (`FUN_00190c68(1.0)` for `game+0xb0..0xc4`). Without the
    /// six, the rewrite's dead ball counts down to its own inbound.
    pub(crate) fn start_restart(&mut self, team: usize) {
        self.timed_dead_ball = false;
        self.clock.loose = false;
        self.clock.pass = false;
        self.clock.shot = false;
        self.advanced = None;
        self.staged_start = None;
        self.contacts = contact::Contacts::default();
        for p in &mut self.players {
            p.floor_joint = None;
        }
        self.game_phase.start_restart(team);
        self.possession = team;
        self.phase = Phase::DeadBall {
            left: if self.players.len() == 6 {
                tuning::RESTART_LIMIT
            } else {
                tuning::DEAD_BALL_TIME
            },
            team,
        };
        self.lower_ready_flags();
        self.control.hold = [false; 2];
        // Game+0x4a4 is cleared: the meters wait for the next phase 4.
        self.meter_clock = street::MeterClock::Inbound;
        self.stats.rebound = false;
        if let Some(h) = self.handler()
            && self.players[h].team != team
        {
            self.ball.drop_loose();
        }
        self.fill_turbo();
    }

    /// The rewrite's timed dead ball, as the lessons stage it: after a
    /// second the player of `team` nearest its own basket is put on the
    /// baseline with the ball. The original's lesson launch
    /// (`FUN_0018ec28`) snaps the six to their restart spots instead
    /// (`FUN_001407c8`), which the rewrite's lessons do not follow.
    pub fn stage_dead_ball(&mut self, team: usize) {
        self.game_phase.start_restart(team);
        self.possession = team;
        self.phase = Phase::DeadBall { left: 1.0, team };
        self.timed_dead_ball = true;
    }

    /// The game's side of a lesson's launch (`FUN_0018ec28`, School vt+0xa8,
    /// which the lesson menu calls): `lesson` is the game's vt+0xb4, `team`
    /// the side it starts with the ball (`FUN_0018ebe0`). The restart for
    /// it (vt+0x14c, `FUN_001406b8`), its hold cleared (+0x104), both teams
    /// at their restart spots with the inbounder holding the ball
    /// (vt+0x154, `FUN_001407c8`; the row is 2 in a lesson), the shot clock
    /// full (vt+0xfc, `FUN_0013f188`); then the gamebreaker lessons' meters
    /// (`0x18ed4c..0x18ee70`): Gamebreaker (0xe) and Pocket (0x17) clear
    /// both pockets and fill `team`'s meter; Cancel (0x18) pockets the
    /// other side's and fills `team`'s; Level 2 (0x19) pockets and fills
    /// `team`'s; the rest clear both pockets. The restart then ends as any
    /// does, with the inbound pass.
    pub fn launch_lesson(&mut self, lesson: u8, team: usize, page: bool, inputs: &[Input]) {
        let team = team.min(1);
        self.lesson = Some(lesson);
        self.lesson_page = page;
        // Who the controllers drive (game+0x24, as the School's binding
        // left them), and team+0x88, the slots the computer drives, as the
        // AI's last frame leaves it: the School's game opens held on its
        // lesson menu, so no frame has run before the first launch, and
        // the restart's strategies below read it (a slot taken for a
        // person keeps no walk when the computer then drives it, and never
        // readies). `inputs` empty keeps the world's own.
        if !inputs.is_empty() {
            self.set_people(inputs);
        }
        for side in 0..2 {
            let squad: Vec<usize> = (0..self.players.len())
                .filter(|&i| self.players[i].team.min(1) == side)
                .collect();
            let computer = std::array::from_fn(|k| {
                squad
                    .get(k)
                    .is_none_or(|&i| !self.people.get(i).copied().unwrap_or(false))
            });
            self.ai.coaches[side].set_computer(computer);
        }
        self.start_restart(team);
        self.control.hold = [false; 2];
        self.game_phase.hold = 0;
        self.sequence = None;
        self.staged_start = None;
        self.gamebreaker_task = None;
        for t in &mut self.teams {
            t.meter_gamebreaker = false;
            t.meter_hold = 0;
        }
        self.snap_formation(team);
        self.refill_shot_clock();
        // `FUN_001448e0(50000)` for the filled meter, its hold starting.
        let full = street::METER_FULL as f32;
        match lesson {
            0xe | 0x17 => {
                self.teams.iter_mut().for_each(|t| t.pocketed = false);
                self.set_meter(team, full);
            }
            0x18 => {
                self.teams[1 - team].pocketed = true;
                self.teams[team].pocketed = false;
                self.set_meter(team, full);
            }
            0x19 => {
                self.teams[team].pocketed = true;
                self.set_meter(team, full);
            }
            _ => self.teams.iter_mut().for_each(|t| t.pocketed = false),
        }
    }

    /// `FUN_0013e4c8`'s way out of phase 6: phase 4 (live play), the
    /// players free again (`FUN_00140880(0)`). The inbound is announced
    /// for the passer; the shot clock starts full (the rewrite's place for
    /// it).
    fn end_restart(&mut self, team: usize) {
        let player = match (self.ball.state, self.ball.pass) {
            (BallState::Pass, Some(pass)) => pass.from,
            _ => {
                let order = self.restart_plan().order;
                (0..self.players.len())
                    .filter(|&i| self.players[i].team.min(1) == team.min(1))
                    .nth(order[0])
                    .unwrap_or(0)
            }
        };
        self.phase = Phase::Live;
        self.opening_toss = OpeningToss::None;
        self.events.push(Event::Inbound { player });
    }

    /// `team` puts the ball in play: whoever of them is nearest their own
    /// basket takes it from the baseline under it.
    fn inbound(&mut self, team: usize) {
        self.timed_dead_ball = false;
        let hoop = defended_hoop(team);
        let rim = self.rim_spot(hoop);
        let Some(i) = self
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.team == team)
            .min_by(|a, b| distance(a.1.position, rim).total_cmp(&distance(b.1.position, rim)))
            .map(|(i, _)| i)
        else {
            return;
        };
        self.rim_hands(i, false);
        self.release_box_out(i);
        let p = &mut self.players[i];
        p.position = inbound_spot(rim);
        p.set_heading(if rim[0] < 0.0 {
            std::f32::consts::FRAC_PI_2
        } else {
            -std::f32::consts::FRAC_PI_2
        });
        p.speed = 0.0;
        p.height = 0.0;
        p.action = Action::None;
        p.stand = None;
        p.barred = 0;
        for p in &mut self.players {
            p.floor_joint = None;
        }
        self.contacts = contact::Contacts::default();
        self.snap_hold.clear();
        self.control.hold = [false; 2];
        self.give_and_go = None;
        self.windup = None;
        self.passout = None;
        self.advanced = None;
        self.catch = None;
        self.catching = None;
        self.pass_tail = None;
        self.held_anchor = None;
        self.spot_run = receiver::SpotRun::default();
        self.opening_toss = OpeningToss::None;
        self.clear_pump_fake();
        self.possession = team;
        self.ball.drop_loose();
        self.ball.shooter = None;
        self.take_ball(i);
        self.phase = Phase::Live;
        self.game_phase.end_restart();
        self.events.push(Event::Inbound { player: i });
    }

    /// Native FUN_001420e8 / FUN_0012c748 formation restart: resets all 6 players
    /// to their tactical formation coordinates and 10-bit headings, clears movement,
    /// and assigns the ball to possessing team slot 0 (`possessing_team * 3`).
    ///
    /// Nothing in the USA ELF reaches it: `FUN_001420e8` is the game
    /// listener's slot `+0x1b4`, called only by the accept function
    /// `FUN_00105988` of the record descriptor `0x3c67d0` (and its copies),
    /// and no code builds a record with any of those descriptors. Restarts
    /// use [`World::snap_formation`] instead.
    pub fn restart_formation(&mut self, possessing_team: usize) {
        if self.players.len() < 6 {
            self.inbound(possessing_team);
            return;
        }
        let possessing_team = possessing_team.min(1);
        let order = ordinary::restart_order(possessing_team);
        for (actor_idx, _team, _slot, spot) in order {
            if actor_idx < self.players.len() {
                self.rim_hands(actor_idx, false);
                self.release_box_out(actor_idx);
            }
            if let Some(player) = self.players.get_mut(actor_idx) {
                player.position = [spot.position[0], spot.position[2]];
                // The 10-bit heading in the simulation's convention.
                player.set_heading(restart::heading_radians(spot.heading));
                player.speed = 0.0;
                player.height = 0.0;
                player.action = Action::None;
                player.stand = None;
                player.barred = 0;
                player.floor_joint = None;
            }
        }
        for p in &mut self.players {
            p.floor_joint = None;
        }
        self.contacts = contact::Contacts::default();
        let inbounder = possessing_team * 3;
        self.snap_hold.clear();
        self.control.hold = [false; 2];
        self.give_and_go = None;
        self.windup = None;
        self.passout = None;
        self.advanced = None;
        self.catch = None;
        self.catching = None;
        self.pass_tail = None;
        self.held_anchor = None;
        self.spot_run = receiver::SpotRun::default();
        self.opening_toss = OpeningToss::None;
        self.possession = possessing_team;
        self.ball.drop_loose();
        self.ball.shooter = None;
        self.take_ball(inbounder);
        self.phase = Phase::Live;
        self.game_phase.end_restart();
        self.events.push(Event::Inbound { player: inbounder });
    }

    /// The six-player snap after a replay (`FUN_00142648`, the game
    /// listener's replay-end slot `+0x1dc`): while a restart is pending
    /// (game phase 6) and no gamebreaker task is busy (`FUN_00140ff8`),
    /// `FUN_001407c8` runs `FUN_0018adf8` for the possessing team and then
    /// the other one: the team's restart strategy becomes its strategy and
    /// starts (the possessing team's `FUN_0012bc40` choosing its play from
    /// where everyone stands), the three stand at their spots
    /// (`FUN_0012bb50`, `FUN_001704e0`), and the possessing team's
    /// inbounder is handed the ball (`FUN_0014cb28`). See [`restart`] for
    /// the spots. The restart then finishes as any does: phase 6 lasts
    /// until all six are ready and the ball is passed in.
    pub fn snap_formation(&mut self, possessing_team: usize) {
        if self.players.len() != 6 {
            self.inbound(possessing_team);
            return;
        }
        let possessing_team = possessing_team.min(1);
        let actors: [[usize; 3]; 2] = std::array::from_fn(|team| {
            let mut slots = [usize::MAX; 3];
            let mut k = 0;
            for (i, p) in self.players.iter().enumerate() {
                if p.team.min(1) == team && k < 3 {
                    slots[k] = i;
                    k += 1;
                }
            }
            slots
        });
        if actors.iter().flatten().any(|&i| i == usize::MAX) {
            self.inbound(possessing_team);
            return;
        }
        if !matches!(self.phase, Phase::DeadBall { team, .. } if team == possessing_team) {
            self.start_restart(possessing_team);
        } else {
            self.lower_ready_flags();
        }
        self.timed_dead_ball = false;
        // The rewrite's limit counts from the snap.
        self.phase = Phase::DeadBall {
            left: tuning::RESTART_LIMIT,
            team: possessing_team,
        };
        let plan = self.start_restart_strategies(possessing_team);
        let heights: [[f32; 3]; 2] =
            std::array::from_fn(|team| actors[team].map(|i| self.players[i].height_ft()));
        self.snap_hold.resize(self.players.len(), None);
        // FUN_001407c8: the possessing team first.
        for team in [possessing_team, 1 - possessing_team] {
            for (slot, &actor) in actors[team].iter().enumerate() {
                let spot = restart::spot(&plan, possessing_team, team, slot, &heights);
                let heading = restart::heading_radians(spot.heading);
                self.rim_hands(actor, false);
                let p = &mut self.players[actor];
                p.position = [spot.position[0], spot.position[2]];
                p.set_heading(heading);
                p.speed = 0.0;
                p.height = 0.0;
                p.action = Action::None;
                // `FUN_001704e0` (`0x170514..0x1705e0`) resets channel 0 to
                // `0x4574e2`, clears `barred`, and sets `actor+0x2b4 = 1`.
                p.stand = None;
                p.gait = Gait::Stand;
                p.gait_channel.record = None;
                p.gait_channel.row = 65;
                p.gait_channel.phase = 0.0;
                p.gait_channel.blend_counter = 0;
                p.barred = 0;
                p.posting = false;
                p.flight.recover = false;
                p.dribble = 0;
                p.cooldown = 0;
                p.box_cooldown = 0;
                p.floor_joint = None;
                self.snap_hold[actor] = Some((p.position, heading));
                self.start_stand(actor, stand::PLACEMENT);
            }
        }
        self.contacts = contact::Contacts::default();
        let inbounder = actors[possessing_team][plan.order[0]];
        self.opening_toss = OpeningToss::None;
        self.control.hold = [false; 2];
        self.give_and_go = None;
        self.windup = None;
        self.passout = None;
        self.advanced = None;
        self.catch = None;
        self.catching = None;
        self.pass_tail = None;
        self.held_anchor = None;
        self.spot_run = receiver::SpotRun::default();
        self.clear_pump_fake();
        self.possession = possessing_team;
        // A carried ball is let go first (`FUN_0014c408`).
        self.ball.drop_loose();
        self.ball.shooter = None;
        self.take_ball(inbounder);
    }

    /// The original's opening (`FUN_00141fd8`, game phase 1): every player
    /// at his tip-off spot facing the centre ([`toss::SPOTS`], the k-th
    /// player of a team in slot k), the ball in the referee's hand
    /// ([`toss::RELEASE`]), and his toss [`toss::OPENING_UPDATES`] updates
    /// away. Play is live but nothing moves until the toss
    /// ([`World::step`]); an inbound or a formation restart cancels it.
    pub fn start_opening_toss(&mut self) {
        for i in 0..self.players.len() {
            self.rim_hands(i, false);
            self.release_box_out(i);
        }
        let mut slots = [0_usize; 2];
        for p in &mut self.players {
            let team = p.team.min(1);
            let slot = slots[team];
            slots[team] += 1;
            if let Some(&[x, z]) = toss::SPOTS.get(slot) {
                p.position = [x * restart::side(team), z];
                // FUN_00170608 turns him to face `0x4b9880`, the origin
                // (`FUN_0018ce78`'s word: the side spots' negative angle
                // truncates toward zero, 954 where a rounded atan2 gives
                // 953).
                let word =
                    ordinary::native_heading([p.position[0], 0.0, p.position[1]], [0.0, 0.0, 0.0]);
                p.set_heading(restart::heading_radians(word));
            }
            p.speed = 0.0;
            p.height = 0.0;
            p.action = Action::None;
            p.stand = None;
            p.barred = 0;
            p.posting = false;
            p.flight.recover = false;
            p.dribble = 0;
            p.cooldown = 0;
            p.box_cooldown = 0;
            p.floor_joint = None;
        }
        self.contacts = contact::Contacts::default();
        let radius = self.ball.radius;
        let ceiling = self.ball.ceiling;
        self.ball = Ball::loose_at(toss::RELEASE);
        self.ball.radius = radius;
        self.ball.ceiling = ceiling;
        self.phase = Phase::Live;
        self.game_phase.start_tip();
        self.possession = 0;
        self.refill_shot_clock();
        self.clock.stopped = false;
        self.clock.side = -1;
        self.snap_hold.clear();
        self.assist = None;
        self.pump_fake_watch.fill(false);
        self.pump_fake_left = 0;
        self.pump_fake_shot = 0;
        self.clear_pump_fake();
        self.control.hold = [false; 2];
        self.give_and_go = None;
        self.windup = None;
        self.passout = None;
        self.advanced = None;
        self.catch = None;
        self.catching = None;
        self.pass_tail = None;
        self.held_anchor = None;
        self.spot_run = receiver::SpotRun::default();
        self.sequence = None;
        self.staged_start = None;
        self.gamebreaker_task = None;
        for t in &mut self.teams {
            t.meter_gamebreaker = false;
            t.meter_hold = 0;
        }
        self.opening_toss = OpeningToss::Waiting(toss::OPENING_UPDATES);
        // The actors' reset for the match (`FUN_00156870`): game+0x94 too
        // (`0x1569c0`).
        self.fresh_take = false;
        self.tip = Tip {
            first_pass: true,
            ..Tip::default()
        };
    }

    /// The tip-off (`FUN_0015eaa0`) for player `i` this update, while the
    /// toss is up. `people` says which sides a person plays.
    ///
    /// A person's jumper times his jump with shoot (actor+0x7c `0x80`):
    /// with the toss in the top fifth of its rise his side's timing is
    /// 1..20 by how near the apex ([`toss::TIMING_SHARE`]). Once the toss
    /// comes down (ball+0x44 below 0) the first jumper over it (|x| under
    /// 5 after truncating) decides the contest: a side without a timing
    /// takes `r % 20 + 1` with nobody playing it, else 1, and the winner
    /// is the side with the larger `height + Rebounds Ã— timing`, a tie
    /// going to team 0. The original reads both scores from actor 0's
    /// record (`0x15ecf0`: its loop index is the best so far, -1 then 0,
    /// and `FUN_001408e0(game, -3)` is actor 0), so only the timings
    /// decide unless actor 0's Rebounds is 0. Both jumpers start their
    /// scripts ([`toss::TIP_SCRIPTS`]): the winner his, the loser one of
    /// two by `r & 1`, and each jumps at the script's `a1` ([`World::
    /// tip_jump`]). The winner tips the ball once his hand is within
    /// [`toss::TIP_REACH`] of it: caught and passed at once
    /// (`FUN_0014cb08`, `FUN_0015f930`) to his side's slot 2 (actor+0x74 =
    /// actor 2 or 5, `FUN_001587d8` in phase 1), standing behind him, a
    /// first pass of [`FIRST_PASS_FLIGHT`] updates. The losers
    /// cannot catch it (actor+0x1a8 is the toss's updates left,
    /// `0x15ee20`).
    fn tip_off(&mut self, i: usize, pressed: u16, people: [bool; 2]) {
        if self.opening_toss != OpeningToss::Flight || self.ball.state != BallState::Loose {
            return;
        }
        let team = self.players[i].team.min(1);
        let squad: Vec<usize> = (0..self.players.len())
            .filter(|&j| self.players[j].team.min(1) == team)
            .collect();
        if squad.first() != Some(&i) {
            return;
        }
        // Ball+0x118, the gravity's size an update (positive: the apex
        // `y + vy t - g t²/2` at `t = vy / g` is above a rising toss).
        let g = GRAVITY * TICK_SECONDS * TICK_SECONDS;
        let y = self.ball.position[1];
        let vy = self.ball.velocity[1] * TICK_SECONDS;
        if self.tip.winner < 0
            && people[team]
            && self.tip.timing[team] < 0
            && pressed & button::SHOOT != 0
        {
            let t = vy / g;
            let apex = y + vy * t - g * 0.5 * t * t;
            let low = apex * toss::TIMING_SHARE;
            if low <= y {
                // `cvt.w.s`, which truncates (`0x15ebc4`).
                let k = ((y - low) / (apex - low) * 20.0) as i32 + 1;
                self.tip.timing[team] = k.clamp(1, 20);
            }
        }
        // |`cvt.w.s(x)`| under 5 (`0x15ec68`): the truncation keeps |x| < 5.
        if vy < 0.0 && (self.players[i].position[0] as i32).abs() < 5 && !self.tip.jumped[team] {
            if self.tip.winner < 0 {
                let first = (0..self.players.len()).find(|&j| self.players[j].team.min(1) == 0);
                let (height, rebounds) = first.map_or((0, 0), |j| {
                    let p = &self.players[j];
                    (
                        (p.height_ft() * 12.0).round() as i32,
                        (p.ratings.rebounds * 99.0).round() as i32,
                    )
                });
                let (mut best, mut winner) = (-1, 0);
                for (k, &person) in people.iter().enumerate() {
                    if self.tip.timing[k] < 0 {
                        self.tip.timing[k] = if person {
                            1
                        } else {
                            (self.rng.next_u32() % 20) as i32 + 1
                        };
                    }
                    let score = height + rebounds * self.tip.timing[k];
                    if best < score {
                        best = score;
                        winner = k as i32;
                    }
                }
                self.tip.winner = winner * 3;
            }
            self.tip.jumped[team] = true;
            // The winner's script, or the loser's, one of two; the loser
            // barred from the ball for the toss's fall left (actor+0x1a8 =
            // ball+0x64 − ball+0x60, `0x15ee14..0x15ee20`).
            let script = if self.tip.winner == team as i32 * 3 {
                0
            } else {
                let left = self.tip.toss_flight - self.tip.toss_flown;
                self.players[i].barred = left.clamp(0, i32::from(u16::MAX)) as u16;
                1 + (self.rng.next_u32() & 1) as u8
            };
            if self.players[i].free() {
                // `FUN_001935c8`: the script's first blend (`8e 03`) holds
                // what the channel showed, the stand ([`World::tip_pose`]).
                let shown = self.shown_at_start(i).or_else(|| self.shown_local(i));
                self.players[i].channel_start = Some(crate::held::ChannelStart {
                    script: toss::TIP_SCRIPTS[usize::from(script)],
                    from: None,
                    left: false,
                    side: false,
                    pelvis: None,
                    turn: 0,
                    held: shown,
                    asked: false,
                });
                self.players[i].action = Action::TipJump {
                    script,
                    tick: 0,
                    vy: 0.0,
                    drift: [0.0; 2],
                    up: false,
                    landed: 0,
                };
                self.events.push(Event::Jump {
                    player: i,
                    block: false,
                });
            }
        }
        if let Action::TipJump { tick, .. } = self.players[i].action
            && tick == toss::JUMP_TICK
        {
            self.tip_jump(i);
        }
        let reach = |hand: [f32; 3]| {
            (0..3)
                .map(|k| (hand[k] - self.ball.position[k]).powi(2))
                .sum::<f32>()
                .sqrt()
                <= toss::TIP_REACH
        };
        let near = match self.tip_hands(i) {
            Some(hands) => hands.into_iter().any(reach),
            None => reach(self.tip_hand(i)),
        };
        if self.tip.winner == team as i32 * 3 && near {
            let Some(&to) = squad.get(2) else {
                return;
            };
            self.take_ball(i);
            // Slot 22, posted at the take of the toss (`FUN_0014cb28`,
            // `0x1a5d10`): the crowd's call, before the pass's draws (the
            // third attract's log at the tip).
            self.crowd_call(true);
            let from = self.ball.position;
            let aim = self.pass_aim(i, to);
            let start = self.floor_positions();
            self.launch(i, to, PassStyle::Normal, aim, &start, Some(from));
            // The pass start's end (`0x1610ec..0x161110`): the passer's
            // face, `r & 1 ? 1 : 2`, for two seconds.
            self.rng.next_u32();
            self.face(i, 2 * TICK_HZ as i32);
            self.players[i].barred = toss::TAKE_BAR;
            self.events.push(Event::Pass {
                from: i,
                to,
                style: PassStyle::Normal,
            });
        }
    }

    /// The rewrite's hand for jumper `i`'s tip: his standing reach above
    /// his feet ([`Ratings::reach`]), where the original poses the hand
    /// bones.
    fn tip_hand(&self, i: usize) -> [f32; 3] {
        let p = &self.players[i];
        [p.position[0], p.height + p.ratings.reach, p.position[1]]
    }

    /// The tip jumper's hand bones (`0x15eec4`, bones 0x13 and 0xf) on his
    /// script's clip as it stands at his tick: the blend's three updates on
    /// the clip's first frame, then its frame toward the wait's
    /// ([`toss::JUMP_START_FRAMES`]) over five updates, from the jump on
    /// toward [`toss::JUMP_FRAMES`] over [`toss::JUMP_UPDATES`]; at his
    /// place and facing. `None` without the disc's animations or a jump.
    fn tip_hands(&self, i: usize) -> Option<[[f32; 3]; 2]> {
        let posed = self.tip_posed(i, 1)?;
        Some([
            posed.joints[pose::RIGHT_HAND].position,
            posed.joints[pose::LEFT_HAND].position,
        ])
    }

    /// Jumper `i`'s tip script clip and frame, `lag` script steps behind
    /// the model the last update showed. The model (lag 0) is the drawn
    /// pose and the contacts' bones: the third attract's jumper within
    /// 0.01 of the PS2's bones through the whole jump (one step behind,
    /// they were up to 1.0 off). The tip's hands read one step behind
    /// ([`World::tip_hands`]): the tip comes in the captured update in all
    /// three openings and in the third attract's draw log, with his place
    /// and height the PS2's. Down, `8c 2.0` plays the clip from the
    /// landing's frame half a frame an update to its last.
    fn tip_frame(&self, i: usize, lag: u16) -> Option<(u16, f32)> {
        let Action::TipJump {
            script,
            tick,
            landed,
            vy,
            up,
            ..
        } = self.players[i].action
        else {
            return None;
        };
        let k = usize::from(script);
        let record = *toss::JUMP_RECORDS.get(k)?;
        if landed > 0 {
            let n = f32::from(tick.saturating_sub(landed));
            let time = (toss::LAND_FRAMES[k] + n * 0.5).min(toss::LAST_FRAMES[k]);
            return Some((record, time));
        }
        let (start, aim) = (toss::JUMP_START_FRAMES[k], toss::JUMP_FRAMES[k]);
        let t = tick.saturating_sub(lag);
        // Past the meet, `8d ee L fe` runs the clip on to the landing's
        // frame over the airtime left (`FUN_0019bed8`, actor+0x64): the
        // third attract's jumper within 0.03 of the PS2's bones down to
        // the landing (held on the meet's frame, up to 3.8 off).
        let meet = toss::WAIT_END + toss::JUMP_UPDATES as u16;
        if up && t > meet {
            let n = t - meet;
            let left = u16::from(timing::airtime(vy, self.players[i].height));
            let span = (n + left).max(1);
            let land = toss::LAND_FRAMES[k];
            let time = aim + (land - aim) * (f32::from(n) / f32::from(span)).min(1.0);
            return Some((record, time));
        }
        Some((record, toss::script_frame(start, aim, f32::from(t))))
    }

    /// The tip jump's model as its script leaves it ([`ScriptShown`]).
    /// A reaction's model as the last update left it ([`World::tip_shown`]'s
    /// for the reactions).
    fn reaction_shown(&self, i: usize) -> Option<ScriptShown> {
        let poses = self.poses.get()?;
        let Action::Stumbling {
            reaction: Some(r), ..
        } = self.players[i].action
        else {
            return None;
        };
        let shown = r.run.shown();
        let record = shown.record?;
        let pose = self.scripted_pose(i)?;
        let held = poses.held(
            pose::Frame {
                record,
                time: shown.frame,
                looping: false,
            },
            0,
        )?;
        Some(ScriptShown {
            pose,
            held,
            from: (record, shown.frame),
        })
    }

    /// What a block jumper's channel shows ([`ScriptShown`]).
    fn block_shown(&self, i: usize) -> Option<ScriptShown> {
        let poses = self.poses.get()?;
        let Action::Jumping { block: Some(j), .. } = self.players[i].action else {
            return None;
        };
        let (record, time) = (j.record(), j.frame());
        let pose = self.actor_pose(i)?;
        let held = poses.held(
            pose::Frame {
                record,
                time,
                looping: false,
            },
            0,
        )?;
        Some(ScriptShown {
            pose,
            held,
            from: (record, time),
        })
    }

    fn tip_shown(&self, i: usize) -> Option<ScriptShown> {
        let poses = self.poses.get()?;
        let (record, time) = self.tip_frame(i, 0)?;
        let pose = self.tip_pose(i)?;
        let held = poses.held(
            pose::Frame {
                record,
                time,
                looping: false,
            },
            0,
        )?;
        Some(ScriptShown {
            pose,
            held,
            from: (record, time),
        })
    }

    pub(crate) fn tip_pose(&self, i: usize) -> Option<pose::Pose> {
        self.tip_posed(i, 0)
    }

    fn tip_posed(&self, i: usize, lag: u16) -> Option<pose::Pose> {
        let poses = self.poses.get()?;
        let p = &self.players[i];
        let (record, time) = self.tip_frame(i, lag)?;
        let place = pose::Place {
            position: [p.position[0], p.height, p.position[1]],
            word: timing::facing_word(p.heading),
        };
        let at = pose::Frame {
            record,
            time,
            looping: false,
        };
        // The first blend (`8e 03`): the held stand mixed into the clip's
        // first frame by a third a step (the third attract's jumper within
        // 0.01 of the PS2's bones on its two blended updates).
        if let Action::TipJump {
            script,
            tick,
            landed: 0,
            ..
        } = p.action
        {
            let step = tick.saturating_sub(lag);
            let held = p
                .channel_start
                .filter(|c| c.script == toss::TIP_SCRIPTS[usize::from(script)])
                .and_then(|c| c.held);
            if let Some(h) = held.filter(|_| step < toss::BLEND_TICKS) {
                let weight = f32::from(step) / f32::from(toss::BLEND_TICKS);
                return poses.blend_held(&h, at, weight, p.body(), place);
            }
        }
        poses.pose(at, p.body(), place)
    }

    /// The tip script's clip root on jumper `i` (`FUN_0019a658`): its
    /// `91 02 00 02 00` leaves the root free on x and z through the blend
    /// and the wait before the jump (none moves in the blend), its `91 02
    /// 10 01 00` turns it off for the jump (the root's change times his
    /// height scale, turned by his facing). This update's channel step
    /// takes the clip from the frame the last showed to its next.
    fn tip_root(&mut self, i: usize) {
        let Some(poses) = self.poses.arc() else {
            return;
        };
        let p = &self.players[i];
        let Action::TipJump {
            script,
            tick,
            landed,
            ..
        } = p.action
        else {
            return;
        };
        // The script steps in the actor's update after his side's (the
        // press's own update its first): this update's is step `tick + 1`.
        let s = tick + 1;
        let k = usize::from(script);
        if landed > 0 {
            // Down, `91 02 00 00 00` frees the root again and `97` stops
            // him; `8c 2.0` plays the clip out half a frame an update.
            // `landed` is the landing update's tick after its count: the
            // next update takes the first half frame.
            let n = f32::from(tick.saturating_sub(landed));
            let n = n + 1.0;
            let record = toss::JUMP_RECORDS[k];
            let (land, last) = (toss::LAND_FRAMES[k], toss::LAST_FRAMES[k]);
            let at = |f: f32| {
                poses.root(pose::Frame {
                    record,
                    time: (land + f * 0.5).min(last),
                    looping: false,
                })
            };
            if let (Some(a), Some(b)) = (at(n - 1.0), at(n)) {
                let step = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let m = trick::root_motion(step, p.body(), timing::facing_word(p.heading));
                let p = &mut self.players[i];
                p.position[0] = crate::math::ee_add(p.position[0], m[0]);
                p.position[1] = crate::math::ee_add(p.position[1], m[1]);
            }
            return;
        }
        let record = toss::JUMP_RECORDS[k];
        let (start, aim) = (toss::JUMP_START_FRAMES[k], toss::JUMP_FRAMES[k]);
        let at = |t: u16| {
            poses.root(pose::Frame {
                record,
                time: toss::script_frame(start, aim, f32::from(t)),
                looping: false,
            })
        };
        let (Some(a), Some(b)) = (at(s - 1), at(s)) else {
            return;
        };
        let step = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        if s <= toss::ROOT_TICKS {
            let m = trick::root_motion(step, p.body(), timing::facing_word(p.heading));
            let p = &mut self.players[i];
            p.position[0] = crate::math::ee_add(p.position[0], m[0]);
            p.position[1] = crate::math::ee_add(p.position[1], m[1]);
            return;
        }
        // From the jump on the root moves him only on y, and the take-off's
        // resync (`91 .. 10 01`, 0x10000) lowers him by its rise until a
        // step to a new whole frame (that step's too; [`jump`]'s
        // `flight_root`).
        let frame = |t: u16| toss::script_frame(start, aim, f32::from(t)) as i32;
        let synced = (toss::JUMP_TICK + 1..s).any(|t| frame(t) != frame(t - 1));
        let up = matches!(p.action, Action::TipJump { up: true, .. });
        if !synced && up {
            let rise = step[1] * p.body().height;
            self.players[i].height -= rise;
        }
    }

    /// The hand a tip jump of `script` aims (`0x19537c..0x195570`): the
    /// channel's clip ([`toss::JUMP_RECORDS`]) posed at the script's frame
    /// ([`toss::JUMP_FRAMES`], `FUN_0019bda8`) where he stands, its root at
    /// the height the wait left it (actor+0xe4, as `9e`'s aim), facing his
    /// side's way down the court (the operand −1.0; a non-negative one
    /// turns it toward the ball, `FUN_0016f2b0`); the right hand (bone
    /// 0x13) when the pose's flags hold 8, the left (0xf) at 4, else their
    /// midpoint. Without the disc's animations, [`World::tip_hand`].
    fn tip_aim_hand(&self, i: usize, script: usize) -> [f32; 3] {
        let stand_in = self.tip_hand(i);
        let Some(poses) = self.poses.get() else {
            return stand_in;
        };
        let (Some(&record), Some(&frame)) = (
            toss::JUMP_RECORDS.get(script),
            toss::JUMP_FRAMES.get(script),
        ) else {
            return stand_in;
        };
        let p = &self.players[i];
        let feet = [p.position[0], p.height, p.position[1]];
        // `a1 ef`'s third operand, −1.0, is negative (`0x1953f4`): the
        // pose faces his side's way down the court (0x300 side 0, 0x100
        // side 1), not the ball (`FUN_0016f2b0`, a non-negative operand's).
        let place = pose::Place {
            position: feet,
            word: if p.team.min(1) == 1 { 0x100 } else { 0x300 },
        };
        // The model's root at the height the channel's step left it (the
        // wait's last frame, actor+0xe4), as `9e`'s aim poses it.
        let shown = toss::script_frame(
            toss::JUMP_START_FRAMES[script],
            frame,
            f32::from(toss::WAIT_END),
        );
        let root = poses
            .root(pose::Frame {
                record,
                time: shown,
                looping: false,
            })
            .map(|r| r[1]);
        let Some(posed) = jump::aim_pose(poses, record, frame as u8, p.body(), place, root) else {
            return stand_in;
        };
        let right = posed.joints[pose::RIGHT_HAND].position;
        let left = posed.joints[pose::LEFT_HAND].position;
        match poses.state(record, frame as i32) & 0xc {
            8 => right,
            4 => left,
            _ => std::array::from_fn(|k| (right[k] + left[k]) * 0.5),
        }
    }

    /// A tip-off script's `a1 ef 25.0 F -1.0` (`FUN_00194d58`, raw
    /// `0x19537c..0x1956a4`, then `0x195728..0x195784`): the jumper leaves
    /// the floor so that his hand, posed at frame F, meets the ball
    /// [`toss::JUMP_UPDATES`] updates on. The ball's place then is its own
    /// path stepped ahead (`FUN_001537d0`; here its free flight, which the
    /// toss is until the tip); the velocity is that place less the hand's
    /// over the updates, plus half the actor's gravity times them upward
    /// (`0x195618..0x1956a4`), and the jump lasts until he lands
    /// (`FUN_0019bed8` at actor+0x64). The hand is the clip's, posed
    /// ([`World::tip_aim_hand`]).
    fn tip_jump(&mut self, i: usize) {
        let n = toss::JUMP_UPDATES;
        let g_ball = GRAVITY * TICK_SECONDS * TICK_SECONDS;
        let b = self.ball.position;
        let v = self.ball.velocity.map(|c| c * TICK_SECONDS);
        let ahead = [
            b[0] + v[0] * n,
            b[1] + v[1] * n - 0.5 * g_ball * n * n,
            b[2] + v[2] * n,
        ];
        let script = match self.players[i].action {
            Action::TipJump { script, .. } => usize::from(script),
            _ => 0,
        };
        let hand = self.tip_aim_hand(i, script);
        let g = toss::JUMP_GRAVITY;
        if let Action::TipJump { vy, drift, up, .. } = &mut self.players[i].action {
            *drift = [(ahead[0] - hand[0]) / n, (ahead[2] - hand[2]) / n];
            *vy = (ahead[1] - hand[1]) / n + 0.5 * g * n;
            *up = true;
        }
    }

    /// `FUN_0014c858`: the toss leaves for a [`toss::APEX`] apex and comes
    /// down on the centre spot. With the per-update gravity `g`, it rises
    /// for `t_up = sqrt(2 (20 - y) / g)` updates and falls for
    /// `sqrt(2 (20 - r) / g)` to its resting height `r`; the floor speeds
    /// are `-x / T` and `-z / T` over the whole flight `T`, the rise speed
    /// `t_up * g`, all per update. It spins at [`toss::SPIN`] about a
    /// random axis (raw `0x14c8bc..0x14ca6c`): three draws of the shared
    /// generator (`FUN_003a16b8`), each `(d & 0x7fffffff) * 2^-31 - 0.5`,
    /// normalized by the VU0 (here in plain float arithmetic), or
    /// [`toss::SPIN_FALLBACK`] when the vector's length is at most 1e-4.
    /// `FUN_0018af20` for side 0's team, then side 1's (game+0x184,
    /// +0x188): each of its three in turn takes a stand at his tip-off
    /// spot (`FUN_00170608`), the jumpers (actor+0x27c 0 or 3) one of
    /// their two stances by `r & 1` ([`stand::TIP_JUMPER`]), the others
    /// one of six by `r % 6` ([`stand::TIP_OTHERS`]).
    fn tip_stands(&mut self) {
        for team in 0..2 {
            for i in 0..self.players.len() {
                if self.players[i].team.min(1) != team {
                    continue;
                }
                let script = if i == 0 || i == 3 {
                    stand::TIP_JUMPER[(self.rng.next_u32() & 1) as usize]
                } else {
                    stand::TIP_OTHERS[(self.rng.next_u32() % 6) as usize]
                };
                self.start_stand(i, script);
            }
        }
    }

    fn launch_opening_toss(&mut self) {
        let g = GRAVITY * TICK_SECONDS * TICK_SECONDS;
        let [x, y, z] = self.ball.position;
        let rise = toss::APEX - y;
        let up = ((rise + rise) / g).sqrt();
        let fall = toss::APEX - self.ball.radius;
        let down = ((fall + fall) / g).sqrt();
        let k = -1.0 / (down + up);
        let per_update = [x * k, up * g, z * k];
        let draw = |rng: &mut rng::Rng| {
            (rng.next_u32() & 0x7fff_ffff) as f32 * f32::from_bits(0x3000_0000) - 0.5
        };
        let axis = [
            draw(&mut self.rng),
            draw(&mut self.rng),
            draw(&mut self.rng),
        ];
        let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        self.ball.spin_axis = if length <= f32::from_bits(0x38d1_b717) {
            toss::SPIN_FALLBACK
        } else {
            axis.map(|c| c / length)
        };
        self.ball.spin = toss::SPIN;
        self.ball.state = BallState::Loose;
        self.ball.shot = None;
        self.ball.pass = None;
        self.ball.velocity = per_update.map(|v| v * TICK_HZ as f32);
        // Let go free (`FUN_0014c408` -> `FUN_0014f6a0`): ball+0x64 the
        // fall's updates, ball+0x60 from 0.
        self.tip.toss_flight =
            toss::fall_updates(self.ball.position[1], per_update[1], self.ball.radius, g);
        self.tip.toss_flown = 0;
        self.ball.airborne = true;
        self.ball.through = false;
        self.ball.bank = false;
        self.ball.armed = true;
        self.ball.dunked = false;
        self.opening_toss = OpeningToss::Flight;
    }

    /// Authoritative native self-toss trick launch (callback 53, FUN_001741a8/FUN_0014bff8).
    /// Transitions ball to BallState::Pass (state 4) with from == to == player, targeting
    /// the native sampled rig destination over the callback flight duration (e.g. 28 updates for script 69).
    pub(crate) fn self_toss_launch(&mut self, player: usize, script: u16) {
        if self.ball.state != BallState::Held(player) {
            return;
        }
        let Some(cue) = self_toss::cue_for_script(script) else {
            return;
        };
        let p = &self.players[player];
        let from = self.ball.position;
        // Callback 53's target: the hand his clip holds out at the cue's
        // frame, moved by the root's change to it ([`World::toss_hand`];
        // the played capture's script 69 within 0.02); without the disc's
        // animations the fitted displacement.
        let target = if self.poses.get().is_some() {
            self.toss_hand(player, cue.sample_frame.clamp(0, 255) as u8)
        } else {
            self_toss::target_for_player(p.position, p.heading, p.height, script)
        };
        let flight_updates = cue.flight_updates(TICK_HZ as i32);
        let duration = flight_updates as f32 * TICK_SECONDS;
        if cue.bounce {
            if let Some(velocity) =
                cue.bounce_velocity(from, target, self.ball.radius, ball::FLOOR_RESTITUTION)
            {
                if matches!(self.ball.state, BallState::Held(_)) {
                    self.events.push(Event::Launched {
                        from: player,
                        to: player,
                        kick: false,
                        leaper: false,
                    });
                }
                self.ball.throw_with_velocity(
                    from,
                    velocity,
                    duration,
                    Pass {
                        from: player,
                        to: player,
                        tried: u8::MAX,
                        via: ball::Via::Floor,
                        catch: ball::NO_CATCH,
                        since: self.tick,
                    },
                );
            } else {
                return;
            }
        } else {
            if matches!(self.ball.state, BallState::Held(_)) {
                self.events.push(Event::Launched {
                    from: player,
                    to: player,
                    kick: false,
                    leaper: false,
                });
            }
            self.ball.throw(
                from,
                target,
                duration,
                Pass {
                    from: player,
                    to: player,
                    tried: u8::MAX,
                    via: ball::Via::Direct,
                    catch: ball::NO_CATCH,
                    since: self.tick,
                },
            );
        }
        // Callback 53 (`FUN_001741a8`, `0x174b20..0x174b84`): bar the
        // self-tosser's teammates for `flight_updates` and the tosser himself
        // for `flight_updates - 1` (`addiu $v0, $v0, -1` at `0x174b7c`) so he
        // catches his own toss during his own update at the flight's end.
        self.release_bars(player, player, flight_updates);
        self.players[player].barred = (flight_updates - 1).clamp(0, i32::from(u16::MAX)) as u16;
    }

    /// Slot 30 (`FUN_00141d48`): the ball off the rim or the collar bends
    /// the rim on its side ([`rim::Rim::bend`]).
    fn rim_struck(&mut self) {
        self.rims[rim::post_side(self.ball.position[0])].bend();
    }

    fn step_ball(&mut self, held_before: Option<(usize, [f32; 3])>) {
        self.step_ball_with(held_before, &[]);
    }

    fn step_ball_with(&mut self, held_before: Option<(usize, [f32; 3])>, words_before: &[i32]) {
        // The toss's ball+0x60, one an update of its free flight.
        if self.opening_toss == OpeningToss::Flight && self.ball.state == BallState::Loose {
            self.tip.toss_flown += 1;
        }
        self.step_ball_state(held_before, words_before);
        for (surface, speed) in std::mem::take(&mut self.ball.hits) {
            self.events.push(Event::BallHit { surface, speed });
        }
    }

    fn step_ball_state(&mut self, held_before: Option<(usize, [f32; 3])>, words_before: &[i32]) {
        match self.ball.state {
            // `FUN_0014e060`: the ball on whatever clip the holder's channel
            // shows ([`held`]: his gait's dribble, a trick, a shot, a dunk,
            // a lay-up, a pass, a catch row); without the disc's animations
            // the rewrite carries it at his waist.
            BallState::Held(i) => {
                if let Some(at) = self.advanced_ball(i, held_before) {
                    // The toss clip on his upper body holds the ball
                    // ([`advanced`]).
                    let [vx, vz] = self.players[i].velocity();
                    self.ball.position = at;
                    self.ball.velocity = [vx, 0.0, vz];
                } else if !self.place_held_turned(i, held_before, words_before.get(i).copied()) {
                    self.held_anchor = None;
                    self.ball.carry(&self.players[i]);
                }
            }
            BallState::Shot => {
                if self.phase == Phase::Live && self.check_goaltend() {
                    return;
                }
                let rims = self.hoops.map(|h| h.rim);
                let (shot, rim) = self.ball.fly(rims, self.sequence.is_some());
                if rim {
                    self.rim_touched();
                    self.rim_struck();
                }
                if let Some(shot) = shot {
                    if shot.made {
                        let long = shot.points == 2;
                        let basket = match (shot.slam, shot.gamebreaker, shot.layup) {
                            (Some(slam), _, _) => slam,
                            (None, 0, true) => Basket::Layup,
                            (None, 0, false) => Basket::Jumper { long },
                            (None, level, _) => Basket::Gamebreaker {
                                level,
                                long,
                                dunk: false,
                            },
                        };
                        self.score_basket(shot.shooter, basket);
                    } else {
                        self.events.push(Event::RimOut);
                        self.missed_faces(shot.shooter);
                    }
                }
            }
            BallState::Pass => {
                let armed = self.ball.armed;
                self.step_pass();
                if armed && !self.ball.armed && self.ball.state != BallState::Shot {
                    // A pass, or the ball it knocked loose, down through
                    // the ring (`FUN_001515a8`, event 0x55).
                    if !matches!(self.ball.state, BallState::Held(_)) {
                        self.loose_basket();
                        return;
                    }
                }
                // The tip-off is caught: the opening phase ends
                // (`FUN_001415c0`, `FUN_0013e4c8`).
                if self.opening_toss == OpeningToss::Flight
                    && matches!(self.ball.state, BallState::Held(_))
                {
                    self.opening_toss = OpeningToss::None;
                }
            }
            BallState::Loose => {
                // `FUN_0014a968`: a ball nobody holds runs `FUN_0014d1f8`,
                // floor, backboard, collar, rim and net, whatever its state;
                // a rebound (0) that meets the floor or the ceiling is
                // loose (1), on the hoop it stays one (`0x14d72c..0x14d784`).
                let armed = self.ball.armed;
                let contact = self
                    .ball
                    .step(self.hoops.map(|h| h.rim), ball::Step::default());
                if contact.rim {
                    self.rim_touched();
                    self.rim_struck();
                }
                if contact.floor {
                    self.ball.rebound = false;
                }
                // The inbounder fetches the ball ("loose ball", mode 3, from
                // `FUN_0012bc40`): with the disc's animations the restarting
                // side's own tail takes it ([`touch`], `0x15c3c8`; the
                // other side's update leaves a loose ball in phase 6);
                // without them the rewrite's reach stands in.
                if let Phase::DeadBall { team, .. } = self.phase
                    && self.restarting()
                    && self.poses.get().is_none()
                    && let Some(i) = self.catcher(Some(team))
                {
                    self.take_ball(i);
                    self.events.push(Event::Pickup { player: i });
                    return;
                }
                // `FUN_001515a8`'s basket outside a shot (event 0x55).
                if contact.scored && armed && !self.ball.armed {
                    self.loose_basket();
                    return;
                }
                if self.phase == Phase::Live
                    && let Some(i) = self.catcher(None)
                {
                    self.take_ball(i);
                    if self.opening_toss == OpeningToss::Flight {
                        // The tip-off is caught: the opening phase ends
                        // (`FUN_0013ee10`). Nobody rebounded anything.
                        self.opening_toss = OpeningToss::None;
                    }
                    self.events.push(Event::Pickup { player: i });
                }
            }
        }
    }

    /// The nearest player (of `team`, if given) in reach of a loose ball:
    /// low enough to grab, or within reach of a jump.
    fn catcher(&self, team: Option<usize>) -> Option<usize> {
        let b = self.ball.position;
        self.players
            .iter()
            .enumerate()
            .filter(|(_, p)| team.is_none_or(|t| p.team == t))
            // `FUN_0015da28`: a barred actor (+0x1a8) takes nothing; a block
            // jumper's script ([`block`]) takes only the floor's ball.
            .filter(|(_, p)| {
                p.barred == 0
                    && !matches!(p.action, Action::Jumping { block: Some(_), .. } if p.height > 0.0)
            })
            // With the disc's animations the actors' own tests take a loose
            // ball in live play ([`touch`], the dive's [`dive`]); the
            // rewrite's reach stays for its own jump.
            .filter(|(_, p)| {
                team.is_some()
                    || self.poses.get().is_none()
                    || self.opening_toss != OpeningToss::None
                    || matches!(p.action, Action::Jumping { block: None, .. })
            })
            .filter_map(|(i, p)| {
                let (reach, range) = match p.action {
                    Action::None => (
                        tuning::PICKUP_HEIGHT,
                        tuning::PICKUP_RANGE + 0.6 * p.ratings.rebounds,
                    ),
                    Action::Jumping { .. } => (
                        p.ratings.reach + p.height,
                        tuning::PICKUP_RANGE + 0.6 * p.ratings.rebounds,
                    ),
                    _ if p.leaping() => (
                        p.ratings.reach + p.height,
                        tuning::PICKUP_RANGE + 0.6 * p.ratings.rebounds,
                    ),
                    Action::Dive { .. } => (tuning::PICKUP_HEIGHT, tuning::DIVE_PICKUP),
                    _ => return None,
                };
                let d = distance(p.position, [b[0], b[2]]);
                (b[1] < reach && d < range).then_some((i, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// game+0x98 by side: 1 for a side attacking +x, -1 for -x.
    pub(crate) fn sides(&self) -> [i32; 2] {
        [0, 1].map(|team| {
            if self.hoops[target_hoop(team)].rim[0] > 0.0 {
                1
            } else {
                -1
            }
        })
    }

    /// The ball's state as the original's game reads it (ball+0x180,
    /// [`game_phase::ball`]): a pass from its press (`FUN_0014bff8` sets
    /// state 4 with the ball still in the passer's hands), the referee's
    /// toss, a shot that has touched the hoop (6, [`Ball::touched`]) and
    /// its ball come off as a rebound (0, [`Ball::rebound`]) apart from one
    /// let go, knocked away or on the floor (1).
    pub fn native_ball_state(&self) -> i32 {
        use game_phase::ball;
        match self.ball.state {
            BallState::Held(_) if self.windup.is_some() => ball::PASS,
            BallState::Held(_) => ball::HELD,
            BallState::Pass => ball::PASS,
            BallState::Shot if self.ball.touched => ball::RIM,
            BallState::Shot => ball::SHOT,
            BallState::Loose if self.opening_toss == OpeningToss::Flight => ball::TOSS,
            BallState::Loose if self.ball.rebound => ball::REBOUND,
            BallState::Loose => ball::LOOSE,
        }
    }

    /// `FUN_00140558`: live play outside a shot-clock violation's dead-pass wait
    /// (game phases 2..=5 and `game+0x19c == 0`).
    pub fn is_live(&self) -> bool {
        self.game_phase.live() && !self.clock.pass
    }

    /// What the game's phase reads this update ([`game_phase::View`]).
    /// `won`: the game was won before this update.
    fn phase_view(&self, won: bool) -> game_phase::View {
        use game_phase::ball;
        // A basket this update: the hoop posts it, and the net catches
        // the ball (state 5 to 1), after the game's update.
        let scored = self.events.iter().any(|e| matches!(e, Event::Score { .. }));
        let state = match self.native_ball_state() {
            ball::LOOSE if scored => ball::SHOT,
            state => state,
        };
        let holder = self.handler();
        // vt+0x164 (`FUN_0013ecd8`): not passed, shot or on the rim, and
        // the holder not in a shot, dunk or lay-up (`FUN_0016e990`,
        // `FUN_0016e9d0`, `FUN_0016ea40`, `FUN_0016e9e0`).
        let settled = !matches!(state, ball::PASS | ball::SHOT | ball::RIM)
            && holder.is_none_or(|h| {
                !matches!(
                    self.players[h].action,
                    Action::Shooting { .. } | Action::Dunking { .. } | Action::Layup { .. }
                )
            });
        game_phase::View {
            ball: state,
            ball_x: self.ball.position[0],
            ball_y: self.ball.position[1],
            holder: holder.map(|h| (self.players[h].team.min(1), self.players[h].position[0])),
            sides: self.sides(),
            ready: self.restarting() && self.restart_ready(),
            brought_up: self.meter_clock == street::MeterClock::On,
            won,
            settled,
            scripted: self.sequence.is_some(),
            clock_wait: self.clock.loose || self.clock.pass || self.clock.shot,
        }
    }

    /// The game's update (`FUN_0013d868`) for its phase, after the players
    /// and the ball have moved and before the shot clock (vt+0x104) and
    /// the meters (vt+0x174): a restart ends (phase 6 to 4,
    /// `FUN_00140880(0)`) and game+0x4a4 is set here.
    fn step_game_phase(&mut self, won: bool) {
        let view = self.phase_view(won);
        let changes = self.game_phase.update(&view);
        if changes.brought_up {
            self.meter_clock = street::MeterClock::On;
        }
        if changes.restart_over
            && let Phase::DeadBall { team, .. } = self.phase
        {
            self.end_restart(team);
        }
        if changes.celebrate
            && let Some(s) = self.scorer
        {
            self.players[s].celebrate = true;
        }
        if changes.won
            && let Phase::Over { winner } = self.phase
        {
            self.won_celebration(winner);
        }
        if changes.won_update {
            self.won_countdown();
        }
    }

    /// The rewrite's own: a [`World::phase`] set from outside the game's
    /// transitions (a test, a capture's replay, a lesson's staging) takes
    /// the game's phase with it as the transition there would have: a
    /// dead ball is a restart for its team, and live play out of a
    /// restart or a finished game resumes where the ball is.
    fn sync_game_phase(&mut self) {
        use game_phase::phase;
        match self.phase {
            Phase::DeadBall { team, .. } if self.game_phase.phase != phase::RESTART => {
                self.game_phase.start_restart(team);
            }
            Phase::Live
                if matches!(
                    self.game_phase.phase,
                    phase::PREGAME | phase::RESTART | phase::OVER | phase::WON
                ) =>
            {
                if self.opening_toss != OpeningToss::None {
                    self.game_phase.start_tip();
                    return;
                }
                let x = self
                    .handler()
                    .map_or(self.ball.position[0], |h| self.players[h].position[0]);
                let state = self.native_ball_state();
                let sides = self.sides();
                self.game_phase
                    .resume(self.possession.min(1), state, x, sides);
            }
            _ => {}
        }
    }
}

/// Where the inbounder stands: on the baseline beside the basket.
pub fn inbound_spot(rim: [f32; 2]) -> [f32; 2] {
    [43.0_f32.copysign(rim[0]), rim[1] + 4.0]
}

/// Distance between two points on the floor.
pub fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    math::len(a[0] - b[0], a[1] - b[1])
}

pub(crate) fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

pub(crate) fn normalize2(v: [f32; 2]) -> [f32; 2] {
    let n = math::len(v[0], v[1]);
    if n < 1e-6 {
        [1.0, 0.0]
    } else {
        [v[0] / n, v[1] / n]
    }
}

/// Wrap an angle to -pi..=pi.
fn wrap_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let a = (a + PI).rem_euclid(TAU) - PI;
    if a < -PI { a + TAU } else { a }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod played_capture;

#[cfg(test)]
mod row_capture;

/// A stand whose script's first blend has not yet finished, begun from the
/// gait (its `from` a moving row): callback 52 still reads the row it
/// leaves.
/// A stand still in its first blend from a clip no gait row plays (a
/// script's, [`World::clip_at_start`]).
fn stand_blend_from_script(s: &stand::Standing) -> bool {
    let from_script = s.from.is_some_and(|(row, _)| {
        !gait_select::MOVING_ROWS.contains(&row)
            && !gait_select::RECORD_SCRIPTS.iter().any(|r| r.row == row)
            && !stand::STAND_SCRIPTS.iter().any(|t| {
                t.steps.iter().any(|step| {
                    matches!(step, trick::Step::Blend { records, .. } if records.contains(&row))
                })
            })
    });
    from_script && (s.run.tick <= 0 || s.run.blend_counter().is_some())
}

fn stand_blend_from_gait(s: &stand::Standing) -> bool {
    let from_moving = s
        .base
        .or(s.from.map(|(row, _)| row))
        .is_some_and(|row| gait_select::MOVING_ROWS.contains(&row));
    from_moving && (s.run.tick <= 0 || s.run.blend_counter().is_some())
}

/// The clip and start frame of a stand's first blend (its script's
/// `Blend` step), on the record its live hand picks (`f8`), as the
/// script's own blend picks it ([`trick::Run`]).
fn stand_blend_start(s: &stand::Standing) -> Option<(u16, f32)> {
    s.steps().iter().find_map(|step| match *step {
        trick::Step::Blend { start, records, .. } => {
            Some((records[usize::from(s.run.left)], f32::from(start)))
        }
        _ => None,
    })
}

/// A free holder's press that goes in after his locomotion
/// ([`World::buttons`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LatePress {
    /// The pass, `true` from the right stick.
    Pass(bool),
    Shoot,
    /// The block or rebound jump, with the turbos held.
    Jump(u32),
    /// The juke or trick press, with the turbos held.
    Trick(u32),
    /// The swipe (`FUN_0015da28`'s steal press without two turbos).
    Swipe,
    /// A computer screener's pick press off the ball (`0x15b6c0`).
    Pick,
}

#[cfg(test)]
mod live_state_tests {
    use super::*;

    #[test]
    fn native_ball_state_exposes_rim_and_is_live_respects_clock_pass() {
        let mut w = World::new(
            tests::hoops(),
            vec![
                Player::new(0, [10.0, 0.0], 0.0),
                Player::new(1, [-10.0, 0.0], 0.0),
            ],
            Rules::default(),
            7,
        );
        w.ball.state = BallState::Shot;
        w.ball.touched = false;
        assert_eq!(w.native_ball_state(), game_phase::ball::SHOT);
        w.ball.touched = true;
        assert_eq!(w.native_ball_state(), game_phase::ball::RIM);
        assert_eq!(w.native_ball_state(), 6);

        w.game_phase.phase = game_phase::phase::FRONT_COURT;
        w.clock.pass = false;
        assert!(w.is_live());
        w.clock.pass = true;
        assert!(!w.is_live());
        w.clock.pass = false;
        w.game_phase.phase = game_phase::phase::RESTART;
        assert!(!w.is_live());
    }

    #[test]
    fn slam_release_shot_and_score_basket_gate_stats_open() {
        let staged_seq = gamebreaker::Sequence {
            script: 0,
            shooter: 0,
            team: 0,
            level: 2,
            frame: 10,
            held: 0,
            actors: [Some(0), None, None, None, None, None, None],
            native_clocks: [None; 7],
            resume_pending: false,
            finishing: 0,
        };

        // Phases 0 and 9 block release_shot, slam (ATTEMPTS + SLAMS), and score_basket.
        for blocked_phase in [0, 9] {
            let mut w = World::new(
                tests::hoops(),
                vec![
                    Player::new(0, [34.0, 0.0], 0.0),
                    Player::new(1, [-20.0, 0.0], 0.0),
                ],
                Rules::default(),
                7,
            );
            w.phase = Phase::Live;
            w.game_phase.phase = blocked_phase;
            w.ball.hold(0);
            w.release_shot(0, 0);
            w.game_phase.phase = blocked_phase;
            w.ball.hold(0);
            w.slam(0, 0);
            w.game_phase.phase = blocked_phase;
            w.score_basket(0, Basket::Jumper { long: false });
            assert_eq!(w.stats.player(0, stats::ATTEMPTS), 0);
            assert_eq!(w.stats.player(0, stats::SLAMS), 0);
            assert_eq!(w.stats.player(0, stats::POINTS), 0);
            assert_eq!(w.stats.team(0, stats::BIGGEST_LEAD), 0);
        }

        // During a staged sequence: ATTEMPTS (0xa) and POINTS (0) are allowed, while
        // SLAMS (0xe) and BIGGEST_LEAD (0x15) are blocked by FUN_00186fa8.
        let mut w = World::new(
            tests::hoops(),
            vec![
                Player::new(0, [34.0, 0.0], 0.0),
                Player::new(1, [-20.0, 0.0], 0.0),
            ],
            Rules::default(),
            7,
        );
        w.phase = Phase::Live;
        w.game_phase.phase = game_phase::phase::FRONT_COURT;
        w.sequence = Some(staged_seq);
        w.ball.hold(0);
        w.slam(0, 0);
        assert_eq!(w.stats.player(0, stats::ATTEMPTS), 1);
        assert_eq!(w.stats.player(0, stats::SLAMS), 0);
        w.score_basket(0, Basket::Dunk { advanced: false });
        assert_eq!(w.stats.player(0, stats::POINTS), 1);
        assert_eq!(w.stats.team(0, stats::BIGGEST_LEAD), 0);

        // Outside a staged sequence in live play: both SLAMS and BIGGEST_LEAD record.
        w.phase = Phase::Live;
        w.sequence = None;
        w.ball.hold(0);
        w.slam(0, 0);
        assert_eq!(w.stats.player(0, stats::ATTEMPTS), 2);
        assert_eq!(w.stats.player(0, stats::SLAMS), 1);
        w.score_basket(0, Basket::Dunk { advanced: false });
        assert_eq!(w.stats.team(0, stats::BIGGEST_LEAD), 2);
    }

    #[test]
    fn self_toss_launch_emits_launched_for_direct_and_bounce_cues() {
        for script in [69u16, 23u16] {
            let mut w = World::new(
                tests::hoops(),
                vec![
                    Player::new(0, [10.0, 0.0], 0.0),
                    Player::new(1, [-10.0, 0.0], 0.0),
                ],
                Rules::default(),
                7,
            );
            w.ball.hold(0);
            w.ball.position = [10.0, 4.0, 0.0];
            w.self_toss_launch(0, script);
            assert_eq!(w.ball.state, BallState::Pass);
            let launched: Vec<_> = w
                .events
                .iter()
                .filter(|e| matches!(e, Event::Launched { .. }))
                .copied()
                .collect();
            assert_eq!(
                launched,
                vec![Event::Launched {
                    from: 0,
                    to: 0,
                    kick: false,
                    leaper: false,
                }],
                "script {script}"
            );
        }
    }
}
