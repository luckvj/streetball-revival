//! The match's sound effects and crowd, played the way the game plays them:
//! through its AEMS scripts (`street_audio::aems`).
//!
//! The game fires events from an audio listener (vtable `0x45c3a0`) with a
//! position (turned into an angle and a distance from the camera,
//! `0x19ebe0`) and a parameter or two; the scripts in the court's banks pick
//! the sound and steer it. [`fire_events`] is that listener, for the
//! simulation's events; [`Effects`] runs the scripts every 10 ms and owns
//! the voices, which a single audio source ([`SfxBus`]) mixes.
//!
//! | Moment | Event (listener slot) |
//! |---|---|
//! | the court comes alive at the match start | 0x28, then the crowd loop 0x20 |
//! | play starts | sweetener 0x4a kind 14 (slot 40) |
//! | the dribbled ball on the floor (slot 31 from the held ball, `0x14f588`) | 0x3b at the ball by twice its fall |
//! | a slam's shake (callback 27, slot 44) | 0x44 at the dunker, 1000 |
//! | the free ball off the floor / backboard / rim or collar (slots 31, 29, 30, `0x153370`, `0x152148`, `0x152618`, `0x152d9c`) | 0x3b / 0x36 / 0x44 at the ball, by the speed it lost |
//! | the free ball through the net (slot 37, `0x153754`) | 0x3e at the ball |
//! | a dunker takes hold of the rim / lets go (slots 42, 43) | 0x43 / 0x45 at the hoop |
//! | any take of the ball: a catch, a steal, a rebound, a pickup (slot 24, the take's tail `0x14d160`) | 0x3a at the ball |
//! | a knock that is no block (slot 21, `FUN_0014c408`, the game live) | 0x38 at the ball |
//! | a pass pressed | nothing: the pass class `0x3c6500` dispatches to slot 9, an empty handler (`0x142ff8`) |
//! | a ball thrown from the hands (`FUN_0014c0c0`, slot 18, `0x1a5f48`) | sweetener 0x4a 0 at the ball; a kick pass the ball contact 0x38; to an alley-oop flier, the block flag (+0x2c) |
//! | a jump shot / a lay-up launched (`0x14aaf8` posts slot 11 with the ball's kind 2 / 5) | the long-flight whoosh 0x3f / sweetener 0x4a 6; the block flag cleared |
//! | a dunker or flier leaving the floor (the `9e` jump, slot 4, `0x1a4928`) | exertion 0x50 every other time; a flier sweetener 0x4a 10 at the ball, a dunk the block flag and, finished at level 2 or more, sweetener 0x4a 13 at the ball |
//! | a basket | 0x3e at the ball (slot 26), with its HUD and crowd |
//! | a player's head into the board, rising (slot 75, `FUN_001389a8`) | 0x36 at him |
//! | a passout off the board or a defender's head goes on to its second leg (slot 39, `FUN_00148378`) | 0x40 at the ball (word 1 off the board, 0 off a head), the crowd's 0x25 |
//! | a basket (slot 26, `0x1a3b10`) | a dunk's or alley-oop's (outside a gamebreaker) 0x48 at the ball by the finish (100..900); HUD 9, or the win/loss sting at the game's end; 0x3e at the ball; the crowd's 0x27 by the shooter's side |
//! | a block (slot 16, `0x1a4ce8`) | 0x39 (whether the blocker holds the ball), with the block flag sweetener 0x4a 3, crowd 0x27, exertion |
//! | a steal or counter (slot 15, `0x1a63e0`) | crowd 0x27, 0x49 |
//! | the tip-off caught from the referee's toss (slot 22, `0x1a5d10`: ball state 7) | crowd 0x25 |
//! | a block jump's take-off | exertion every other time, counted with the shots' (slot 6) |
//! | a swing: a block jumper's hands first short of the ball, once a jump, or a swipe's strip knocking it loose | sweetener 0x4a 11 at the swinger (slot 7) |
//! | a reach for the ball: a swipe, or the counter stance | sweetener 0x4a 12, every other time an exertion (slot 8) |
//! | a dunk let go at the rim | exertion (slot 12, `0x1a4640`) |
//! | a pick or a trick counter knocks a player off balance | body 0x4f 0 at the one knocked (slot 74) |
//! | a faked-out defender is knocked down | body 0x4f at the one knocked (slot 74): kind 0 a stagger, kind 1 the fall (`FUN_001a5288`'s knock level − 1; a fall adds sweetener 5) |
//! | an ordinary player's animated joint 10 crosses the floor threshold | body 0x4f kind 2 by the joint's drop, crowd 0x29, exertion (slot 76); scripted presentation suppresses the observer |
//! | a trick of level 1..3 | sweetener 0x4a kind 7 + level and, for four players' own moves, the signature 0x47 (slot 2); HUD 0x4d kind 4, and when it faked a defender out the crowd's 0x29 and a taunt (slot 13, `0x1a5a78`) |
//! | a meter fills | HUD 0x4d kind 2 (12 at level 2), the loop 0x22 (slot 66) |
//! | a gamebreaker goes up | a staged Level 2 transition 0x4c 3; else the loop 0x21 and 0x4c 1 (slot 64) |
//! | a gamebreaker scores | a staged Level 2's jump shot crowd 0x41 1, else crowd 0x3d (1 for a staged Level 2) (slot 26) |
//! | a meter is pocketed / cancelled | HUD 0x4d kind 16 / crowd 0x3d; the loop 0x22 stops (slots 70, 71) |
//! | a big trick bonus | HUD 0x4d kind 6 (over 5,000) or 7 (over 12,000) (slot 68) |
//! | a move asks more of the bar than its player has (the "no turbo" message `0x3c6520`) | HUD 0x4d kind 5 (slot 10) |
//! | the shot clock's last seconds | HUD 0x4d kind 10 (slot 48), the violation kind 11 (slot 52) |
//! | a basket | HUD 0x4d kind 9 (slot 26) |
//! | an instant replay | transition 0x4c, the loop 0x23 (slots 58, 59) |
//!
//! The players talk (event 0x1f, a line of their voice by category, posted
//! through the speech manager, `audio::SpeechManager`): a trick (3), a
//! block (9), a steal (10), a jump shot's launch (14), a rebound pickup (0,
//! or every other time 1 from a teammate), a teammate's dunk (5), the shot
//! clock at 5 seconds (2) and at 21 (7, the defence, half the time), a
//! violation (4 and 8 in turn), the computer's pick (6, the offence's third
//! player, slot 72). Each raw `jal 0x1ad068` site names its
//! masks; none has a caller-side chance except the 21-second call's
//! `rand() & 1`.
//!
//! Panning: an angle of 0 is straight ahead and grows to the left.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};

use bevy::{
    audio::{
        AddAudioSource, AudioPlayer, ChannelCount, Decodable, PlaybackSettings, SampleRate, Source,
        Volume,
    },
    prelude::*,
};
use street_audio::{
    aems::{Engine, EventMap, Mixer, Program, Sound, TICK_MS, VoiceParams},
    bank::Bank,
    courts, schl, speech,
};
use street_sim::{BallState, Basket, Event, Phase};

use crate::{
    Screen,
    audio::AudioSettings,
    game::{Paused, Replay, Sim, TickEvents},
    setup::{Disc, MatchSetup},
    story,
    view::SidelineCamera,
};

/// The output rate of the mix.
const RATE: u32 = 48_000;
/// Frames rendered per lock of the bus.
const BLOCK: usize = 256;
/// Frames a playing voice's gain change ramps over (`MIXI_interpolatemix`'s
/// 0x10 samples, from `SNDMIXI_volramp`).
const GAIN_RAMP: u32 = 16;

/// The game's default mix (`0x1a2340`), percent of the effects volume, by
/// AEMS global: crowd (bank, stream), player speech, crowd reactions,
/// effects, gamebreaker, environment.
const GLOBALS: [i32; 7] = [54, 40, 88, 90, 87, 86, 60];

/// The front end's: global 1 is its effects, 69 (`0x19df08`).
const FE_GLOBALS: [i32; 2] = [0, 69];

/// Loop 0x24's message (`FUN_0019ee90` mode 0 stores it at `0x4baf6c`):
/// `audio_aems_sfx_ducking` 38, `audio_aems_crowd_ducking` 40 and
/// `audio_aems_plyr_spch_ducking` 25 (`0x3e99b0`, `0x3e99d0`, `0x3e99f0`,
/// registered at `0x1a25fc`, `0x1a2638`, `0x1a265c`).
pub const COMMENTATOR_DUCK_MESSAGE: [i32; 4] = [ev::COMMENTATOR_DUCK, 38, 40, 25];

/// The events, by number.
pub(crate) mod ev {
    /// Sneaker squeaks (slot 77): the shared one and the court's own.
    pub const SQUEAK: i32 = 0x3c;
    pub const COURT_STEP: i32 = 0x46;
    /// A player's own line: `[angle, distance, stream]` (`0x1ac9f8`).
    pub const SPEECH: i32 = 0x1f;
    pub const CROWD_LOOP: i32 = 0x20;
    pub const GAMEBREAKER_LOOP: i32 = 0x21;
    pub const READY_LOOP: i32 = 0x22;
    pub const REPLAY_LOOP: i32 = 0x23;
    /// The commentator's duck (`0x1ac9f8` starts it as a line plays,
    /// `0x1acf58` releases it as the stream ends): the crowd banks' mixer
    /// (module 62793 of `CRD_*.ABK`, nodes 0x9f551/0x9f552/0xaf535) and the
    /// courts' ambience (module 14922) take its three percents.
    pub const COMMENTATOR_DUCK: i32 = 0x24;
    /// The crowd's calls through `FUN_001a75a8` (`[event, leads]`): 0x25
    /// a cheer (the tip-off, a passout's bounce), 0x27 a cheer for a basket, a block, a
    /// steal or a rebound, 0x29 a gasp (a fall, a trick landing).
    pub const TIP_CROWD: i32 = 0x25;
    pub const CROWD_CALL: i32 = 0x27;
    pub const COURT: i32 = 0x28;
    pub const FALL_CROWD: i32 = 0x29;
    /// The backboard by speed (slot 29); a body against the rim (slot 75).
    pub const BOARD: i32 = 0x36;
    /// A hand on the ball: a catch (slot 21), a swat.
    pub const HIT: i32 = 0x38;
    /// A block (slot 16, `0x1a4ce8`).
    pub const BLOCK: i32 = 0x39;
    /// A rebound (slot 24).
    pub const REBOUND: i32 = 0x3a;
    pub const CROWD: i32 = 0x3d;
    pub const NET: i32 = 0x3e;
    /// A jump shot's long flight (slot 11, `0x1a4738`).
    pub const LOB: i32 = 0x3f;
    /// A passout's bounce on to its second leg (slot 39, `0x1a5d50`).
    pub const PASSOUT: i32 = 0x40;
    pub const CROWD_BIG: i32 = 0x41;
    /// A dunker's hands on the rim (slot 42).
    pub const RIM_HOLD: i32 = 0x43;
    /// The rim or collar by speed (slot 30); the dribble (slot 44).
    pub const BOUNCE: i32 = 0x44;
    /// A dunker letting go of the rim (slot 43).
    pub const RIM_RELEASE: i32 = 0x45;
    /// The floor by speed (slot 31).
    pub const FLOOR: i32 = 0x3b;
    pub const DUNK_CROWD: i32 = 0x48;
    /// A steal (slot 15, `0x1a63e0`).
    pub const STEAL: i32 = 0x49;
    pub const SWEETENER: i32 = 0x4a;
    /// A body against a body (slot 74) or the floor (slot 76): `[angle,
    /// distance, intensity, kind]`.
    pub const BODY: i32 = 0x4f;
    pub const TRANSITION: i32 = 0x4c;
    pub const HUD: i32 = 0x4d;
    /// A signature player's own sound (`[angle, kind]`): slots 2, 4, 11.
    pub const SIGNATURE: i32 = 0x47;
    pub const EXERTION: i32 = 0x50;
    /// A staged gamebreaker's cue (`[parameter]`, a running script of kind
    /// 1): its jump shot's launch and a take-off (1), a throw from 9 or
    /// more up (2).
    pub const STAGED_CUE: i32 = 0x51;
}

// ---------------------------------------------------------------------------
// The mix

/// What a voice plays.
enum Src {
    /// A bank sound, interleaved, with its loop in frames.
    Pcm {
        data: Arc<[f32]>,
        channels: usize,
        looping: Option<(usize, usize)>,
    },
    /// A crowd stream, decoded as it plays.
    Stream {
        reader: schl::Reader,
        channels: usize,
        #[cfg(test)]
        bank: usize,
        #[cfg(test)]
        offset: u32,
    },
}

enum Cmd {
    Start {
        id: u32,
        src: Src,
        rate: u32,
        params: VoiceParams,
    },
    Update(u32, VoiceParams),
    Stop(u32),
    StopAll,
}

/// Upper bound on buffered audio commands when no audio consumer drains the bus.
const MAX_BUS_COMMANDS: usize = 2048;
/// Upper bound on tracked active voices when no audio consumer reports finishes.
const MAX_ALIVE_VOICES: usize = 256;

/// The mailbox between the scripts and the audio thread.
#[derive(Default)]
struct Bus {
    commands: VecDeque<Cmd>,
    /// Voice, milliseconds played.
    progress: Vec<(u32, u32)>,
    finished: Vec<u32>,
}

impl Bus {
    fn push(&mut self, cmd: Cmd, mut alive: Option<&mut HashMap<u32, (u32, u32)>>) {
        if matches!(cmd, Cmd::StopAll) {
            self.commands.clear();
            self.commands.push_back(cmd);
            if let Some(alive) = alive {
                alive.clear();
            }
            return;
        }
        while self.commands.len() >= MAX_BUS_COMMANDS {
            if let Some(Cmd::Start { id, .. }) = self.commands.pop_front()
                && let Some(alive) = alive.as_deref_mut()
            {
                alive.remove(&id);
            }
        }
        self.commands.push_back(cmd);
    }
}

/// The match's effects mix, as an audio source.
#[derive(Asset, TypePath, Clone)]
pub struct SfxBus(Arc<Mutex<Bus>>);

struct Voice {
    id: u32,
    src: Src,
    /// Source frames per output frame.
    step: f64,
    /// Position in source frames; for streams, the fraction past `cur`.
    pos: f64,
    prev: [f32; 2],
    cur: [f32; 2],
    gains: [f32; 2],
    /// The gains a change ramps from, and the frames of the ramp left.
    ramp_from: [f32; 2],
    ramp_left: u32,
    rate: u32,
    pitch: f32,
    played: u64,
    done: bool,
}

impl Voice {
    fn new(id: u32, src: Src, rate: u32, params: VoiceParams) -> Self {
        let mut v = Voice {
            id,
            src,
            step: 0.0,
            pos: 0.0,
            prev: [0.0; 2],
            cur: [0.0; 2],
            gains: [0.0; 2],
            ramp_from: [0.0; 2],
            ramp_left: 0,
            rate: rate.max(1),
            pitch: 1.0,
            played: 0,
            done: false,
        };
        v.set(params);
        if let Src::Stream { .. } = v.src {
            v.cur = v.read_stream().unwrap_or([0.0; 2]);
        }
        v
    }

    fn set(&mut self, p: VoiceParams) {
        self.pitch = p.rate().clamp(0.05, 8.0);
        self.step = f64::from(self.rate) * f64::from(self.pitch) / f64::from(RATE);
        // Equal power, full on both sides at the centre.
        let g = p.gain();
        let a = (p.pan().clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let sqrt2 = std::f32::consts::SQRT_2;
        let gains = [
            g * (a.cos() * sqrt2).min(1.0),
            g * (a.sin() * sqrt2).min(1.0),
        ];
        // A playing voice's change ramps over GAIN_RAMP frames, as the
        // sound driver's `SNDMIXI_volramp` mixes a changed volume
        // (`MIXI_interpolatemix` over 0x10 samples) rather than jump to it:
        // a jump every update is a buzz under a loud, moving sound.
        if self.played > 0 && gains != self.gains {
            self.ramp_from = self.gain_now();
            self.ramp_left = GAIN_RAMP;
        }
        self.gains = gains;
    }

    /// The gains this frame, partway through a ramp.
    fn gain_now(&self) -> [f32; 2] {
        if self.ramp_left == 0 {
            return self.gains;
        }
        let t = 1.0 - self.ramp_left as f32 / GAIN_RAMP as f32;
        [
            self.ramp_from[0] + (self.gains[0] - self.ramp_from[0]) * t,
            self.ramp_from[1] + (self.gains[1] - self.ramp_from[1]) * t,
        ]
    }

    fn read_stream(&mut self) -> Option<[f32; 2]> {
        let Src::Stream {
            reader, channels, ..
        } = &mut self.src
        else {
            return None;
        };
        let l = f32::from(reader.next()?) / 32768.0;
        let r = if *channels >= 2 {
            reader.next().map_or(l, |v| f32::from(v) / 32768.0)
        } else {
            l
        };
        for _ in 2..*channels {
            reader.next();
        }
        Some([l, r])
    }

    /// The next output frame, before gains.
    fn frame(&mut self) -> [f32; 2] {
        self.played += 1;
        match &self.src {
            Src::Pcm {
                data,
                channels,
                looping,
            } => {
                if *channels == 0 || !self.pos.is_finite() {
                    self.done = true;
                    return [0.0; 2];
                }
                let ch = *channels;
                let frames = data.len() / ch;
                if frames == 0 {
                    self.done = true;
                    return [0.0; 2];
                }
                // The loop's end is the last frame it plays (the header's
                // 0x87, one under the sample count for a whole-clip loop);
                // the loop's start follows it.
                let looped = looping
                    .filter(|&(start, end)| end >= start && start < frames)
                    .map(|(start, end)| (start, end.min(frames - 1)));
                let (i, next) = if let Some((start, end)) = looped {
                    let length = (end - start + 1) as f64;
                    if self.pos >= (end + 1) as f64 {
                        self.pos = start as f64 + (self.pos - start as f64).rem_euclid(length);
                    }
                    let i = (self.pos as usize).min(end);
                    (i, if i >= end { start } else { i + 1 })
                } else {
                    let i = self.pos as usize;
                    if i >= frames {
                        self.done = true;
                        return [0.0; 2];
                    }
                    (i, (i + 1).min(frames - 1))
                };
                let t = (self.pos - i as f64) as f32;
                let at = |k: usize, c: usize| data[(k.min(frames - 1)) * ch + c.min(ch - 1)];
                let out = [
                    at(i, 0) + (at(next, 0) - at(i, 0)) * t,
                    at(i, 1) + (at(next, 1) - at(i, 1)) * t,
                ];
                self.pos += self.step;
                out
            }
            Src::Stream { .. } => {
                self.pos += self.step;
                while self.pos >= 1.0 {
                    self.pos -= 1.0;
                    self.prev = self.cur;
                    match self.read_stream() {
                        Some(f) => self.cur = f,
                        None => {
                            self.done = true;
                            return [0.0; 2];
                        }
                    }
                }
                let t = self.pos as f32;
                [
                    self.prev[0] + (self.cur[0] - self.prev[0]) * t,
                    self.prev[1] + (self.cur[1] - self.prev[1]) * t,
                ]
            }
        }
    }
}

pub struct SfxSource {
    bus: Arc<Mutex<Bus>>,
    voices: Vec<Voice>,
    block: Vec<f32>,
    at: usize,
}

impl SfxSource {
    fn render(&mut self) {
        if let Ok(mut bus) = self.bus.lock() {
            for cmd in bus.commands.drain(..) {
                match cmd {
                    Cmd::Start {
                        id,
                        src,
                        rate,
                        params,
                    } => self.voices.push(Voice::new(id, src, rate, params)),
                    Cmd::Update(id, p) => {
                        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
                            v.set(p);
                        }
                    }
                    Cmd::Stop(id) => self.voices.retain(|v| v.id != id),
                    Cmd::StopAll => self.voices.clear(),
                }
            }
            bus.progress.clear();
            for v in &self.voices {
                let ms = v.played * 1000 / u64::from(RATE);
                bus.progress
                    .push((v.id, ms.min(u64::from(u32::MAX)) as u32));
            }
        }
        self.block.clear();
        self.block.resize(BLOCK * 2, 0.0);
        for v in &mut self.voices {
            for f in 0..BLOCK {
                if v.done {
                    break;
                }
                let [l, r] = v.frame();
                let gains = v.gain_now();
                v.ramp_left = v.ramp_left.saturating_sub(1);
                self.block[2 * f] += l * gains[0];
                self.block[2 * f + 1] += r * gains[1];
            }
        }
        for s in &mut self.block {
            *s = s.clamp(-1.0, 1.0);
        }
        if self.voices.iter().any(|v| v.done) {
            let done: Vec<u32> = self
                .voices
                .iter()
                .filter(|v| v.done)
                .map(|v| v.id)
                .collect();
            self.voices.retain(|v| !v.done);
            if let Ok(mut bus) = self.bus.lock() {
                bus.finished.extend(done);
            }
        }
        self.at = 0;
    }
}

impl Drop for SfxSource {
    fn drop(&mut self) {
        if !self.voices.is_empty()
            && let Ok(mut bus) = self.bus.lock()
        {
            bus.finished.extend(self.voices.iter().map(|v| v.id));
        }
    }
}

impl Iterator for SfxSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at >= self.block.len() {
            self.render();
            for f in self.block.as_chunks_mut::<2>().0 {
                *f = crate::audio::mono(f[0], f[1]);
            }
        }
        let s = self.block[self.at];
        self.at += 1;
        Some(s)
    }
}

impl Source for SfxSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).expect("non-zero")
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).expect("non-zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for SfxBus {
    type Decoder = crate::audio::Resampled<SfxSource>;

    fn decoder(&self) -> Self::Decoder {
        crate::audio::Resampled::new(SfxSource {
            bus: self.0.clone(),
            voices: Vec::new(),
            block: Vec::new(),
            at: 0,
        })
    }
}

// ---------------------------------------------------------------------------
// The scripts

/// A loaded bank's sounds, by engine slot.
struct BankAudio {
    bank: Bank,
    /// The `.AST` the bank streams from.
    ast: Option<Arc<[u8]>>,
    clips: HashMap<u16, (Arc<[f32]>, usize, u32, Option<(usize, usize)>)>,
}

/// The voices as the scripts see them.
struct Link<'a> {
    banks: &'a mut Vec<Option<BankAudio>>,
    bus: &'a Mutex<Bus>,
    /// Voice, (ms played, ms left).
    alive: &'a mut HashMap<u32, (u32, u32)>,
    next: &'a mut u32,
}

impl Mixer for Link<'_> {
    fn start(&mut self, bank: usize, sound: Sound, params: VoiceParams) -> Option<u32> {
        let b = self.banks.get_mut(bank)?.as_mut()?;
        let (src, rate, length) = match sound {
            Sound::Bank(i) => {
                if !b.clips.contains_key(&i) {
                    let clip = b.bank.clip(usize::from(i)).ok()?;
                    let data: Arc<[f32]> = clip
                        .samples
                        .iter()
                        .map(|&s| f32::from(s) / 32768.0)
                        .collect();
                    let looping = clip.looping.map(|(a, e)| (a as usize, e as usize));
                    b.clips.insert(
                        i,
                        (data, usize::from(clip.channels.max(1)), clip.rate, looping),
                    );
                }
                let (data, channels, rate, looping) = b.clips.get(&i)?.clone();
                let ms = (data.len() / channels) as u64 * 1000 / u64::from(rate.max(1));
                let length = if looping.is_some() {
                    u32::MAX
                } else {
                    ms as u32
                };
                (
                    Src::Pcm {
                        data,
                        channels,
                        looping,
                    },
                    rate,
                    length,
                )
            }
            Sound::Stream { offset, looping } => {
                let ast = b.ast.clone()?;
                let stream = schl::Stream::at(&ast, offset as usize).ok()?;
                let (rate, channels) =
                    (stream.patch.rate, usize::from(stream.patch.channels.max(1)));
                let reader = schl::Reader::new(ast, stream, looping);
                (
                    Src::Stream {
                        reader,
                        channels,
                        #[cfg(test)]
                        bank,
                        #[cfg(test)]
                        offset,
                    },
                    rate,
                    u32::MAX,
                )
            }
        };
        *self.next = self.next.wrapping_add(1).max(1);
        let id = *self.next;
        self.bus.lock().ok()?.push(
            Cmd::Start {
                id,
                src,
                rate,
                params,
            },
            Some(self.alive),
        );
        while self.alive.len() >= MAX_ALIVE_VOICES {
            let Some(&oldest) = self
                .alive
                .keys()
                .max_by_key(|&&voice| id.wrapping_sub(voice))
            else {
                break;
            };
            self.alive.remove(&oldest);
        }
        self.alive.insert(id, (0, length));
        Some(id)
    }

    fn update(&mut self, voice: u32, params: VoiceParams) {
        if let Ok(mut bus) = self.bus.lock() {
            bus.push(Cmd::Update(voice, params), Some(self.alive));
        }
    }

    fn stop(&mut self, voice: u32) {
        self.alive.remove(&voice);
        if let Ok(mut bus) = self.bus.lock() {
            bus.push(Cmd::Stop(voice), Some(self.alive));
        }
    }

    fn position(&mut self, voice: u32) -> Option<(u32, u32)> {
        self.alive.get(&voice).copied()
    }
}

/// The match's AEMS runtime and its voices.
#[derive(Resource)]
pub struct Effects {
    engine: Engine,
    banks: Vec<Option<BankAudio>>,
    bus: Arc<Mutex<Bus>>,
    alive: HashMap<u32, (u32, u32)>,
    next: u32,
    /// Milliseconds of real time not yet run.
    pending: f64,
    /// Handles of the looping events (crowd, gamebreaker, ready, replay).
    loops: HashMap<i32, i32>,
    /// What the listener remembers between ticks.
    replaying: bool,
    /// Play has started (the intro is over).
    started: bool,
    /// `CROWD_LOOP` was started but has not yet received an AEMS tick.
    /// The intro normally separates its start and release; a skipped intro
    /// can reach both callbacks in one frame.
    court_start_pending: bool,
    shot_clock: i32,
    /// Each player's grunt voice (`0x1a8288`).
    pub(crate) voices: Vec<i32>,
    /// Each player's shoe weight flag (`0x1a7560`: `weight_lb > 200`,
    /// independent of gender).
    pub(crate) heavy_shoes: Vec<bool>,
    /// Each player's speaking voice (`0x1acb68`).
    speakers: Vec<Option<u16>>,
    /// Each player's signature bit (`0x1a7800`: his record's id 145..151,
    /// [`signature_bit`]), for the signature sound 0x47.
    pub(crate) signatures: Vec<u8>,
    /// Milliseconds of play run so far.
    clock: f64,
    /// The tip-off's catch has been heard (slot 22).
    tipped: bool,
    /// Alternations the listener keeps: [1] the violations' line
    /// (`DAT_003ea248`, which the PS2 keeps for the session; the rewrite per
    /// match). [0] is unused since the rebound's turn moved to the speech
    /// manager.
    turns: [u32; 2],
    /// The listener's grunt count (+0x70), shared by the shots (slot 4,
    /// `0x1a4928`) and the block take-offs (slot 6, `0x1a4c58`): they grunt
    /// on its odd values.
    exertions: u32,
    /// The reaches' own count (`0x4bb2d0`, slot 8 `0x1a60f0`).
    reaches: u32,
    /// The listener's +0x2c: set at a dunker's take-off (slot 4) and by a
    /// throw to an alley-oop flier (slot 18), cleared by a jump shot's or
    /// lay-up's launch (slot 11); a block (slot 16) plays sweetener 3 on it
    /// and clears it.
    block_flag: bool,
    /// The listener's +8: the gamebreaker going up is a staged Level 2
    /// (slot 64 sets it, `0x1a31e8`, and clears it for any other,
    /// `0x1a3250`); its basket's crowd reads it (`0x1a41e4..0x1a4298`).
    level2: bool,
    /// The listener's +0x10..+0x18: whether each team's last full meter
    /// (`GamebreakerReady`, `0x1a3784`) was Level 2, so `MeterDropped`
    /// (`0x1a3354`) plays HUD kind `0x13` instead of `3` after the sim has
    /// already cleared `pocketed`.
    ready_level2: [bool; 2],
    /// The listener's +0x28: the side with an active gamebreaker shot, so
    /// a missed (`RimOut`) or blocked (`Block`) gamebreaker stops loop
    /// `0x21` and settles `READY_LOOP` / speech (`0x1a6b80`).
    breaking: Option<usize>,
    /// Effects level the globals were set for, and the percents they take.
    level: u8,
    percents: &'static [i32],
    /// The staged gamebreaker whose sound commands have fired, and up to
    /// which frame.
    staged: Option<(usize, u32)>,
}

impl Effects {
    fn link(&mut self) -> (&mut Engine, Link<'_>) {
        (
            &mut self.engine,
            Link {
                banks: &mut self.banks,
                bus: &self.bus,
                alive: &mut self.alive,
                next: &mut self.next,
            },
        )
    }

    /// Fires event `msg[0]` with `msg[1..]`.
    pub fn fire(&mut self, msg: &[i32]) -> Option<i32> {
        let (engine, mut link) = self.link();
        engine.fire(msg, &mut link)
    }

    /// Staged AEMS commands pass through the same parameter routing as
    /// FUN_0019ed30. Their opcode alone is not a ball or sound category.
    fn staged_sound(&mut self, sound: street_assets::timeline::Sound, angle: i32, distance: i32) {
        let event = i32::from(sound.event);
        let (level, parameter, extra) = (sound.intensity, sound.parameter, sound.extra);
        let message = match event {
            0x21 => {
                self.start_loop(&[event, parameter]);
                return;
            }
            0x25 | 0x26 | 0x29 | 0x35 => vec![event],
            0x27 | 0x3d | 0x41 | 0x4c | 0x51 => vec![event, parameter],
            0x28 => vec![event, level],
            0x2a | 0x32 => vec![event, angle],
            0x2b | 0x2f | 0x30 | 0x31 | 0x34 | 0x3a | 0x3e | 0x3f => vec![event, angle, distance],
            0x2c..=0x2e => vec![event, angle, parameter, extra],
            0x1f | 0x36 | 0x38 | 0x44 | 0x45 | 0x4e | 0x50 => vec![
                event,
                angle,
                distance,
                if matches!(event, 0x1f | 0x50) {
                    parameter
                } else {
                    level
                },
            ],
            0x33 => vec![event, angle, distance, parameter, extra],
            0x39 | 0x3c | 0x46 | 0x49 | 0x4a | 0x4f => {
                vec![event, angle, distance, level, parameter]
            }
            0x3b => vec![event, angle, distance, level.saturating_mul(4).min(1000)],
            0x40 => vec![event, angle, level, parameter],
            0x42 | 0x43 | 0x48 => vec![event, angle, level],
            0x47 => vec![event, angle, parameter],
            0x4d => vec![event, parameter, extra],
            _ => return,
        };
        self.fire(&message);
    }

    /// Starts a looping event (`0x19ee90`, mode 0); restarting replaces it.
    fn start_loop(&mut self, msg: &[i32]) {
        self.stop_loop(msg[0]);
        if let Some(h) = self.fire(msg) {
            self.loops.insert(msg[0], h);
        }
    }

    /// `FUN_0019ee90(aems, 0, 0x24)`: the commentator's duck. Mode 0 keeps
    /// the new handle over a running one without releasing it (its modules
    /// belong to other events, so a handle holds nothing of its own).
    pub fn duck_for_commentary(&mut self) {
        if let Some(h) = self.fire(&COMMENTATOR_DUCK_MESSAGE) {
            self.loops.insert(ev::COMMENTATOR_DUCK, h);
        }
    }

    /// `FUN_0019ee90(aems, 1, 0x24)`: released with the message it was
    /// started with, which writes the percents again before the release
    /// triggers.
    pub fn commentary_over(&mut self) {
        if let Some(h) = self.loops.remove(&ev::COMMENTATOR_DUCK) {
            let (engine, mut link) = self.link();
            engine.release(h, &COMMENTATOR_DUCK_MESSAGE, &mut link);
        }
    }

    /// Whether the commentator's duck is held.
    pub fn ducked_for_commentary(&self) -> bool {
        self.loops.contains_key(&ev::COMMENTATOR_DUCK)
    }

    /// Releases a looping event (`0x19ee90`, mode 1).
    fn stop_loop(&mut self, event: i32) {
        if let Some(h) = self.loops.remove(&event) {
            let (engine, mut link) = self.link();
            engine.release(h, &[event], &mut link);
        }
    }

    fn set_volumes(&mut self, settings: &AudioSettings) {
        self.level = settings.effects;
        // The game's volume option is 0..0x7fff; ours follow the same
        // curve as the rest of the mix.
        let option = (32767.0 * crate::audio::gain(settings.effects)) as i32;
        let speech = (32767.0 * crate::audio::gain(settings.speech)) as i32;
        for (g, &pct) in self.percents.iter().enumerate() {
            let base = if g == 2 && self.percents.len() > 2 {
                speech
            } else {
                option
            };
            self.engine.set_global(g, base * pct / 100);
        }
    }

    /// Runs the scripts for `ms` of time.
    fn run(&mut self, ms: f64) {
        self.clock += ms;
        self.pending = (self.pending + ms).min(f64::from(TICK_MS) * 10.0);
        // What the audio thread has played and finished.
        if let Ok(mut bus) = self.bus.lock() {
            for id in bus.finished.drain(..) {
                self.alive.remove(&id);
            }
            for &(id, played) in &bus.progress {
                if let Some(a) = self.alive.get_mut(&id) {
                    let total = a.0.saturating_add(a.1);
                    *a = (played, total.saturating_sub(played));
                }
            }
        }
        while self.pending >= f64::from(TICK_MS) {
            self.pending -= f64::from(TICK_MS);
            let (engine, mut link) = self.link();
            engine.tick(&mut link);
            self.court_start_pending = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Loading and running

pub struct SfxPlugin;

impl Plugin for SfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<SfxBus>()
            .add_systems(Startup, load_menu_sfx.after(crate::audio::load_front_end))
            .add_systems(OnEnter(Screen::Boot), start_boot_sfx)
            .add_systems(OnEnter(Screen::Loading), start_loading_sfx)
            .add_systems(OnEnter(Screen::Menu), start_menu_sfx)
            .add_systems(OnEnter(Screen::Lobby), start_lobby_sfx)
            // The load back to the front end is a front-end screen: its
            // transition's sound plays there.
            .add_systems(OnEnter(Screen::Returning), start_return_sfx)
            .add_systems(OnEnter(Screen::Playing), start_playing_menu_sfx)
            .add_systems(OnExit(Screen::Boot), detach_menu_sfx)
            .add_systems(OnExit(Screen::Loading), detach_menu_sfx)
            .add_systems(OnExit(Screen::Menu), detach_menu_sfx)
            .add_systems(OnExit(Screen::Lobby), detach_menu_sfx)
            .add_systems(OnExit(Screen::Returning), detach_menu_sfx)
            .add_systems(OnExit(Screen::Playing), detach_menu_sfx)
            .add_systems(
                Update,
                run_menu_sfx.run_if(|s: Res<State<Screen>>| {
                    matches!(
                        s.get(),
                        Screen::Boot
                            | Screen::Loading
                            | Screen::Menu
                            | Screen::Lobby
                            | Screen::Returning
                            | Screen::Playing
                    )
                }),
            )
            .add_systems(OnEnter(Screen::Playing), start_match)
            .add_systems(OnExit(Screen::Playing), end_match)
            .add_systems(
                FixedUpdate,
                fire_events
                    .after(crate::game::SimStep)
                    .run_if(in_state(Screen::Playing))
                    .run_if(|p: Res<Paused>| !p.on),
            )
            .add_systems(
                PostUpdate,
                floor_contacts
                    .after(TransformSystems::Propagate)
                    .run_if(in_state(Screen::Playing)),
            )
            .add_systems(Update, run_scripts.run_if(in_state(Screen::Playing)));
    }
}

impl Effects {
    /// Loads a match's banks and their scripts (`0x19e160`): the six shared
    /// banks, the court's ambience, and its crowd with the crowd's stream.
    /// `voices` is each player's grunt voice.
    pub fn load(
        iso: &mut street_assets::iso::Iso<std::io::BufReader<std::fs::File>>,
        court: Option<usize>,
        seed: u32,
        voices: Vec<i32>,
        speakers: Vec<Option<u16>>,
        settings: &AudioSettings,
    ) -> Option<(Effects, SfxBus)> {
        let (ambience, crowd, crowd_ast) = courts::banks(court);
        let mut files: Vec<(&str, Option<&str>)> =
            courts::COMMON.iter().map(|&f| (f, None)).collect();
        files.push((ambience, None));
        files.push((crowd, Some(crowd_ast)));
        files.push((speech::PLAYER_BANK, Some(speech::PLAYER_STREAMS)));
        let (mut fx, bus) =
            Effects::with_banks(iso, "/SFX/GAME_EVT.AEM", &files, seed, settings, &GLOBALS)?;
        fx.voices = voices;
        fx.speakers = speakers;
        Some((fx, bus))
    }

    /// The front end's scripts (`0x19df08`): `FE_EVT.AEM` over `FE_MOD.ABK`.
    /// Event 1 plays menu sound n with its own level, event 2 the other set.
    pub fn front_end(
        iso: &mut street_assets::iso::Iso<std::io::BufReader<std::fs::File>>,
        settings: &AudioSettings,
    ) -> Option<(Effects, SfxBus)> {
        Effects::with_banks(
            iso,
            "/SFX/FE_EVT.AEM",
            &[(courts::FRONT_END, None)],
            1,
            settings,
            &FE_GLOBALS,
        )
    }

    /// An event map and its banks, with the globals at `percents`.
    fn with_banks(
        iso: &mut street_assets::iso::Iso<std::io::BufReader<std::fs::File>>,
        map_path: &str,
        files: &[(&str, Option<&str>)],
        seed: u32,
        settings: &AudioSettings,
        percents: &'static [i32],
    ) -> Option<(Effects, SfxBus)> {
        let map = match iso.read(map_path).map(|d| EventMap::parse(&d)) {
            Ok(Ok(m)) => m,
            Ok(Err(e)) | Err(e) => {
                warn!("{map_path}: {e}");
                return None;
            }
        };
        let mut engine = Engine::new(map, seed);
        let mut banks = Vec::new();
        for &(path, ast) in files {
            let data = match iso.read(path) {
                Ok(d) => d,
                Err(e) => {
                    warn!("{path}: {e}");
                    continue;
                }
            };
            let (program, bank) = match (Program::parse(&data), Bank::parse(data)) {
                (Ok(p), Ok(b)) => (p, b),
                (Err(e), _) | (_, Err(e)) => {
                    warn!("{path}: {e}");
                    continue;
                }
            };
            let ast = ast
                .and_then(|a| iso.read(a).map_err(|e| warn!("{a}: {e}")).ok())
                .map(Arc::from);
            let slot = engine.load(program);
            if banks.len() <= slot {
                banks.resize_with(slot + 1, || None);
            }
            banks[slot] = Some(BankAudio {
                bank,
                ast,
                clips: HashMap::new(),
            });
        }
        let bus = Arc::new(Mutex::new(Bus::default()));
        let mut fx = Effects {
            engine,
            banks,
            bus: bus.clone(),
            alive: HashMap::new(),
            next: 0,
            pending: 0.0,
            loops: HashMap::new(),
            replaying: false,
            started: false,
            court_start_pending: false,
            shot_clock: i32::MAX,
            voices: Vec::new(),
            heavy_shoes: Vec::new(),
            speakers: Vec::new(),
            signatures: Vec::new(),
            clock: 0.0,
            tipped: false,
            turns: [0; 2],
            exertions: 0,
            reaches: 0,
            block_flag: false,
            level2: false,
            ready_level2: [false; 2],
            breaking: None,
            level: settings.effects,
            percents,
            staged: None,
        };
        fx.set_volumes(settings);
        Some((fx, SfxBus(bus)))
    }

    /// The court comes alive (event 0x28 from the match intro), its crowd
    /// held down while the court is introduced (0x20, `0x1a1110`).
    pub fn open_court(&mut self) {
        self.fire(&[ev::COURT, 500]);
        self.start_loop(&[ev::CROWD_LOOP]);
        self.court_start_pending = true;
    }

    /// Play starts: the crowd comes up (0x20 released, slot 61) and the
    /// opening sweetener (slot 40).
    pub fn play_starts(&mut self) {
        // The native intro gives the AEMS graph a tick between the crowd
        // loop's start and release. A no-intro match can call this before
        // `run_scripts` has ticked the graph, so preserve that ordering.
        if self.court_start_pending {
            self.run(f64::from(TICK_MS) - self.pending);
        }
        self.stop_loop(ev::CROWD_LOOP);
        self.fire(&[ev::SWEETENER, 0, 0, 1000, 14]);
        self.started = true;
    }

    /// `player` asks to say a line of `category` (`0x1ad068`, which asks
    /// with `1 << category` and the category's metadata mask) from where
    /// they stand. A staged script holds it back (the Script Manager's states
    /// 3..7, the same gate as the floor-contact poster).
    pub fn say(
        &self,
        speech: Option<&mut crate::audio::SpeechManager>,
        player: usize,
        category: u8,
        at: (i32, i32),
    ) {
        let Some(category_mask) = 1u32.checked_shl(u32::from(category)) else {
            return;
        };
        self.say_masks(
            speech,
            player,
            [category_mask, 0, request_mask(category)],
            at,
        );
    }

    /// Slot 11 (`0x1a4738`) for a launch of ball kind 2, an ordinary jump
    /// shot (`0x14aaf8`; a lay-up is kind 5): category 14, shot mask 1,
    /// action mask 2.
    fn say_launch(
        &self,
        speech: Option<&mut crate::audio::SpeechManager>,
        player: usize,
        at: (i32, i32),
    ) {
        self.say_masks(speech, player, [1 << 14, 1, 2], at);
    }

    pub(crate) fn say_masks(
        &self,
        speech: Option<&mut crate::audio::SpeechManager>,
        player: usize,
        masks: [u32; 3],
        at: (i32, i32),
    ) {
        if self.staged.is_some() {
            return;
        }
        if let Some(speech) = speech {
            let voice = self.speakers.get(player).copied().flatten();
            speech.request_player(player, voice, at, masks);
        }
    }
}

/// The native speech request's mask over a header line's second metadata
/// byte, per category: the `a2` argument at every raw `jal 0x1ad068` site.
/// The single-mood categories ask with `1`; the trick, a teammate's dunk and
/// the launches (`0x1a5ba4`, `0x1a41cc`, `0x1a4594`/`0x1a48a4`) with `2`,
/// the block and the steal (`0x1a4e0c`, `0x1a651c`) with `4`. Categories
/// 11..13 have no traced caller.
pub(crate) fn request_mask(category: u8) -> u32 {
    match category {
        3 | 5 | 14 => 2,
        9 | 10 => 4,
        0 | 1 | 2 | 4 | 6 | 7 | 8 => 1,
        _ => 0,
    }
}

/// Starts the match's effects: its banks, the mix, the court.
fn start_match(
    mut commands: Commands,
    mut disc: ResMut<Disc>,
    mut buses: ResMut<Assets<SfxBus>>,
    setup: Res<MatchSetup>,
    actors: Option<Res<crate::setup::ActorLineups>>,
    running: Res<story::Running>,
    settings: Res<AudioSettings>,
) {
    let school = matches!(running.0, Some(story::Run::School(_)));
    let court = disc
        .courts
        .iter()
        .position(|c| c.id.eq_ignore_ascii_case(&setup.court));
    let lineups = actors.as_deref().map_or(&setup.lineups, |a| &a.0);
    // Each player's grunts: 2 for women, 1 over 200 lb, else 0 (0x1a8288).
    let voices = lineups
        .iter()
        .flatten()
        .map(|&r| {
            disc.players.get(r).map_or(0, |p| {
                if p.female {
                    2
                } else {
                    i32::from(p.weight_lb > 200)
                }
            })
        })
        .collect();
    // Each player's speaking voice (`0x1acb68`), no two alike.
    let mut taken = Vec::new();
    let speakers = lineups
        .iter()
        .flatten()
        .map(|&r| {
            let (pick, voice) = speech::player_voice(&disc.players.get(r)?.fields, &taken)?;
            taken.push(pick);
            Some(voice)
        })
        .collect();
    let Some((mut fx, bus)) = Effects::load(
        &mut disc.iso,
        if school { None } else { court },
        setup.seed,
        voices,
        speakers,
        &settings,
    ) else {
        return;
    };
    fx.heavy_shoes = lineups
        .iter()
        .flatten()
        .map(|&r| disc.players.get(r).is_some_and(|p| p.weight_lb > 200))
        .collect();
    fx.signatures = lineups
        .iter()
        .flatten()
        .map(|&r| disc.players.get(r).map_or(0, |p| signature_bit(p.id)))
        .collect();
    fx.open_court();
    commands.spawn((
        AudioPlayer(buses.add(bus)),
        PlaybackSettings::ONCE.with_volume(Volume::Linear(1.0)),
        crate::audio::Part::Scripted,
        DespawnOnExit(Screen::Playing),
    ));
    commands.insert_resource(fx);
    commands.insert_resource(FloorContacts::default());
}

/// The front end's scripts, for the menus' sounds.
#[derive(Resource)]
pub struct MenuSfx {
    fx: Effects,
    bus: SfxBus,
    /// Whether `bus` has already been handed to an active screen's player.
    attached: bool,
}

impl MenuSfx {
    /// Menu sound `index` (`0x19e750`: event 1 with the index).
    pub fn play(&mut self, index: usize) {
        self.fx.fire(&[1, index as i32]);
    }

    /// A screen transition's sound `k` (`FUN_0019e7c8`: event 2 with it,
    /// [`crate::transition::whoosh`]).
    pub fn transition(&mut self, k: i32) {
        self.fx.fire(&[2, k]);
    }

    /// Detaches the outgoing screen's bus and allocates a fresh mailbox so an
    /// outgoing `SfxSource` cannot drain commands queued for the next screen.
    fn detach_bus(&mut self) {
        if let Ok(mut old) = self.fx.bus.lock() {
            old.push(Cmd::StopAll, None);
        }
        self.fx.alive.clear();
        let bus = Arc::new(Mutex::new(Bus::default()));
        self.fx.bus = bus.clone();
        self.bus = SfxBus(bus);
        self.attached = false;
    }

    /// Returns the isolated bus for the entering screen, rotating first if the
    /// current bus is already attached to another screen.
    fn take_bus_for_screen(&mut self) -> SfxBus {
        if self.attached {
            self.detach_bus();
        }
        self.attached = true;
        self.bus.clone()
    }
}

fn load_menu_sfx(mut commands: Commands, mut disc: ResMut<Disc>, settings: Res<AudioSettings>) {
    if let Some((fx, bus)) = Effects::front_end(&mut disc.iso, &settings) {
        commands.insert_resource(MenuSfx {
            fx,
            bus,
            attached: false,
        });
    }
}

fn detach_menu_sfx(menu: Option<ResMut<MenuSfx>>) {
    if let Some(mut menu) = menu {
        menu.detach_bus();
    }
}

/// Marks the menu/UI SFX bus so `pause_audio` leaves it unpaused while an
/// in-match pause menu or overlay is open.
#[derive(Component)]
pub struct MenuSfxBus;

fn start_boot_sfx(
    commands: Commands,
    menu: Option<ResMut<MenuSfx>>,
    buses: ResMut<Assets<SfxBus>>,
) {
    menu_sfx_player(commands, menu, buses, Screen::Boot);
}

fn start_loading_sfx(
    commands: Commands,
    menu: Option<ResMut<MenuSfx>>,
    buses: ResMut<Assets<SfxBus>>,
) {
    menu_sfx_player(commands, menu, buses, Screen::Loading);
}

fn start_menu_sfx(
    commands: Commands,
    menu: Option<ResMut<MenuSfx>>,
    buses: ResMut<Assets<SfxBus>>,
) {
    menu_sfx_player(commands, menu, buses, Screen::Menu);
}

fn start_lobby_sfx(
    commands: Commands,
    menu: Option<ResMut<MenuSfx>>,
    buses: ResMut<Assets<SfxBus>>,
) {
    menu_sfx_player(commands, menu, buses, Screen::Lobby);
}

fn start_return_sfx(
    commands: Commands,
    menu: Option<ResMut<MenuSfx>>,
    buses: ResMut<Assets<SfxBus>>,
) {
    menu_sfx_player(commands, menu, buses, Screen::Returning);
}

fn start_playing_menu_sfx(
    commands: Commands,
    menu: Option<ResMut<MenuSfx>>,
    buses: ResMut<Assets<SfxBus>>,
) {
    menu_sfx_player(commands, menu, buses, Screen::Playing);
}

/// The front end's sounds' player while `screen` lasts.
fn menu_sfx_player(
    mut commands: Commands,
    menu: Option<ResMut<MenuSfx>>,
    mut buses: ResMut<Assets<SfxBus>>,
    screen: Screen,
) {
    let Some(mut menu) = menu else { return };
    let bus = menu.take_bus_for_screen();
    commands.spawn((
        AudioPlayer(buses.add(bus)),
        PlaybackSettings::ONCE.with_volume(Volume::Linear(1.0)),
        crate::audio::Part::Scripted,
        MenuSfxBus,
        DespawnOnExit(screen),
    ));
}

fn run_menu_sfx(
    menu: Option<ResMut<MenuSfx>>,
    time: Res<Time<Real>>,
    settings: Res<AudioSettings>,
) {
    let Some(mut menu) = menu else { return };
    if settings.is_changed() {
        menu.fx.set_volumes(&settings);
    }
    menu.fx.run(time.delta_secs_f64() * 1000.0);
}

fn end_match(mut commands: Commands, fx: Option<ResMut<Effects>>) {
    if let Some(mut fx) = fx {
        let fx = &mut *fx;
        if let Ok(mut bus) = fx.bus.lock() {
            bus.push(Cmd::StopAll, Some(&mut fx.alive));
        }
    }
    commands.remove_resource::<Effects>();
    commands.remove_resource::<FloorContacts>();
}

/// Slot 76's poster (`FUN_00156f48`, `DAT_003c6930`) compares joint 10's
/// height with its last rendered height: >1.5 becoming <=1.5. Its event
/// float is that drop, not distance or elapsed stumble time; `0x1a74f8`
/// scales it by 500 (`lui 0x43fa`), truncates (`cvt.w.s`), takes its
/// magnitude and caps it at 1000. The exclusion
/// at AIGame+0x424+0x50 is the *global Script Manager*: the AIGame
/// constructor (`FUN_0013c4e8`) stores `FUN_00335708`'s result at game
/// +0x424 (replay manager at +0x420, AI script handler at +0x428), so
/// +0x50 is the manager's own state — not a player action. Its states
/// 3..7 cover scripts and their replay/transition lifecycle (freeze state
/// 7, replay state 5). Staged sequences, intros and replays all run under
/// it, so floor contacts stay silent through them; all ordinary actions
/// are observed, including dives and recovery.
#[derive(Resource, Default)]
struct FloorContacts {
    tick: Option<u64>,
    heights: Vec<Option<f32>>,
}

impl FloorContacts {
    fn begin(&mut self, tick: u64, enabled: bool, players: usize) -> bool {
        if !enabled {
            *self = Self::default();
            return false;
        }
        if self.tick == Some(tick) {
            return false;
        }
        if self.tick.is_some_and(|before| tick < before) {
            self.heights.clear();
        }
        self.tick = Some(tick);
        self.heights.resize(players, None);
        true
    }

    fn sample(&mut self, player: usize, height: Option<f32>) -> Option<i32> {
        let previous = self.heights.get_mut(player)?;
        let height = height.filter(|h| h.is_finite());
        let before = std::mem::replace(previous, height)?;
        let height = height?;
        (before > 1.5 && height <= 1.5)
            .then(|| (((before - height) * 500.0).trunc() as i32).clamp(0, 1000))
    }
}

/// Read the posed rig after transform propagation. This presentation event
/// needs no network mutation and never manufactures a fall for a stagger.
fn floor_contacts(
    fx: Option<ResMut<Effects>>,
    contacts: Option<ResMut<FloorContacts>>,
    sim: Res<Sim>,
    replay: Res<Replay>,
    tick: Res<TickEvents>,
    paused: Option<Res<Paused>>,
    intro: Option<Res<crate::intro::MatchIntro>>,
    players: Query<(&crate::view::SimPlayer, &street_render::animation::Rig)>,
    joints: Query<&GlobalTransform>,
    camera: Query<&GlobalTransform, With<SidelineCamera>>,
) {
    let (Some(mut fx), Some(mut contacts)) = (fx, contacts) else {
        return;
    };
    let w = &sim.world;
    let enabled = replay.playing.is_none()
        && !tick.replay
        && !paused.is_some_and(|p| p.on)
        && !intro.is_some_and(|i| i.current.is_some())
        && w.sequence.is_none();
    if !contacts.begin(w.tick, enabled, w.players.len()) {
        return;
    }
    let Ok(cam) = camera.single() else {
        contacts.heights.fill(None);
        return;
    };
    for (actor, rig) in &players {
        let Some(p) = w.players.get(actor.0) else {
            continue;
        };
        let height = rig
            .joints
            .get(10)
            .and_then(|joint| joints.get(*joint).ok())
            .map(|joint| joint.translation().y);
        if let Some(intensity) = contacts.sample(actor.0, height) {
            let at = Vec3::new(p.position[0], p.height + 3.0, p.position[1]);
            floor_contact(&mut fx, actor.0, place(cam, at), intensity);
        }
    }
}

/// `FUN_001a5348`, slot 76's handler: the body against the floor (0x4f kind
/// 2 by the drop's strength), the crowd's call (`FUN_001a75a8` with 0x29: the
/// AEMS event, which its `FUN_0019ed30` routing gives no arguments, and the
/// spectators' gasp through `FUN_0030d618`), then the player's grunt.
fn floor_contact(fx: &mut Effects, player: usize, (angle, distance): (i32, i32), intensity: i32) {
    fx.fire(&[ev::BODY, angle, distance, intensity, 2]);
    fx.fire(&[ev::FALL_CROWD]);
    // The spectators' gasp is the simulation's (`World::floor_contact`,
    // its picks in the actor's update), shown with its calls.
    let voice = fx.voices.get(player).copied().unwrap_or(0);
    fx.fire(&[ev::EXERTION, angle, distance, voice]);
}

/// Slot 22's moment (`0x1a5d10`, class `0x3c65e0`, posted by `FUN_0014cb28`
/// when a player takes a ball in state 7, the referee's toss): the
/// simulation's tip-off takes the toss and passes in the same tick, the
/// only pass while the toss is still up.
pub(crate) fn tip_taken(w: &street_sim::World, event: &Event) -> bool {
    matches!(event, Event::Pass { .. }) && w.opening_toss == street_sim::OpeningToss::Flight
}

/// Runs the scripts on real time, while the match isn't paused.
fn run_scripts(
    fx: Option<ResMut<Effects>>,
    paused: Option<Res<Paused>>,
    time: Res<Time<Real>>,
    settings: Res<AudioSettings>,
) {
    let Some(mut fx) = fx else { return };
    if settings.effects != fx.level || settings.is_changed() {
        fx.set_volumes(&settings);
    }
    if paused.is_some_and(|p| p.on) {
        return;
    }
    fx.run(time.delta_secs_f64() * 1000.0);
}

/// Where a sound is, as the game measures it from the camera (`0x19ebe0`):
/// an angle (0..0xffff, 0 ahead, growing to the left) and a distance
/// (0..1000), the degrees and the squared distance each by `cvt.w.s`,
/// which truncates on the EE.
pub(crate) fn place(camera: &GlobalTransform, at: Vec3) -> (i32, i32) {
    let local = camera.affine().inverse().transform_point3(at);
    let (x, z) = (local.x, -local.z / 4.0);
    let deg = if z.abs() < 1e-6 {
        let d = 90f32.copysign(-x) as i32;
        if x > 0.0 { d + 360 } else { d }
    } else if z < 0.0 {
        ((-x / z).atan().to_degrees() as i32) + 180
    } else {
        let d = (-x / z).atan().to_degrees() as i32;
        if x > 0.0 { d + 360 } else { d }
    };
    let angle = (deg * 0xffff / 360) % 0xffff;
    let dist = ((x * x + z * z) as i32).saturating_mul(4).min(1000);
    (angle.max(0), dist.max(0))
}

/// `0x1a74f8`: an impact's speed as 0..1000 (its `cvt.w.s` truncates on
/// the EE). The ×50 scale for the rewrite's per-second speeds is its own.
pub(crate) fn intensity(speed: f32) -> i32 {
    ((speed * 50.0).trunc().abs() as i32).min(1000)
}

/// Counts one more and says whether the count is now odd: the listener's
/// "every other time" (`0x1a4928`, `0x1a4c58`, `0x1a60f0`).
fn every_other(count: &mut u32) -> bool {
    *count = count.wrapping_add(1);
    *count % 2 == 1
}

/// `FUN_001a7708` then `FUN_001a75a8`'s word: whether the acting side
/// (players 0..2 are the first) leads on the scoreboard.
fn leads(w: &street_sim::World, player: usize) -> bool {
    let side = usize::from(player >= 3);
    w.score[side] > w.score[1 - side]
}

/// `0x1a7800`: the bit a player record's id (field 0) gives the signature
/// sounds, from the table at `0x45be70` (ids 145..151: Stretch, Bonafide,
/// Biggie Little, Dime, Whitewater, none, Osmosis); 0 for the rest.
pub(crate) fn signature_bit(id: i16) -> u8 {
    match id {
        145 => 0x10,
        146 => 2,
        147 => 1,
        148 => 4,
        149 => 0x20,
        151 => 8,
        _ => 0,
    }
}

/// The signature sound's kind for a trick (slot 2, `0x1a62a0..0x1a633c`):
/// the trick's script (actor+0x264) by the one player whose it is.
fn trick_signature(script: u16, bit: u8) -> Option<i32> {
    match (script, bit) {
        (18, 1) => Some(5),
        (68, 4) => Some(1),
        (10, 8) => Some(3),
        (60, 0x10) => Some(6),
        _ => None,
    }
}

/// The signature sound's kind for a dunk's take-off (slot 4,
/// `0x1a4ab0..0x1a4afc`): dunk id 53 by Stretch, 56 by Bonafide.
fn dunk_signature(dunk: u16, bit: u8) -> Option<i32> {
    match (dunk, bit) {
        (53, 0x10) => Some(6),
        (56, 2) => Some(0),
        _ => None,
    }
}

/// HUD sounds pan to the team's side (`0x1a7548`).
pub(crate) fn side(team: usize) -> i32 {
    if team > 0 { 0xdfff } else { 0x2000 }
}

/// The teammate who answers `player` (`0x1a3b10`): the side's third
/// player, or its second when `player` is the third.
fn teammate(w: &street_sim::World, player: usize) -> usize {
    let team = w.players.get(player).map_or(0, |p| p.team);
    let side: Vec<usize> = (0..w.players.len())
        .filter(|&i| w.players[i].team == team)
        .collect();
    let me = side.iter().position(|&i| i == player).unwrap_or(0);
    let pick = if me == 2 { 1 } else { 2 };
    side.get(pick).or(side.first()).copied().unwrap_or(player)
}

/// A side's third player, who makes the team calls (players 2 and 5).
fn third(w: &street_sim::World, team: usize) -> usize {
    (0..w.players.len())
        .filter(|&i| w.players[i].team == team.min(1))
        .nth(2)
        .unwrap_or(0)
}

/// Active staged script `(script_id, frame, mirrored)` whose authored AEMS
/// sound commands (`FUN_00331630`) should dispatch this tick: a live Level 2
/// Gamebreaker sequence or an active match intro script (`MatchIntro::current`)
/// when not replaying. Returns `None` if replaying or if no staged script is
/// active.
fn active_staged_script(
    sequence: Option<street_sim::gamebreaker::Sequence>,
    intro: Option<&crate::intro::MatchIntro>,
    replaying: bool,
) -> Option<(usize, u32, bool)> {
    if let Some(s) = sequence {
        return (!replaying).then_some((s.script, s.frame, s.mirrored()));
    }
    if let Some(i) = intro
        && let Some(part) = i.current.as_ref()
        && !replaying
        && !i.replaying()
    {
        return Some((part.script, i.frame.max(0.0) as u32, part.mirrored));
    }
    None
}

/// The simulation's events, as the game's listener fires them.
pub(crate) fn fire_events(
    fx: Option<ResMut<Effects>>,
    mut pause_speech: Option<ResMut<crate::audio::SpeechManager>>,
    sim: Res<Sim>,
    tick: Res<TickEvents>,
    replay: Res<Replay>,
    clips: Option<Res<crate::setup::GameClips>>,
    intro: Option<Res<crate::intro::MatchIntro>>,
    camera: Query<&GlobalTransform, With<SidelineCamera>>,
) {
    let Some(mut fx) = fx else { return };
    let Ok(cam) = camera.single() else { return };
    let w = &sim.world;
    let player_at = |i: usize| {
        w.players.get(i).map_or(Vec3::ZERO, |p| {
            Vec3::new(p.position[0], p.height + 3.0, p.position[1])
        })
    };
    let ball = Vec3::from_array(w.ball.position);
    let hoop_at = |h: usize| Vec3::from_array(w.hoops[h.min(1)].rim);
    let at = |pos: Vec3| place(cam, pos);
    let team_of = |i: usize| w.players.get(i).map_or(0, |p| p.team);

    // Slot 61's first call also resumes speech with its queue cleared and
    // introduces the court (`audio::match_sounds`, which runs first).
    if !fx.started && w.tick >= crate::hud::INTRO_TICKS {
        fx.play_starts();
    }

    // A staged script's own sound commands (dispatch 2: Level 2 Gamebreaker
    // sequences and match intro scripts), as `FUN_00331630` posts them through
    // `FUN_0019e840`: event 0x21 restarts the gamebreaker loop with the
    // command's parameter; any other is [event, angle, distance, intensity,
    // parameter, extra] from the command's spot (an intensity of 0 is 1000).
    let intro_ref = intro.as_deref();
    if let (Some((script, frame, mirrored)), Some(clips)) = (
        active_staged_script(w.sequence, intro_ref, replay.playing.is_some()),
        clips.as_ref(),
    ) {
        let from = match fx.staged {
            Some((prev, done)) if prev == script && frame >= done => Some(done),
            _ => None,
        };
        if let Some(timeline) = clips.timeline.scripts.get(script) {
            for record in &timeline.records {
                let street_assets::timeline::Payload::Command(c) = &record.payload else {
                    continue;
                };
                let due = record.frame <= frame && from.is_none_or(|f| record.frame > f);
                let Some(sound) = c.sound().filter(|_| due) else {
                    continue;
                };
                let mut spot = Vec3::from_array(sound.position);
                if mirrored {
                    spot.x = -spot.x;
                }
                let (a, d) = place(cam, spot);
                fx.staged_sound(sound, a, d);
            }
        }
        fx.staged = Some((script, frame));
    } else if w.sequence.is_none() && intro_ref.is_none_or(|i| i.current.is_none()) {
        fx.staged = None;
    }

    // A replay's start and end (slots 58, 59: `0x1a5410`, `0x1a54d8`): a
    // transition and its loop, and the speech paused, all only while no
    // gamebreaker task runs (`FUN_00140ff8`). The task's own two replays
    // (mode 5) and a staged script's (mode 7) play under its task, and the
    // director asks for no other while one runs (`FUN_00324cc8`), so those
    // two pass in silence; an intro's own replay command sounds.
    let replaying = replay.playing.is_some_and(|p| {
        p.mode != crate::tape::mode::GAMEBREAKER && p.mode != crate::tape::mode::STAGED
    }) || intro.is_some_and(|i| i.replaying());
    if replaying != fx.replaying {
        fx.replaying = replaying;
        if replaying {
            fx.start_loop(&[ev::REPLAY_LOOP]);
            fx.fire(&[ev::TRANSITION, 0]);
        } else {
            fx.stop_loop(ev::REPLAY_LOOP);
        }
        // Slots 58 and 59 (`0x1a5410`, `0x1a54d8`) outside a gamebreaker
        // task (`FUN_00140ff8`): speech paused with the queue cleared
        // (`FUN_001ad958(manager, 0, 1)`), then resumed
        // (`FUN_001ad9d0(manager, 0, 0)`). The session's manager is reached
        // through `speech` only off replays, so this takes it directly.
        if w.sequence.is_none()
            && let Some(manager) = pause_speech.as_deref_mut()
        {
            if replaying {
                manager.pause(true);
            } else if !w.teams.iter().any(|t| t.meter_full()) {
                // Keep commentary paused while either team's Gamebreaker meter
                // is full (`FUN_001ad958` slot 1, matching `audio::pause_audio`).
                manager.resume(false);
            }
        }
    }

    // Requests go to the speech manager, which serves them each tick
    // (`audio::speech_service`); a replay's re-stepped ticks ask nothing.
    let mut speech = pause_speech.as_deref_mut().filter(|_| !tick.replay);
    // The Script Manager runs a staged script of kind 1 (game+0x424 +0x50
    // in 3..7; `FUN_00337af0`, the running script's header word at +4, 1:
    // a gamebreaker's): three handlers cue 0x51.
    let staged_one = w.sequence.is_some_and(|s| {
        clips
            .as_ref()
            .and_then(|c| c.timeline.scripts.get(s.script))
            .is_some_and(|t| t.kind == 1)
    });
    for event in &tick.events {
        match *event {
            // Every take (slot 24, `0x1a4f90`): 0x3a at the ball. A catch,
            // a steal, a rebound or a pickup is one; the catch posts no
            // sound of its own.
            Event::Take { .. } => {
                let (a, d) = at(ball);
                fx.fire(&[ev::REBOUND, a, d]);
            }
            // A knock that is no block (slot 21, `0x1a4ee0`, from the knock
            // `FUN_0014c408` while the game is live): 0x38 at the ball.
            Event::Deflection { .. } => {
                if matches!(w.phase, Phase::Live) {
                    let (a, d) = at(ball);
                    fx.fire(&[ev::HIT, a, d, 1000]);
                }
            }
            // A live rebound taken (slot 17, `0x1a65c0`, class `0x3c6590`):
            // the crowd's call, then every other time (`DAT_004bb2d8`, for
            // the session) a teammate's line 1, else the player's line 0.
            Event::Rebound { player } => {
                fx.fire(&[ev::CROWD_CALL, i32::from(leads(w, player))]);
                if let Some(speech) = speech.as_deref_mut() {
                    speech.rebounds = speech.rebounds.wrapping_add(1);
                    let (who, category) = if speech.rebounds.is_multiple_of(2) {
                        (teammate(w, player), 1)
                    } else {
                        (player, 0)
                    };
                    fx.say(Some(speech), who, category, at(player_at(who)));
                }
            }
            Event::Shot { player, .. } | Event::Layup { player } => {
                let (a, d) = at(player_at(player));
                // Slot 11 (`0x1a4738`): the launcher posts the ball's kind,
                // 2 for a jump shot (its flight, at least half a second, is
                // over the handler's 2 frames: the whoosh 0x3f, and the
                // launch line), 5 for a lay-up (sweetener 6); either clears
                // the block flag. A shot grunts nowhere: the grunt and
                // sweetener 10 of slot 4 are a dunker's or flier's take-off.
                fx.block_flag = false;
                let (ba, bd) = at(ball);
                if matches!(event, Event::Shot { .. }) {
                    // In a staged gamebreaker (`0x1a47b0..0x1a4840`) the cue
                    // 0x51 1 first.
                    if staged_one {
                        fx.fire(&[ev::STAGED_CUE, 1]);
                    }
                    fx.fire(&[ev::LOB, ba, bd]);
                    fx.say_launch(speech.as_deref_mut(), player, (a, d));
                } else {
                    fx.fire(&[ev::SWEETENER, ba, bd, 1000, 6]);
                }
            }
            // A dunker or alley-oop flier leaving the floor (slot 4,
            // `0x1a4928`, posted by the `9e` jump): a grunt every other time
            // on the shared count; a flier sweetener 10 at the ball (in a
            // lesson only one with an id, the game's vt+0xb4); a dunker sets
            // the block flag and, finished at level 2 or more, sweetener 13
            // at the ball, or in its place the signature sound for dunk id
            // 53 by Stretch or 56 by Bonafide ([`dunk_signature`]). The
            // music's duck at finishes of 2 or more (`0x1ab070`) is
            // `crate::song`'s. In a staged gamebreaker the cue 0x51 1 first
            // (`0x1a4954..0x1a49e4`).
            Event::TakeOff {
                player,
                leap,
                finish,
                dunk,
            } => {
                let (a, d) = at(player_at(player));
                if staged_one {
                    fx.fire(&[ev::STAGED_CUE, 1]);
                }
                if every_other(&mut fx.exertions) {
                    let voice = fx.voices.get(player).copied().unwrap_or(0);
                    fx.fire(&[ev::EXERTION, a, d, voice]);
                }
                let (ba, bd) = at(ball);
                if leap {
                    if w.lesson.is_none_or(|id| id != 0) {
                        fx.fire(&[ev::SWEETENER, ba, bd, 1000, 10]);
                    }
                } else {
                    fx.block_flag = true;
                    let bit = fx.signatures.get(player).copied().unwrap_or(0);
                    if let Some(kind) = dunk_signature(dunk, bit) {
                        fx.fire(&[ev::SIGNATURE, a, kind]);
                    } else if finish >= 2 {
                        fx.fire(&[ev::SWEETENER, ba, bd, 1000, 13]);
                    }
                }
            }
            // The ball thrown from a holder's hands (slot 18, `0x1a5f48`):
            // sweetener 0 at the ball, a kick pass's ball contact, and to an
            // alley-oop flier the block flag (the music's duck is
            // `crate::song`'s).
            Event::Launched { kick, leaper, .. } => {
                let (ba, bd) = at(ball);
                fx.fire(&[ev::SWEETENER, ba, bd, 1000, 0]);
                if kick {
                    fx.fire(&[ev::HIT, ba, bd, 1000]);
                }
                if leaper {
                    fx.block_flag = true;
                }
                // In a staged gamebreaker a throw from 9 or more up (the ball's
                // place, `0x1a5e00..0x1a5ebc`) cues 0x51 2.
                if staged_one && 9.0 <= w.ball.position[1] {
                    fx.fire(&[ev::STAGED_CUE, 2]);
                }
            }
            // A block jump's take-off (slot 6): the block scripts' callback
            // 35 (`0x176080`, posting at `0x177120`) grunts every other time
            // on the shots' count.
            Event::Jump {
                player,
                block: true,
            } => {
                let (a, d) = at(player_at(player));
                if every_other(&mut fx.exertions) {
                    let voice = fx.voices.get(player).copied().unwrap_or(0);
                    fx.fire(&[ev::EXERTION, a, d, voice]);
                }
            }
            // The swing (slot 7, `0x1a6088`): sweetener 11 at the hand's
            // owner, a block jumper's hands first short of the ball or a
            // swipe's strip.
            Event::Swing { player } => {
                let (a, d) = at(player_at(player));
                fx.fire(&[ev::SWEETENER, a, d, 1000, 11]);
            }
            // The "no turbo" message (slot 10, `0x1a5ed8`): HUD kind 5. Its
            // handler passes the actor's side (`0x1a7530`) and 1000 in the
            // other order from the rest of the HUD's calls, so the event's
            // pan word is 1000 and the side goes unread (0x4d takes the
            // second and third words).
            Event::NoTurbo { .. } => {
                fx.fire(&[ev::HUD, 1000, 5]);
            }
            // A reach for the ball (slot 8, posted at `0x15e390` as the
            // swipe or the counter stance starts): sweetener 12, and every
            // other time a grunt on its own count.
            Event::Reach { player, .. } => {
                let (a, d) = at(player_at(player));
                fx.fire(&[ev::SWEETENER, a, d, 1000, 12]);
                if every_other(&mut fx.reaches) {
                    let voice = fx.voices.get(player).copied().unwrap_or(0);
                    fx.fire(&[ev::EXERTION, a, d, voice]);
                }
            }
            // A dunk let go at the rim (slot 12, the shot release
            // `0x14aaf8` posting at `0x14bf18` for a dunk or an alley-oop
            // dunk): a grunt. Its handler also brings back the music that
            // slot 4 ducked for a power dunk (`0x1ab210`, `crate::song`).
            Event::Slam { player, .. } => {
                let (a, d) = at(player_at(player));
                let voice = fx.voices.get(player).copied().unwrap_or(0);
                fx.fire(&[ev::EXERTION, a, d, voice]);
            }
            Event::Score {
                team,
                player,
                basket,
                ..
            } => {
                let hoop = street_sim::target_hoop(team);
                let (ha, hd) = at(hoop_at(hoop));
                let (ba, bd) = at(ball);
                // The rim's sounds are the contacts' and the hands'
                // (`Event::BallHit`, `Event::RimHold`); a jumper's swish is
                // the net's 0x3e.
                let _ = (ha, hd);
                // A dunk or an alley-oop's finish (the ball's kind 3 or 4)
                // outside a gamebreaker (`FUN_00141018`): 0x48 at the ball
                // by the scorer's finish (actor+0x24c, the table at
                // `0x45be50`: 100, 300, 500, 700, 900; `0x1a40c4..0x1a4184`).
                match basket {
                    Basket::Dunk { .. } | Basket::AlleyOop { .. } => {
                        let finish = w.players.get(player).map_or(0, |p| {
                            street_sim::dunk_move_level(p.action_buttons).clamp(0, 4)
                        });
                        fx.fire(&[ev::DUNK_CROWD, ba, 100 + 200 * finish]);
                    }
                    // A gamebreaker's basket (`0x1a41d4..0x1a4298`): a
                    // staged Level 2's jump shot (the ball's kind 2) 0x41
                    // with 1, else 0x3d with the flag, at the ball.
                    Basket::Gamebreaker { dunk, .. } => {
                        fx.breaking = None;
                        fx.stop_loop(ev::GAMEBREAKER_LOOP);
                        let other = 1 - team.min(1);
                        if !w.teams[other].meter_full() {
                            fx.stop_loop(ev::READY_LOOP);
                        }
                        let level2 = fx.level2;
                        if level2 && !dunk {
                            fx.fire(&[ev::CROWD_BIG, 1]);
                        } else {
                            fx.fire(&[ev::CROWD, i32::from(level2)]);
                        }
                    }
                    Basket::Jumper { .. } | Basket::Layup => {}
                }
                // The game won (vt+0xbc, `0x1a42cc..0x1a448c`): 0x3d 1 but
                // in a staged script, then the sting for the side a person
                // plays (kind 1 won, 0 lost, panned to it; both sides
                // people: kind 1 at the scorer's side). Otherwise HUD 9.
                if let Phase::Over { winner } = w.phase {
                    if w.sequence.is_none() {
                        fx.fire(&[ev::CROWD, 1]);
                    }
                    let human = [w.teams[0].human, w.teams[1].human];
                    let (pan_side, won) = match human {
                        [true, true] => (team_of(player), true),
                        [true, false] => (0, winner == 0),
                        _ => (1, winner == 1),
                    };
                    fx.fire(&[ev::HUD, side(pan_side), i32::from(won)]);
                } else {
                    fx.fire(&[ev::HUD, side(team_of(player)), 9]);
                }
                fx.fire(&[ev::NET, ba, bd]);
                // A dunk: a teammate hypes it (slot 26, `0x1a41cc`).
                if matches!(basket, Basket::Dunk { .. } | Basket::AlleyOop { .. }) {
                    let mate = teammate(w, player);
                    fx.say(speech.as_deref_mut(), mate, 5, at(player_at(mate)));
                }
                // The crowd's call (`FUN_001a7708`): 0x27 by the shooter's
                // side (actors 3..5 are side 1).
                fx.fire(&[ev::CROWD_CALL, i32::from(team_of(player) == 1)]);
            }
            // A passout's first leg ended and the ball goes on (slot 39,
            // `0x1a5d50`): 0x40 at the ball with word 1, 1000; the
            // crowd's 0x25 (the head's commentary is `audio.rs`'s).
            Event::PassoutBounce { head } => {
                let (ba, _) = at(ball);
                fx.fire(&[ev::PASSOUT, ba, 1000, i32::from(!head)]);
                fx.fire(&[ev::TIP_CROWD]);
            }
            Event::RimOut => {
                // Slot 65 (`0x1a6b80`): a missed gamebreaker stops loop 0x21
                // and settles READY_LOOP / speech when the other side is not full.
                if let Some(team) = fx.breaking.take() {
                    fx.stop_loop(ev::GAMEBREAKER_LOOP);
                    let other = 1 - team.min(1);
                    if !w.teams[other].meter_full() {
                        fx.stop_loop(ev::READY_LOOP);
                        if let Some(speech) = speech.as_deref_mut() {
                            speech.resume(false);
                        }
                    }
                }
                // A missed shot (slot 27, `0x1a4550`, posted by `0x14d1f8`
                // with the ball's shooter): the shooter asks category 14
                // with shot mask 2, then category 4 (raw `0x1a458c..`).
                if let Some(speech) = speech.as_deref_mut()
                    && let Some((shooter, _)) = speech.last_shot
                {
                    let spot = at(player_at(shooter));
                    fx.say_masks(Some(&mut *speech), shooter, [1 << 14, 2, 2], spot);
                    fx.say_masks(Some(speech), shooter, [1 << 4, 0, 1], spot);
                }
            }
            // The free ball's contacts (`0x1a46c8`, `0x1a39a8`, `0x1a3a30`,
            // `0x1a3aa0`): the level its speed times 500, held to 1000
            // (`0x1a74f8`); the floor's message carries four times it, held
            // to 1000 (`0x19ed30`'s 0x3b), the net's none.
            Event::BallHit { surface, speed } => {
                let (a, d) = at(ball);
                let level = contact_level(speed);
                match surface {
                    street_sim::BallSurface::Floor => {
                        fx.fire(&[ev::FLOOR, a, d, level.saturating_mul(4).min(1000)])
                    }
                    street_sim::BallSurface::Board => fx.fire(&[ev::BOARD, a, d, level]),
                    street_sim::BallSurface::Rim => fx.fire(&[ev::BOUNCE, a, d, level]),
                    street_sim::BallSurface::Net => fx.fire(&[ev::NET, a, d]),
                };
            }
            // A head into the board (slot 75, `0x1a7398`): 0x36 at him.
            Event::RimBump { player } => {
                let (a, d) = at(player_at(player));
                fx.fire(&[ev::BOARD, a, d, 1000]);
            }
            // A dunker's hands on the rim and off it (`0x1a4fe8`,
            // `0x1a5050`): at the hoop on his side.
            Event::RimHold { player, on } => {
                let x = w.players.get(player).map_or(0.0, |p| p.position[0]);
                let hoop = street_sim::rim::post_side(x);
                let (a, d) = at(hoop_at(hoop));
                if on {
                    fx.fire(&[ev::RIM_HOLD, a, 1000]);
                } else {
                    fx.fire(&[ev::RIM_RELEASE, a, d, 1000]);
                }
            }
            Event::Goaltend { .. } => {
                let (a, d) = at(ball);
                fx.fire(&[ev::HIT, a, d, 1000]);
            }
            // A block (slot 16, `0x1a4ce8`): 0x39 with whether the blocker
            // now holds the ball, sweetener 3 on the block flag, the crowd's
            // call, the blocker's grunt and line 9.
            Event::Block { player, .. } => {
                if let Some(team) = fx.breaking.take() {
                    fx.stop_loop(ev::GAMEBREAKER_LOOP);
                    let other = 1 - team.min(1);
                    if !w.teams[other].meter_full() {
                        fx.stop_loop(ev::READY_LOOP);
                        if let Some(speech) = speech.as_deref_mut() {
                            speech.resume(false);
                        }
                    }
                }
                let (a, d) = at(ball);
                let holds = w.ball.state == BallState::Held(player);
                fx.fire(&[ev::BLOCK, a, d, 1000, i32::from(holds)]);
                if std::mem::take(&mut fx.block_flag) {
                    fx.fire(&[ev::SWEETENER, a, d, 1000, 3]);
                }
                fx.fire(&[ev::CROWD_CALL, i32::from(leads(w, player))]);
                let (pa, pd) = at(player_at(player));
                let voice = fx.voices.get(player).copied().unwrap_or(0);
                fx.fire(&[ev::EXERTION, pa, pd, voice]);
                fx.say(speech.as_deref_mut(), player, 9, (pa, pd));
            }
            // A steal or a counter (slot 15, `0x1a63e0`): the crowd's call,
            // the stealer's line 10 and 0x49 with the stealer's flag +0xa6
            // bit 0 (`FUN_0016e9b0`, the flag `0x148378` tests before it
            // hands a player the ball): the rewrite's reading, the stealer
            // holding the ball, as 0x39 reads the blocker's.
            Event::Steal { player, .. } | Event::Counter { player, .. } => {
                let (pa, pd) = at(player_at(player));
                fx.fire(&[ev::CROWD_CALL, i32::from(leads(w, player))]);
                fx.say(speech.as_deref_mut(), player, 10, (pa, pd));
                let holds = w.ball.state == BallState::Held(player);
                fx.fire(&[ev::STEAL, pa, pd, 1000, i32::from(holds)]);
                // A counter that takes the ball knocks the handler back
                // (slot 74, level 1, the collision posting at `0x134c14`):
                // the body sound 0x4f 0 where the handler stumbles.
                if let Event::Counter { from, .. } = *event {
                    let (fa, fd) = at(player_at(from));
                    fx.fire(&[ev::BODY, fa, fd, 1000, 0]);
                }
            }
            // The tip-off: the winner takes the referee's toss (ball state
            // 7) and passes at once (`FUN_0014cb08`). The take posts slot 22
            // (`0x1a5d10`, class `0x3c65e0`): the crowd's 0x25, and the
            // commentator's override (+0x68) cleared.
            _ if tip_taken(w, event) && !fx.tipped => {
                fx.tipped = true;
                fx.fire(&[ev::TIP_CROWD]);
                if let Some(speech) = speech.as_deref_mut() {
                    speech.override_busy = false;
                }
            }
            // A trick's start (slot 2, `0x1a61b8`): the game's levels count
            // from 0; 0..2 get a sweetener, the higher ones a music stinger
            // instead (`song.rs`); then the signature sound for four
            // players' own moves (else event 0x4b, which the routing
            // `0x19ed30` drops).
            Event::TrickStart {
                player,
                level,
                script,
            } => {
                let game_level = i32::from(level) - 1;
                let (a, d) = at(player_at(player));
                if (0..3).contains(&game_level) {
                    fx.fire(&[ev::SWEETENER, a, d, 1000, 7 + game_level]);
                }
                let bit = fx.signatures.get(player).copied().unwrap_or(0);
                if let Some(kind) = trick_signature(script, bit) {
                    fx.fire(&[ev::SIGNATURE, a, kind]);
                }
            }
            Event::Trick {
                player,
                level,
                fakeout,
                ..
            } => {
                let (a, d) = at(player_at(player));
                // The move ends (slot 13, `FUN_001a5a78`, posted by the
                // actor's update as bit 10 drops with the ball held,
                // `0x157e44`, its word +8 the qualifier actor+0x218): HUD
                // kind 4; with a defender faked out, the crowd's 0x29 and
                // the player's taunt (category 3, no draw of its own).
                fx.fire(&[ev::HUD, side(team_of(player)), 4]);
                if fakeout.is_some() {
                    fx.fire(&[ev::FALL_CROWD]);
                    fx.say(speech.as_deref_mut(), player, 3, (a, d));
                }
                // A faked-out defender is knocked down (`FUN_001a5288`):
                // 0x4f's kind is the knockdown's level minus one — kind 0
                // a stagger, kind 1 the fall — and a fall (the knockdown's
                // level 2) also posts sweetener 5, its own sound. A pick
                // or a trick counter only stumbles, below.
                if let Some(defender) = fakeout {
                    let (fa, fd) = at(player_at(defender));
                    if level >= 2 {
                        fx.fire(&[ev::BODY, fa, fd, 1000, 1]);
                        fx.fire(&[ev::SWEETENER, fa, fd, 1000, 5]);
                    } else {
                        fx.fire(&[ev::BODY, fa, fd, 1000, 0]);
                    }
                }
            }
            Event::Dive { player } => {
                let (a, d) = at(player_at(player));
                let voice = fx.voices.get(player).copied().unwrap_or(0);
                fx.fire(&[ev::EXERTION, a, d, voice]);
            }
            // The dribbled ball on the floor (slot 31 from the held ball,
            // `0x1a39a8`): the floor's sound at the ball by its speed.
            Event::Dribble { speed, .. } => {
                let (a, d) = at(ball);
                let level = contact_level(speed);
                fx.fire(&[ev::FLOOR, a, d, level.saturating_mul(4).min(1000)]);
            }
            // Callback 27 after a slam (slot 44, `0x1a50b8`): 0x44 at the
            // dunker, always at 1000.
            Event::SlamShake { player } => {
                let (a, d) = at(player_at(player));
                fx.fire(&[ev::BOUNCE, a, d, 1000]);
            }
            // The pick's call (slot 72, `0x1a4c08`): category 6 (mask
            // `1 << 6`, action mask 1), said by the offence's third player
            // (actor 2, or 5 with side 1 on offence: game+0x110), whoever
            // set the pick; the message's words go unread.
            Event::PickCall { .. } => {
                let p = third(w, w.possession);
                fx.say(speech.as_deref_mut(), p, 6, at(player_at(p)));
            }
            Event::Pick { screener, defender } => {
                let (a, d) = at(player_at(screener));
                let voice = fx.voices.get(screener).copied().unwrap_or(0);
                fx.fire(&[ev::EXERTION, a, d, voice]);
                // The screen's contact (slot 74, posting at `0x136198`):
                // level 1 as the defender stumbles (level 2, a fall, adds
                // sweetener 5 in `0x1a5288`; picks here only stumble).
                let (da, dd) = at(player_at(defender));
                fx.fire(&[ev::BODY, da, dd, 1000, 0]);
            }
            // Slot 66 (`0x1a3638`): a full meter pauses speech with its
            // queue cleared (`FUN_001ad958(manager, 1, 1)`), starts loop 0x22,
            // and records whether the full meter is Level 2 at listener +0x10.
            Event::GamebreakerReady { team } => {
                let t = team.min(1);
                let level2 = w.teams[t].gamebreaker() >= 2;
                fx.ready_level2[t] = level2;
                fx.fire(&[ev::HUD, side(team), if level2 { 0x12 } else { 2 }]);
                fx.start_loop(&[ev::READY_LOOP]);
                if let Some(speech) = speech.as_deref_mut() {
                    speech.pause(true);
                }
            }
            // Slot 67 (`0x1a3308`): the meter drops; fires HUD 0x13 (Level 2)
            // or 3 (Level 1), and when the other team's meter (`FUN_001a7740`)
            // is not full, stops loop 0x22 and resumes speech with its queue
            // cleared (`FUN_001ad9d0(manager, 1, 1)`).
            Event::MeterDropped { team } => {
                let t = team.min(1);
                let other = 1 - t;
                let kind = if std::mem::take(&mut fx.ready_level2[t]) {
                    0x13
                } else {
                    3
                };
                fx.fire(&[ev::HUD, side(team), kind]);
                if !w.teams[other].meter_full() {
                    fx.stop_loop(ev::READY_LOOP);
                    if let Some(speech) = speech.as_deref_mut() {
                        speech.resume(true);
                    }
                }
            }
            // Slot 64 (`0x1a3130`): a Level 2 the court stages
            // (`FUN_00141298` finds its family, which is when the world's
            // staged sequence starts) plays transition 3; any other starts
            // the loop 0x21 (`FUN_0019ee90`) and transition 1.
            Event::Gamebreaker { player, level } => {
                fx.breaking = w.players.get(player).map(|p| p.team.min(1));
                fx.level2 = level >= 2 && (w.sequence.is_some() || w.staged_start.is_some());
                if fx.level2 {
                    fx.fire(&[ev::TRANSITION, 3]);
                } else {
                    fx.start_loop(&[ev::GAMEBREAKER_LOOP, 0]);
                    fx.fire(&[ev::TRANSITION, 1]);
                }
            }
            // Slots 70 and 71 (`0x1a3868`, `0x1a3498`): a pocket stops loop
            // 0x22 and resumes speech only when the other team's meter
            // (`FUN_001a7740`) is not full, then fires HUD 0x10; a cancel
            // always stops loop 0x22 and resumes speech.
            Event::Pocket { team } => {
                let other = 1 - team.min(1);
                if !w.teams[other].meter_full() {
                    fx.stop_loop(ev::READY_LOOP);
                    if let Some(speech) = speech.as_deref_mut() {
                        speech.resume(true);
                    }
                }
                fx.fire(&[ev::HUD, side(team), 0x10]);
            }
            Event::Cancel { team } => {
                fx.ready_level2[1 - team.min(1)] = false;
                fx.fire(&[ev::CROWD, 1]);
                fx.stop_loop(ev::READY_LOOP);
                if let Some(speech) = speech.as_deref_mut() {
                    speech.resume(false);
                }
            }
            Event::Combo { team, points, .. } if points > 5000 => {
                fx.fire(&[ev::HUD, side(team), if points > 12_000 { 7 } else { 6 }]);
            }
            Event::ShotClockViolation { team } => {
                fx.fire(&[ev::HUD, side(team), 0xb]);
                // A word on it (slot 52): the violators, then next time
                // the other side.
                fx.turns[1] += 1;
                let (who, category) = if fx.turns[1] % 2 == 1 {
                    (team, 4)
                } else {
                    (1 - team.min(1), 8)
                };
                let p = third(w, who);
                fx.say(speech.as_deref_mut(), p, category, at(player_at(p)));
            }
            Event::GameOver { .. } => {
                fx.fire(&[ev::CROWD_BIG, 1]);
                fx.stop_loop(ev::READY_LOOP);
                fx.stop_loop(ev::GAMEBREAKER_LOOP);
                // If a team won while a Gamebreaker meter was full, READY_LOOP
                // held speech paused; resume without clearing the queue so the
                // closing commentary line (`word_less(6)`) still plays.
                if let Some(speech) = speech.as_deref_mut() {
                    speech.resume(false);
                }
            }
            _ => {}
        }
    }

    // The shot clock's last seconds (slot 48): a beep each second under 9.
    let call_coin = tick
        .events
        .iter()
        .any(|e| matches!(e, Event::ShotClockCall { coin: true }));
    let (next_clock, beep, five_sec_call, twenty_one_call) = shot_clock_cue(
        fx.shot_clock,
        w.shot_clock,
        matches!(w.phase, Phase::Live),
        tick.replay,
        call_coin,
    );
    if beep {
        fx.fire(&[ev::HUD, side(w.possession), 10]);
    }
    // The calls (slot 48): five seconds left, the offence; at 21, now
    // and then, the defence.
    if five_sec_call {
        let p = third(w, w.possession);
        fx.say(speech.as_deref_mut(), p, 2, at(player_at(p)));
    }
    fx.shot_clock = next_clock;
    // At 21 the handler's `rand() & 1` (`0x1a5cb4`), drawn by the
    // simulation from the game's generator (`Event::ShotClockCall`).
    if twenty_one_call {
        let p = third(w, 1 - w.possession.min(1));
        fx.say(speech, p, 7, at(player_at(p)));
    }
}

fn shot_clock_cue(
    prev: i32,
    shot_clock: f32,
    live: bool,
    replay: bool,
    call_coin: bool,
) -> (i32, bool, bool, bool) {
    if replay || !live {
        return (prev, false, false, false);
    }
    let left = shot_clock.ceil() as i32;
    let changed = left != prev;
    (
        left,
        changed && left < 9 && left > 0,
        changed && left == 5,
        call_coin,
    )
}

/// `0x1a74f8`: a contact's speed (per update) as its sound's level, the
/// speed times 500 truncated, its size, at most 1000.
fn contact_level(speed: f32) -> i32 {
    ((speed.abs() * 500.0).trunc() as i32).min(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(volume: u16) -> VoiceParams {
        VoiceParams {
            pitch: 0x1000,
            volume,
            azimuth: 0,
            spread: 0,
            reverb: 0,
            level: 0x7fff,
        }
    }

    /// A loop plays its last frame, then its first: no frame dropped, no
    /// seam (`0x87` is the last frame looped).
    #[test]
    fn a_loop_runs_from_its_end_frame_straight_to_its_start() {
        let data: Arc<[f32]> = (0..6).map(|k| k as f32).collect();
        let src = Src::Pcm {
            data,
            channels: 1,
            looping: Some((2, 4)),
        };
        let mut v = Voice::new(1, src, RATE, params(0x7fff));
        let got: Vec<f32> = (0..10).map(|_| v.frame()[0]).collect();
        assert_eq!(got, [0.0, 1.0, 2.0, 3.0, 4.0, 2.0, 3.0, 4.0, 2.0, 3.0]);
    }

    /// A playing voice's volume change ramps over 16 frames.
    #[test]
    fn a_volume_change_ramps_over_sixteen_frames() {
        let data: Arc<[f32]> = vec![1.0; 64].into();
        let src = Src::Pcm {
            data,
            channels: 1,
            looping: None,
        };
        let mut v = Voice::new(1, src, RATE, params(0));
        v.frame();
        v.set(params(0x7fff));
        let mut seen = Vec::new();
        for _ in 0..20 {
            seen.push(v.gain_now()[0]);
            v.ramp_left = v.ramp_left.saturating_sub(1);
        }
        assert_eq!(seen[0], 0.0);
        assert!(seen.windows(2).take(16).all(|w| w[1] > w[0]), "{seen:?}");
        assert!((seen[16] - 1.0).abs() < 1e-6 && seen[19] == seen[16]);
    }

    #[test]
    fn floor_contact_uses_the_animated_height_drop_once() {
        let mut contacts = FloorContacts::default();
        assert!(contacts.begin(1, true, 1));
        assert_eq!(contacts.sample(0, Some(2.0)), None);
        assert!(contacts.begin(2, true, 1));
        assert_eq!(contacts.sample(0, Some(1.5)), Some(250));
        assert!(
            !contacts.begin(2, true, 1),
            "one sample per simulation tick"
        );
        assert!(contacts.begin(3, true, 1));
        assert_eq!(contacts.sample(0, Some(1.0)), None, "already on the floor");
        assert!(contacts.begin(4, true, 1));
        assert_eq!(contacts.sample(0, Some(4.0)), None, "getting up is silent");
        assert!(contacts.begin(5, true, 1));
        assert_eq!(contacts.sample(0, Some(1.0)), Some(1000));
        // `cvt.w.s` truncates: a 0.1999 drop is 99, not 100.
        assert!(contacts.begin(6, true, 1));
        assert_eq!(contacts.sample(0, Some(1.6999)), None);
        assert!(contacts.begin(7, true, 1));
        assert_eq!(contacts.sample(0, Some(1.5)), Some(99));
    }

    #[test]
    fn floor_contact_resets_across_replays_and_rewinds() {
        let mut contacts = FloorContacts::default();
        assert!(contacts.begin(10, true, 1));
        assert_eq!(contacts.sample(0, Some(2.0)), None);
        assert!(!contacts.begin(11, false, 1));
        assert!(contacts.begin(12, true, 1));
        assert_eq!(
            contacts.sample(0, Some(1.0)),
            None,
            "no replay boundary impact"
        );
        assert!(contacts.begin(13, true, 1));
        assert_eq!(contacts.sample(0, Some(2.0)), None);
        assert!(contacts.begin(1, true, 1));
        assert_eq!(
            contacts.sample(0, Some(1.0)),
            None,
            "no rollback boundary impact"
        );
    }

    #[test]
    fn floor_contact_ignores_staggers_and_missing_rigs() {
        let mut contacts = FloorContacts::default();
        assert!(contacts.begin(1, true, 2));
        assert_eq!(contacts.sample(0, Some(2.0)), None);
        assert_eq!(
            contacts.sample(1, Some(1.0)),
            None,
            "first sample is silent"
        );
        assert!(contacts.begin(2, true, 2));
        assert_eq!(
            contacts.sample(0, Some(1.8)),
            None,
            "stagger stays above threshold"
        );
        assert_eq!(contacts.sample(1, Some(f32::NAN)), None);
        assert!(contacts.begin(3, true, 2));
        assert_eq!(
            contacts.sample(0, None),
            None,
            "a missing rig clears its history"
        );
        assert_eq!(
            contacts.sample(1, Some(0.5)),
            None,
            "invalid height clears history"
        );
        assert!(contacts.begin(4, true, 2));
        assert_eq!(
            contacts.sample(0, Some(1.0)),
            None,
            "no impact from a missing rig's earlier pose"
        );
    }

    #[test]
    fn disc_fall_clips_cross_the_original_joint_threshold() {
        let Some(mut iso) = iso() else {
            eprintln!("STREET_ISO not set; skipping");
            return;
        };
        let skeleton = street_assets::player::skeleton(&mut iso).expect("player skeleton");
        let clips = street_render::animation::Clips::load(&mut iso, &crate::clip::STUMBLES)
            .expect("stumble clips");
        let mut impacts = 0;
        for name in crate::clip::STUMBLES {
            let clip = clips.get(name).expect("loaded stumble clip");
            let mut contacts = FloorContacts::default();
            for frame in 0..clip.frames() {
                let y = clip
                    .joint_position(&skeleton, 10, frame as f32, false, true)
                    .expect("joint 10")
                    .y;
                assert!(contacts.begin(frame as u64, true, 1));
                if let Some(intensity) = contacts.sample(0, Some(y)) {
                    eprintln!(
                        "{name}: joint 10 floor contact at frame {frame}, intensity {intensity}"
                    );
                    impacts += 1;
                }
            }
        }
        assert!(
            impacts > 0,
            "the played fall clips reach the traced floor threshold"
        );
    }

    #[test]
    fn disc_floor_observer_accepts_dives_and_keeps_locomotion_silent() {
        let Some(mut iso) = iso() else {
            eprintln!("STREET_ISO not set; skipping");
            return;
        };
        let skeleton = street_assets::player::skeleton(&mut iso).expect("player skeleton");
        let names = [
            crate::clip::DIVE,
            crate::clip::STAND,
            crate::clip::DEFEND,
            crate::clip::WALK,
            crate::clip::RUN,
            crate::clip::TURBO,
            crate::clip::STAND_BALL,
            crate::clip::WALK_BALL,
            crate::clip::RUN_BALL,
            crate::clip::TURBO_BALL,
        ];
        let clips = street_render::animation::Clips::load(&mut iso, &names).expect("action clips");
        for name in names {
            let clip = clips.get(name).expect("loaded action clip");
            let mut contacts = FloorContacts::default();
            let mut impacts = 0;
            for frame in 0..clip.frames() {
                let y = clip
                    .joint_position(&skeleton, 10, frame as f32, false, true)
                    .expect("joint 10")
                    .y;
                assert!(contacts.begin(frame as u64, true, 1));
                impacts += usize::from(contacts.sample(0, Some(y)).is_some());
            }
            if name == crate::clip::DIVE {
                assert!(
                    impacts > 0,
                    "a real dive reaches the body-contact threshold"
                );
            } else {
                assert_eq!(impacts, 0, "ordinary locomotion is silent: {name}");
            }
        }
    }

    fn iso() -> Option<street_assets::iso::Iso<std::io::BufReader<std::fs::File>>> {
        let path = std::env::var("STREET_ISO").ok()?;
        street_assets::iso::Iso::open(path).ok()
    }

    /// Runs the scripts and the mix for `ms`, returning the mix's RMS.
    fn listen(fx: &mut Effects, src: &mut SfxSource, ms: u32) -> f32 {
        let mut sum = 0f64;
        let mut n = 0u64;
        for _ in 0..ms / 10 {
            fx.run(10.0);
            for _ in 0..(RATE / 100 * 2) {
                let s = src.next().unwrap_or(0.0);
                sum += f64::from(s * s);
                n += 1;
            }
        }
        (sum / n.max(1) as f64).sqrt() as f32
    }

    /// Takes one queued voice after its latest gain update, without mixing in
    /// other banks' crowd and court voices.
    fn queued_voice(fx: &mut Effects, bank: usize, offset: u32) -> Voice {
        let mut voice = None;
        let mut id = None;
        let mut bus = fx.bus.lock().expect("audio bus");
        for command in bus.commands.drain(..) {
            match command {
                Cmd::Start {
                    id: started,
                    src:
                        src @ Src::Stream {
                            bank: source_bank,
                            offset: source_offset,
                            ..
                        },
                    rate,
                    params,
                } if source_bank == bank && source_offset == offset => {
                    assert!(voice.is_none(), "one start for the selected stream");
                    id = Some(started);
                    voice = Some(Voice::new(started, src, rate, params));
                }
                Cmd::Update(updated, params) if Some(updated) == id => {
                    if let Some(voice) = voice.as_mut() {
                        voice.set(params);
                    }
                }
                _ => {}
            }
        }
        voice.expect("selected speech stream start was queued")
    }

    /// The AST offset of a PLAY selector's stream (node 27 of module 0x1f6e).
    fn selected_stream_offset(program: &Program, stream: u16) -> u32 {
        let play = &program
            .modules
            .iter()
            .find(|m| m.id == 0x1f6e)
            .expect("native player speech module")
            .nodes[27];
        let sound = play.table[usize::from(stream)] as u16;
        assert_eq!(sound >> 14, 3, "player line selects a streamed sound");
        program.streams[usize::from(sound & 0x3fff)].offset
    }

    /// RMS of a single AEMS voice through the same pan and mono fold as the
    /// game mix.
    fn voice_rms(voice: &mut Voice, ms: usize) -> f32 {
        let frames = RATE as usize * ms / 1000;
        let mut sum = 0.0f64;
        for _ in 0..frames {
            let [left, right] = voice.frame();
            let [left, right] = crate::audio::mono(left * voice.gains[0], right * voice.gains[1]);
            sum += f64::from((left * left + right * right) * 0.5);
        }
        (sum / frames.max(1) as f64).sqrt() as f32
    }

    #[test]
    fn signature_sounds_need_their_players_own_moves() {
        // `0x45be70`'s table by record id, then slots 2 and 4's pairs.
        assert_eq!(signature_bit(147), 1, "Biggie Little");
        assert_eq!(signature_bit(150), 0);
        assert_eq!(signature_bit(140), 0);
        assert_eq!(trick_signature(18, signature_bit(147)), Some(5));
        assert_eq!(trick_signature(18, signature_bit(148)), None);
        assert_eq!(trick_signature(60, signature_bit(145)), Some(6));
        assert_eq!(dunk_signature(56, signature_bit(146)), Some(0));
        assert_eq!(dunk_signature(53, signature_bit(146)), None);
    }

    #[test]
    fn every_other_time_is_the_odd_counts() {
        let mut count = 0;
        let fired: Vec<bool> = (0..5).map(|_| every_other(&mut count)).collect();
        assert_eq!(fired, [true, false, true, false, true]);
        // Shared: a block take-off after a shot that grunted stays quiet.
        let mut shared = 0;
        assert!(every_other(&mut shared), "the shot grunts");
        assert!(!every_other(&mut shared), "the block jump does not");
    }

    #[test]
    fn court_start_release_preserves_native_controller_order() {
        let Some(mut iso) = iso() else { return };
        let (_, crowd, _) = courts::banks(Some(9));
        let program = Program::parse(&iso.read(crowd).unwrap()).unwrap();
        let module = program.modules.iter().position(|m| m.id == 0xf549).unwrap();
        for delay in [0.0, 5.0, 10.0] {
            let (mut fx, _) = Effects::load(
                &mut iso,
                Some(9),
                7,
                vec![0; 6],
                vec![Some(1); 6],
                &AudioSettings::default(),
            )
            .expect("banks");
            fx.open_court();
            fx.run(delay);
            let before = fx.clock;
            fx.play_starts();
            assert_eq!(fx.clock - before, 10.0 - delay);
            fx.run(10.0);
            let graph = fx.engine.inspect(fx.banks.len() - 2, module).unwrap();
            assert_eq!(graph[40].2[0], 1, "release selects EDGE table value 1");
            assert_eq!(graph[43].2[0], 2, "SUM adds one to the edge value");
            assert_eq!(graph[59].2[0], 32767, "SELECT enables native volume");
            for _ in 0..100 {
                fx.run(10.0);
            }
            let graph = fx.engine.inspect(fx.banks.len() - 2, module).unwrap();
            let inputs = &graph[106].1;
            let expected = inputs.iter().skip(1).fold(inputs[0], |v, x| {
                ((i64::from(v) * i64::from(*x)) / 32767) as i32
            });
            assert_eq!(graph[106].2[0], expected);
            assert!(expected > 0, "native ramp product enables speech");
        }
    }

    /// The commentator's duck, loop 0x24 (`0x1ac9f8`, `FUN_0019ee90`): the
    /// court's crowd bank's mixer (module 62793 of `CRD_RUCK.ABK`, bank
    /// 0x750d) takes the three ducking percents on its inputs 0x9f551,
    /// 0x9f552 and 0xaf535, as a live capture of the original read them at
    /// `0x4baf70..0x4baf78` for every line; a second start keeps the duck
    /// held, and the release clears it.
    #[test]
    fn the_commentators_duck_steers_the_crowd_mixer_with_its_percents() {
        let Some(mut iso) = iso() else { return };
        let (mut fx, _bus) = Effects::load(
            &mut iso,
            Some(9),
            7,
            vec![0; 6],
            vec![Some(1); 6],
            &AudioSettings::default(),
        )
        .expect("banks");
        fx.open_court();
        fx.play_starts();
        for _ in 0..100 {
            fx.run(10.0);
        }
        let (slot, module) = (0..16)
            .find_map(|slot| {
                let p = fx.engine.bank(slot)?;
                (p.bank == 0x750d)
                    .then(|| p.modules.iter().position(|m| m.id == 62793))
                    .flatten()
                    .map(|m| (slot, m))
            })
            .expect("the crowd bank's mixer");
        let nodes: Vec<usize> = [0x9f551, 0x9f552, 0xaf535]
            .iter()
            .map(|&hash| {
                fx.engine.bank(slot).unwrap().modules[module]
                    .nodes
                    .iter()
                    .position(|n| n.hash == hash)
                    .expect("an input")
            })
            .collect();
        let inputs = |fx: &Effects| {
            let cells = fx.engine.inspect(slot, module).expect("the mixer runs");
            nodes.iter().map(|&n| cells[n].2[0]).collect::<Vec<i32>>()
        };
        assert!(!fx.ducked_for_commentary());
        fx.duck_for_commentary();
        assert!(fx.ducked_for_commentary());
        assert_eq!(inputs(&fx), [38, 40, 25]);
        fx.duck_for_commentary();
        fx.run(10.0);
        assert!(fx.ducked_for_commentary());
        fx.commentary_over();
        assert!(!fx.ducked_for_commentary());
        assert_eq!(inputs(&fx), [38, 40, 25], "released with its message");
    }

    /// G03 through the production path: requests from `fire_events`'s
    /// handlers post to the session's speech manager with their acceptance
    /// draw; the next tick's service takes the newest, drops the older one,
    /// chooses through `PLAYERS.EVT` with the same middleware draws an
    /// independent chooser makes, uses the line up, and plays it where the
    /// last speaker stands. With the commentator talking the line is still
    /// chosen and used up, but not played (`0x1ac9f8` type 0).
    #[test]
    fn player_speech_serves_the_newest_request_through_the_shared_middleware() {
        use street_audio::speech::{PlayerCatalog, PlayerRequest};
        let Some(mut iso) = iso() else { return };
        let (mut fx, bus) = Effects::load(
            &mut iso,
            Some(9),
            7,
            vec![0; 6],
            vec![Some(1); 6],
            &AudioSettings::default(),
        )
        .expect("banks");
        fx.open_court();
        fx.play_starts();
        // Four native ramps multiply into the speech control; let the
        // court's fade-in finish rather than override its volume.
        for _ in 0..100 {
            fx.run(10.0);
        }
        bus.0.lock().expect("audio bus").commands.clear();
        let mut speech = crate::audio::SpeechManager::default();
        speech.init(&mut iso, None);
        let mut expected = speech.middleware.random.clone();
        fx.say_launch(Some(&mut speech), 0, (10, 200));
        fx.say(Some(&mut speech), 2, 3, (30, 400));
        assert_eq!(speech.middleware.queue.count(speech::PLAYERS), 2);
        // `FUN_00363a10`: one acceptance draw per request.
        expected.mode0_index(100, u16::MAX);
        expected.mode0_index(100, u16::MAX);
        assert_eq!(speech.middleware.random, expected);
        let reference = speech
            .players
            .clone()
            .select_request(
                PlayerRequest {
                    voice: 1,
                    category_mask: 1 << 3,
                    shot_mask: 0,
                    action_mask: 2,
                },
                &mut expected,
            )
            .expect("a trick line");
        speech.clock += 1;
        let selected = crate::audio::serve_players(&mut speech, Some(&mut fx)).unwrap();
        assert_eq!(selected, reference, "the newest request, chosen natively");
        assert_eq!(speech.middleware.random, expected);
        assert!(
            speech.middleware.queue.is_empty(),
            "the older launch is dropped"
        );
        assert_eq!(speech.speaker, Some((2, (30, 400))));
        let header = speech
            .players
            .headers
            .by_slot(selected.history_key)
            .unwrap();
        assert_eq!(header.recent(), [selected.ordinal]);
        fx.run(200.0);
        let program = Program::parse(&iso.read(speech::PLAYER_BANK).expect("player bank"))
            .expect("native speech program");
        let bank = fx.banks.len() - 1;
        let offset = selected_stream_offset(&program, selected.stream);
        let mut voice = queued_voice(&mut fx, bank, offset);
        assert!(
            voice.gains.iter().any(|gain| *gain > 0.0),
            "the line has gain"
        );
        assert!(
            voice_rms(&mut voice, 500) > 0.0,
            "the selected line is audible"
        );

        speech.commentary_playing = true;
        let started = fx.next;
        fx.say_launch(Some(&mut speech), 0, (10, 200));
        speech.clock += 1;
        let quiet = crate::audio::serve_players(&mut speech, Some(&mut fx)).unwrap();
        assert_eq!(quiet.catalog, PlayerCatalog::Shot);
        assert_eq!(fx.next, started, "no 0x1f while Bobbito talks");
        let shot = speech.players.headers.by_slot(quiet.history_key).unwrap();
        assert_eq!(
            shot.recent(),
            [quiet.ordinal],
            "chosen and used up all the same"
        );

        // A staged script holds a request back before its draw.
        fx.staged = Some((0, 0));
        let before = speech.middleware.random.clone();
        fx.say(Some(&mut speech), 0, 3, (0, 200));
        assert_eq!(speech.middleware.random, before);
        assert!(speech.middleware.queue.is_empty());
    }

    /// The request masks are the raw `jal 0x1ad068` sites' immediates:
    /// `a2` the action mask, `a3` the category bit, `t0` the shot mask.
    #[test]
    fn player_request_masks_are_the_executables_call_site_immediates() {
        let Some(mut iso) = iso() else { return };
        let elf = iso.read("/SLUS_206.51").unwrap();
        let word = |a: u32| street_assets::scripts::executable_words(&elf, a, 1).unwrap()[0];
        // (jal site, handler category) for every caller.
        let sites = [
            (0x1a41cc, 5),
            (0x1a4594, 14),
            (0x1a45b4, 4),
            (0x1a48a4, 14),
            (0x1a4c40, 6),
            (0x1a4e0c, 9),
            (0x1a5ba4, 3),
            (0x1a5c34, 2),
            (0x1a5cd8, 7),
            (0x1a651c, 10),
            (0x1a661c, 0),
            (0x1a6668, 1),
            (0x1a6dd8, 4),
            (0x1a6e18, 8),
        ];
        for (site, category) in sites {
            assert_eq!(word(site), 0x0c00_0000 | (0x1ad068 >> 2), "{site:#x}");
            let mut regs = std::collections::HashMap::new();
            for a in (site - 0x24..=site + 4).step_by(4) {
                let w = word(a);
                let (op, rs, rt) = (w >> 26, (w >> 21) & 31, (w >> 16) & 31);
                if op == 9 && rs == 0 {
                    regs.insert(rt, w & 0xffff);
                } else if op == 0 && rs == 0 && rt == 0 && matches!(w & 0x3f, 0x21 | 0x25 | 0x2d) {
                    regs.insert((w >> 11) & 31, 0); // move rd, zero
                }
            }
            let (a2, a3, t0) = (regs[&6], regs[&7], regs.get(&8).copied().unwrap_or(0));
            assert_eq!(a3, 1 << category, "{site:#x} category");
            assert_eq!(a2, request_mask(category), "{site:#x} action mask");
            if category == 14 {
                assert!(t0 == 1 || t0 == 2, "{site:#x} shot mask");
            } else {
                assert_eq!(t0, 0, "{site:#x} shot mask");
            }
        }
        // The jump-shot launch (`0x1a48a4`, slot 11 kind 2) asks shot mask 1.
        assert_eq!(word(0x1a48a8), 0x2408_0001, "addiu t0, zero, 1");
    }

    /// Slot 76's handler fires the body, the crowd's 0x29 and the grunt,
    /// and the same call makes the spectators gasp at `FUN_001a75a8`'s share.
    #[test]
    fn floor_contact_fires_the_crowds_gasp_with_its_sounds() {
        let Some(mut iso) = iso() else { return };
        let (mut fx, _bus) = Effects::load(
            &mut iso,
            Some(9),
            7,
            vec![0; 6],
            vec![Some(1); 6],
            &AudioSettings::default(),
        )
        .expect("banks");
        fx.open_court();
        fx.play_starts();
        let before = fx.next;
        floor_contact(&mut fx, 4, (0, 200), 250);
        fx.run(50.0);
        assert!(
            fx.next > before,
            "the body, crowd and grunt events start voices"
        );
    }

    /// The tip-off's take is the one pass while the referee's toss is up.
    #[test]
    fn the_tip_off_take_is_found_once_on_a_real_toss() {
        let players = (0..6)
            .map(|k| {
                street_sim::Player::new(
                    k / 3,
                    [if k < 3 { -2.0 } else { 2.0 }, (k % 3) as f32 * 6.0],
                    0.0,
                )
            })
            .collect();
        let hoop = |x: f32| street_sim::Hoop {
            rim: [x, 11.75, 0.0],
            rim_radius: 0.75,
        };
        let mut w = street_sim::World::new(
            [hoop(37.0), hoop(-37.0)],
            players,
            street_sim::Rules::default(),
            1,
        );
        w.start_opening_toss();
        let mut takes = Vec::new();
        for _ in 0..600 {
            w.step(&[street_sim::Input::default(); 6]);
            takes.extend(w.events.iter().filter(|e| tip_taken(&w, e)).copied());
            if w.opening_toss == street_sim::OpeningToss::None {
                break;
            }
        }
        assert_eq!(takes.len(), 1, "{takes:?}");
        assert!(matches!(takes[0], Event::Pass { .. }));
        assert_eq!(w.opening_toss, street_sim::OpeningToss::None);
    }

    #[test]
    fn the_court_and_its_effects_make_sound() {
        let Some(mut iso) = iso() else {
            eprintln!("STREET_ISO not set; skipping");
            return;
        };
        for court in [Some(9), Some(4), None] {
            let (mut fx, bus) = Effects::load(
                &mut iso,
                court,
                7,
                vec![0; 6],
                vec![Some(1); 6],
                &AudioSettings::default(),
            )
            .expect("banks");
            let mut src = bus.decoder();
            assert!(
                listen(&mut fx, &mut src, 300) < 1e-6,
                "silent before the court opens"
            );
            fx.open_court();
            let hushed = listen(&mut fx, &mut src, 1500);
            fx.play_starts();
            let crowd = listen(&mut fx, &mut src, 2000);
            eprintln!("{court:?}: crowd {hushed} hushed, {crowd} after the tip");
            assert!(crowd > 0.002, "{court:?}: the crowd plays ({crowd})");
            // A dribble, a catch, a passout's bounce: each adds to the
            // crowd.
            for msg in [
                vec![ev::FLOOR, 0, 200, 1000],
                vec![ev::REBOUND, 0, 200],
                vec![ev::PASSOUT, 0, 1000, 1],
                vec![ev::HUD, 0x2000, 9],
                vec![ev::EXERTION, 0, 200, 1],
                // A block's swing, a reach (slots 7, 8), a body knocked
                // off balance (slot 74).
                vec![ev::SWEETENER, 0, 200, 1000, 11],
                vec![ev::SWEETENER, 0, 200, 1000, 12],
                vec![ev::BODY, 0, 200, 1000, 0],
                // The knockdown and then the contact with the floor,
                // with the crowd's separate reaction (slots 74 and 76).
                vec![ev::BODY, 0, 200, 1000, 1],
                vec![ev::BODY, 0, 200, 250, 2],
                vec![ev::FALL_CROWD],
                vec![ev::SWEETENER, 0, 200, 1000, 5],
            ] {
                let before = fx.next;
                fx.fire(&msg);
                listen(&mut fx, &mut src, 50);
                if court.is_none() && msg[0] == ev::FALL_CROWD {
                    // Street School's event map has no fall crowd voice.
                    assert_eq!(fx.next, before);
                    continue;
                }
                assert!(
                    fx.next > before,
                    "{court:?}: event {:#x} started a voice",
                    msg[0]
                );
            }
            // A player talks: a line of voice 1 from the stream file.
            let before = fx.next;
            let mut speech = crate::audio::SpeechManager::default();
            speech.init(&mut iso, None);
            fx.say(Some(&mut speech), 0, 3, (0, 200));
            speech.clock += 1;
            crate::audio::serve_players(&mut speech, Some(&mut fx));
            let talk = listen(&mut fx, &mut src, 400);
            assert!(fx.next > before, "{court:?}: a player line played");
            eprintln!("{court:?}: with a line {talk}");
            let loud = listen(&mut fx, &mut src, 300);
            eprintln!("{court:?}: with effects {loud}");
            assert!(
                loud > crowd * 0.5,
                "{court:?}: effects over the crowd ({loud} vs {crowd})"
            );
        }
    }

    #[test]
    fn active_staged_script_dispatches_intro_sounds_and_suppresses_replays() {
        let part = crate::intro::Part {
            script: 29,
            plan: street_sim::gamebreaker::SequencePlan {
                script: 29,
                kind: 0,
                frame_count: 100,
                actors: Vec::new(),
                curves: Vec::new(),
                ball_cues: Vec::new(),
                controls: Default::default(),
                finishes: Vec::new(),
            },
            actors: [None; 7],
            mirrored: true,
            hoop: 0,
            cast_only: true,
            draws: Vec::new(),
        };
        let mut intro = crate::intro::MatchIntro::showing(part);
        intro.frame = 42.5;
        assert_eq!(
            active_staged_script(None, Some(&intro), false),
            Some((29, 42, true))
        );
        // Suppressed during intro replay or match replay.
        intro.phase = crate::intro::Phase::Replay(10.0);
        assert_eq!(active_staged_script(None, Some(&intro), false), None);
        intro.phase = crate::intro::Phase::Play;
        assert_eq!(active_staged_script(None, Some(&intro), true), None);
        // Sequence takes precedence over intro.
        let seq = street_sim::gamebreaker::Sequence {
            script: 3,
            shooter: 0,
            team: 0,
            level: 2,
            frame: 15,
            held: 0,
            actors: [None; 7],
            native_clocks: [None; 7],
            resume_pending: false,
            finishing: 0,
        };
        assert_eq!(
            active_staged_script(Some(seq), Some(&intro), false),
            Some((3, 15, seq.mirrored()))
        );
        assert_eq!(active_staged_script(Some(seq), Some(&intro), true), None);
    }

    #[test]
    fn voice_frame_handles_length_one_loop_huge_step_and_zero_channels() {
        let mut v = Voice::new(
            7,
            Src::Pcm {
                data: Arc::from([0.5f32]),
                channels: 1,
                looping: Some((0, 0)),
            },
            RATE,
            params(0x7fff),
        );
        v.pos = 1e9;
        let sample = v.frame();
        assert_eq!(sample, [0.5, 0.5]);
        assert!(!v.done);

        let mut zero_ch = Voice::new(
            8,
            Src::Pcm {
                data: Arc::from([0.25f32]),
                channels: 0,
                looping: None,
            },
            RATE,
            params(0x7fff),
        );
        assert_eq!(zero_ch.frame(), [0.0, 0.0]);
        assert!(zero_ch.done);
    }

    #[test]
    fn dropping_sfx_source_marks_active_voices_finished() {
        let bus = Arc::new(Mutex::new(Bus::default()));
        {
            let src = SfxSource {
                bus: bus.clone(),
                voices: vec![Voice::new(
                    42,
                    Src::Pcm {
                        data: Arc::from([0.0f32; 4]),
                        channels: 1,
                        looping: Some((0, 3)),
                    },
                    RATE,
                    params(0x7fff),
                )],
                block: Vec::new(),
                at: 0,
            };
            let _ = src.voices.len();
        }
        assert_eq!(bus.lock().unwrap().finished, vec![42]);
    }

    #[test]
    fn shot_clock_cue_ignores_replays_and_keeps_same_second_call() {
        // Replay never updates prev or fires cues.
        assert_eq!(
            shot_clock_cue(21, 5.0, true, true, true),
            (21, false, false, false)
        );
        // Same ceiled second (21.0 -> 20.975) still fires the 21s defensive call.
        assert_eq!(
            shot_clock_cue(21, 20.975, true, false, true),
            (21, false, false, true)
        );
        // Crossing into 5 fires both the beep and the 5s call.
        assert_eq!(
            shot_clock_cue(6, 4.9, true, false, false),
            (5, true, true, false)
        );
    }

    #[test]
    fn voice_plays_loop_intro_and_final_frame_and_contact_level_handles_neg_inf() {
        let mut looped = Voice::new(
            1,
            Src::Pcm {
                data: Arc::from([0.1f32, 0.2, 0.3, 0.4, 0.5]),
                channels: 1,
                looping: Some((2, 4)),
            },
            RATE,
            params(0x7fff),
        );
        let first = looped.frame()[0];
        assert!((first - 0.1).abs() < 1e-5, "got {first}");

        let mut single = Voice::new(
            2,
            Src::Pcm {
                data: Arc::from([0.75f32]),
                channels: 1,
                looping: None,
            },
            RATE,
            params(0x7fff),
        );
        let sample = single.frame()[0];
        assert!(sample > 0.0, "single-frame clip should play: {sample}");
        assert!(!single.done);
        let _ = single.frame();
        assert!(single.done);

        assert_eq!(contact_level(f32::NEG_INFINITY), 1000);
        assert_eq!(contact_level(-1.0), 500);
    }

    fn empty_effects() -> (Effects, SfxBus) {
        let map = EventMap {
            param_actions: Vec::new(),
            start_actions: Vec::new(),
            events: Vec::new(),
            globals: Vec::new(),
        };
        let bus = Arc::new(Mutex::new(Bus::default()));
        let fx = Effects {
            engine: Engine::new(map, 1),
            banks: Vec::new(),
            bus: bus.clone(),
            alive: HashMap::new(),
            next: 0,
            pending: 0.0,
            loops: HashMap::new(),
            replaying: false,
            started: true,
            court_start_pending: false,
            shot_clock: i32::MAX,
            voices: Vec::new(),
            heavy_shoes: Vec::new(),
            speakers: Vec::new(),
            signatures: Vec::new(),
            clock: 0.0,
            tipped: false,
            turns: [0; 2],
            exertions: 0,
            reaches: 0,
            block_flag: false,
            level2: false,
            ready_level2: [false; 2],
            breaking: None,
            level: 10,
            percents: &FE_GLOBALS,
            staged: None,
        };
        (fx, SfxBus(bus))
    }

    #[test]
    fn meter_dropped_resumes_speech_with_queue_cleared() {
        let (fx, _bus) = empty_effects();
        let mut speech = crate::audio::SpeechManager::default();
        let event = speech::SpeechEvent {
            id: 4,
            hold: 200,
            priority: 500,
            chance: 100,
            word_predicates: Vec::new(),
            repeat: 0,
            branches: Vec::new(),
        };
        assert!(speech.middleware.post(
            &event,
            speech::COMMENTARY,
            0,
            speech::words_packet(4, &[])
        ));
        speech.pause(false);
        assert!(speech.paused);
        assert!(!speech.middleware.queue.is_empty());

        let players = (0..6)
            .map(|k| street_sim::Player::new(k / 3, [0.0, k as f32], 0.0))
            .collect();
        let world = street_sim::World::new(
            street_sim::Hoop::native(),
            players,
            street_sim::Rules::default(),
            1,
        );
        let mut app = App::new();
        app.world_mut()
            .spawn((SidelineCamera, GlobalTransform::IDENTITY));
        app.insert_resource(fx)
            .insert_resource(speech)
            .insert_resource(Sim {
                world,
                inputs: vec![street_sim::Input::default(); 6],
                call: String::new(),
                pass_style: vec![street_sim::PassStyle::Normal; 6],
            })
            .insert_resource(TickEvents {
                events: vec![Event::MeterDropped { team: 0 }],
                replay: false,
            })
            .init_resource::<Replay>()
            .add_systems(Update, fire_events);
        app.update();
        let after = app.world().resource::<crate::audio::SpeechManager>();
        assert!(!after.paused);
        assert!(
            after.middleware.queue.is_empty(),
            "FUN_001ad9d0(manager, 1, 1) clears the speech queue on MeterDropped"
        );
    }

    #[test]
    fn place_avoids_180_degree_flip_for_tiny_negative_z() {
        let cam = GlobalTransform::IDENTITY;
        // Camera looks down -Z, so local.z = +4e-7 maps to z = -1e-7 in (-1e-6, 0).
        let (left_pos, _) = place(&cam, Vec3::new(-10.0, 0.0, -4e-7));
        let (left_zero, _) = place(&cam, Vec3::new(-10.0, 0.0, 0.0));
        let (left_neg, _) = place(&cam, Vec3::new(-10.0, 0.0, 4e-7));
        assert_eq!(left_pos, 90 * 0xffff / 360);
        assert_eq!(left_zero, left_pos);
        assert_eq!(left_neg, left_pos);

        let (right_pos, _) = place(&cam, Vec3::new(10.0, 0.0, -4e-7));
        let (right_zero, _) = place(&cam, Vec3::new(10.0, 0.0, 0.0));
        let (right_neg, _) = place(&cam, Vec3::new(10.0, 0.0, 4e-7));
        assert_eq!(right_pos, 270 * 0xffff / 360);
        assert_eq!(right_zero, right_pos);
        assert_eq!(right_neg, right_pos);

        assert_eq!(place(&cam, Vec3::new(0.0, 0.0, -10.0)).0, 0);
        assert_eq!(place(&cam, Vec3::new(0.0, 0.0, 10.0)).0, 180 * 0xffff / 360);
    }

    #[test]
    fn bus_commands_and_alive_voices_are_capped_without_audio_consumer() {
        let mut bus = Bus::default();
        let mut alive = HashMap::new();
        for id in 1..=(MAX_BUS_COMMANDS as u32 + 500) {
            bus.push(
                Cmd::Start {
                    id,
                    src: Src::Pcm {
                        data: Arc::from([0.0f32; 4]),
                        channels: 1,
                        looping: None,
                    },
                    rate: RATE,
                    params: params(0x7fff),
                },
                Some(&mut alive),
            );
            while alive.len() >= MAX_ALIVE_VOICES {
                let Some(&oldest) = alive.keys().max_by_key(|&&voice| id.wrapping_sub(voice))
                else {
                    break;
                };
                alive.remove(&oldest);
            }
            alive.insert(id, (0, 100));
        }
        assert_eq!(bus.commands.len(), MAX_BUS_COMMANDS);
        assert!(alive.len() <= MAX_ALIVE_VOICES);
        assert!(!alive.contains_key(&1));
        assert!(alive.contains_key(&(MAX_BUS_COMMANDS as u32 + 500)));

        // StopAll clears queued commands and alive voices.
        bus.push(Cmd::StopAll, Some(&mut alive));
        assert_eq!(bus.commands.len(), 1);
        assert!(alive.is_empty());
    }

    #[test]
    fn menu_sfx_isolates_per_screen_bus_from_outgoing_source() {
        let (fx, bus) = empty_effects();
        let mut menu = MenuSfx {
            fx,
            bus,
            attached: false,
        };
        let outgoing_bus = menu.take_bus_for_screen();
        let mut outgoing_src = SfxSource {
            bus: outgoing_bus.0.clone(),
            voices: Vec::new(),
            block: Vec::new(),
            at: 0,
        };

        // Outgoing screen exits -> detaches bus before incoming screen's OnEnter.
        menu.detach_bus();
        // Incoming screen queues a sound (e.g. during OnEnter before or after
        // take_bus_for_screen).
        menu.fx.bus.lock().unwrap().push(
            Cmd::Start {
                id: 99,
                src: Src::Pcm {
                    data: Arc::from([0.5f32; 512]),
                    channels: 1,
                    looping: None,
                },
                rate: RATE,
                params: params(0x7fff),
            },
            Some(&mut menu.fx.alive),
        );
        let incoming_bus = menu.take_bus_for_screen();
        assert!(!Arc::ptr_eq(&outgoing_bus.0, &incoming_bus.0));

        // Outgoing audio thread renders one more block before dropping: it must
        // NOT drain or swallow the incoming screen's queued command.
        outgoing_src.render();
        assert!(outgoing_src.voices.is_empty());
        assert_eq!(incoming_bus.0.lock().unwrap().commands.len(), 1);

        let mut incoming_src = SfxSource {
            bus: incoming_bus.0.clone(),
            voices: Vec::new(),
            block: Vec::new(),
            at: 0,
        };
        incoming_src.render();
        assert_eq!(incoming_src.voices.len(), 1);
        assert_eq!(incoming_src.voices[0].id, 99);
        assert!(incoming_src.block.iter().any(|&s| s > 0.0));
    }
}
