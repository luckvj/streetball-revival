# Changelog

What changed in each release. The newest is first; the release page shows
its version's part.

## Unreleased

- **Sync frontend, camera, render, and online protocol docs with ported state (`docs/{CAMERA_RECOVERY,FORMATS,FRONTEND_RECOVERY,TRACE}.md`).**
  Updated recovery and format tables across `CAMERA_RECOVERY.md`, `FORMATS.md`,
  `FRONTEND_RECOVERY.md`, and `TRACE.md` to match ported frontend, camera,
  render (`FloorOverlayBand`), `UserSetup`, and online protocol behavior.

- **Wire floor indicator overlay sort bands, add GB2 camera chain test, and order match song preview (`street-game/src/{audio,view}.rs`).**
  Upgraded floor indicators to exact floor-overlay sort bands and added a
  staged GB2 dual-replay inbound-to-row camera chain test in `view.rs`; and
  ordered `preview_match_song` after in-game overlay input on the same frame
  in `audio.rs`.

- **Gate shot/slam/basket stats, emit self-toss launch, and honor non-winning staged rim hangs (`street-sim/src/{ai/mod,jump,lib,passing,rim}.rs`).**
  Gated slam-release, shot, and score-basket stats on `stats_open` and emitted
  `Launched` for direct and bounce self-toss cues in `lib.rs`/`passing.rs`;
  honored non-winning staged rim hangs after the live winning-basket check
  without consuming an RNG draw in `jump.rs`; and aligned `rim.rs` and
  `ai/mod.rs` state updates.

- **Implement simultaneous User Setup columns, `menu.rs` follow-ups, and CAB/wizard E2E tests (`street-game/src/{users,menu,bracket_view}.rs`).**
  Replaced sequential `UserStage` with unified `UserSetup` (`[UserColumn; 4]`)
  for independent per-controller side/name/career/ready selection with max-2
  side enforcement and `users::pieces_lit` highlighting; switched `menu::draw`
  to `bracket_view::page_pieces_at(..., ticks)` and removed the unused
  `page_pieces` wrapper; honored cancel (`typing.confirmed == false`) on
  `Field::UserName`; and added disc-free Edit Baller/Edit Moves DP-ledger and
  Create Baller wizard E2E regression tests.

- **Use wanted yaw for airborne diving passers and sync `stats.rs` docs (`street-sim/src/{timing,stats}.rs`).**
  Returned `facing_word(p.wanted)` in `timing::filter_yaw` (`0x1603d4..0x160404`)
  for airborne diving passers outside restarts before falling back to
  `pass_yaw`/pose, and updated `stats.rs` module docs for `World::stats_open`.

- **Wire rim/net hooks and harden pause, rematch, results, and school resets (`street-game/src/game.rs`).**
  Wired `show_rims` hoop shadow posing and ball net-collider position updates;
  hardened pause dialog guards, rematch rules/notice/pause clearing, leave/load-
  error `AfterGame` and audio preview resets, results overlay/online-pause
  handling, checked `PostAction` lookups, and full camera/events/stats/sim/
  crowd/smooth/referee resets on school menu return.

- **Fix online replay/resync/stats bugs, add P0 net tests, and sync recovery docs (`street-game/src/online.rs`, `street-net/src/{lib,server,session}.rs`, `docs/{CAMERA_RECOVERY,FORMATS,FRONTEND_RECOVERY,TRACE}.md`).**
  Preserved `tick_events.replay` on `due == 0` clock-hold ticks, cleared
  `Smooth` offsets on `ClientEvent::Resynced`, and synced box-score `Stats`
  from confirmed world state in `online::net_step`; guarded `begin_rerun`
  against empty unmatched buckets and added rollback/resync/rematch regression
  tests in `street-net`; and updated stale docs across `street-net/src/lib.rs`
  and `docs/{CAMERA_RECOVERY,FORMATS,FRONTEND_RECOVERY,TRACE}.md`.

- **Harden view camera, replay cuts, row inputs, and ball/gait sync (`street-game/src/view.rs`).**
  Wired native rim state and `is_live` into camera row inputs, refocused and
  shook on winning ordinary baskets, avoided misclassifying dunk-converted
  layups, replaced courtside cameras cleanly on stale replay requests, added
  missing staged-replay fallbacks, guarded camera/rotation/ball-spin math
  against non-finite inputs and jumps, and hardened clip/gait wrapping and
  playback speed clamping.

- **Add disc-free regression tests for Be A Legend, League Challenge, and Manual replays (`street-sim/src/{story,replay}.rs`, `street-game/src/rewards.rs`).**
  Added disc-free regression coverage for Be A Legend progression, League
  Challenge rewards/unlocks, and Manual replay handling.

- **Align Edit Baller, Edit Moves, premade presets, CAB/Users pulsing, `Look`, and original save import (`street-game/src/{ballers,cab_view,edit_moves,look,menu,original_save,users}.rs`).**
  Immediately deducted/refunded DP and synced wardrobe/moves via
  `sync_wardrobe_to_story` and `sync_moves_to_story` without double-charging
  or leaking uncommitted edits, and gated `Editing::dirty` on actual state/DP
  changes; populated premade skills and preset charges via
  `ballers::{from_premade,premade_points_left}`; pulsed focused CAB/Users rows
  without thrashing `Labels::drawn`; keyed `Labels::text` by unshadowed alpha
  and unified `has_own_legends` suppression in `look.rs`; and fixed GCI Street
  Legends nickname/score byte-swapping and clamped appearance fields in
  `original_save.rs`.

- **Fix GC pose/rebind/bounds, gamebreaker truncation, shot routing, and input/rebound/fire edge cases (`street-assets/src/{canonical,eagl_gc,gc_character,gc_v1,passes,roster_edits,timeline}.rs`, `street-audio/src/schl.rs`, `street-game/src/{channel,clip,fire,mac_gc,typing}.rs`).**
  Kept unmatched Vol. 2 bones unscaled in `canonical.rs`, guarded `eagl_gc`
  v3 parsing/relocation overflow and `gc_character` layer composition bounds,
  fixed symmetric limb mirroring in `gc_v1.rs`, truncated gamebreaker
  coordinates in `timeline.rs`, split `RoutedMoves` shot/move records across
  `roster_edits.rs` and `clip.rs`, disabled looping on header-only EOF in
  `schl.rs`, kept rebound landing ticks in `channel.rs`, fixed flame/spark
  slot overlap in `fire.rs`, released held macOS GC inputs on focus loss in
  `mac_gc.rs`, and fixed Create Baller circle cancel direction in `typing.rs`.

- **Harden `street-export`, `street-launcher`, CI workflows, and Python tools (`street-export/src/*.rs`, `street-launcher/src/main.rs`, `.github/workflows/{ci,release}.yml`, `tools/*.py`).**
  Hardened GLB/export/check/model/UI/hires/GameCube edge cases in
  `street-export` and launcher error/bounds handling in `street-launcher`;
  hardened `.github/workflows/{ci,release}.yml`; hardened Python inspection,
  patching, extraction, and `publish_check.py` scripts; and expanded
  `tools/tests/{test_extractors,test_publish_check}.py`.

- **Fix gait trig determinism, switch/pass/dunk/gamebreaker parity, and stale sim docs (`street-sim/src/{ball,control,game_class,ordinary,receiver,stats,timing}.rs`).**
  Used deterministic `math::sin`/`cos` in `PlayerGaitChannel::update`
  (`ordinary.rs`); penalized bumped teammates via `World::down` in
  `switch_target_seen` (`control.rs`); skipped `spot_run.steer` for posting
  receivers in `spot_at_press` (`receiver.rs`); respected `button::NO_TURBO`
  in `timing::press_move` (`timing.rs`); reported active live staged
  gamebreaker levels in `World::gamebreaker_ball` (`game_class.rs`); and
  updated stale doc comments in `stats.rs` and `ball.rs`.

- **Fix AI `CutMove` sideline frame, edge angle masking, fallen bump check, and `BoxOut` pick press (`street-sim/src/ai/{court,defence,loose,pad,picks,spots}.rs`).**
  Made `CutMove` sideline turns symmetric across both teams in `spots.rs`,
  masked unwrapped edge angles before clamping in `pad.rs`, aligned `fallen`
  with `World::down` during bump reactions in `court.rs`, and pressed pick
  once within four units of a paint camper in `BoxOut` (`loose.rs`,
  `defence.rs`, `picks.rs`).

- **Fix HUD meters/offscreen/replay prompt, boards panel cache, pause trax strings, and shared picker counter (`street-game/src/{boards,choose,hud,pause}.rs`).**
  Reset meter blink/pulse/lit state on ready/cancel, cleared song keys on
  track-info toggle, guarded offscreen NDC projection against non-finite/
  bottom-edge/ultrawide edge cases, and aligned the replay prompt on the
  rewind centerline in `hud.rs`; keyed `boards.rs` panel caching by ink and
  signed coords with checked card lookup and `flip_y` propagation; read pause
  trax labels from `common.txt` indices 17–19 in `pause.rs`; and persisted
  the shared computer picker counter across visits and sides in `choose.rs`.

- **Fix sim parity for glass blocks, scoring stats, rim hang/slip, dive/touch gates, pass launches, and `stats_open` (`street-sim/src/{advanced,block,dive,jump,passing,passout,rebound,scoring,shooting,street,touch,trick}.rs`).**
  Checked backboard distance on both ends for glass blocks in `block.rs`;
  credited per-class basket/pick stats and gated shot/meter stats on
  `stats_open` across `scoring`, `shooting`, and `street`; gated rim hangs on
  teammate flight bit 14 in `jump.rs` and remaining airtime/barred checks on
  rebound catches in `rebound.rs`; rejected dives during rebound/block/catch
  actions in `dive.rs` and gated dunk-recovery scoops via near-bits in
  `touch.rs`; emitted `Launched` on pass/passout/advanced starts while keeping
  return/advanced legs silent; and cleared `advanced` state with facing-word
  checks on fumble/knock contact in `trick.rs`.

- **Decouple transparent sort bands, add hoop shadow skinning, and fix net/prop/fire materials (`street-render/src/{court,lib,net,props,shadow}.rs`, `street-game/src/ambience.rs`).**
  Decoupled ground-overlay sort bias from hardware depth bias and registered
  `court::plugin` in `street-render`; added 5-bone hoop shadow skinning and
  floor-overlay/shadow sort bands in `shadow.rs`; fixed alpha-blended net
  materials and collider position overrides in `net.rs`, prop materials in
  `props.rs`, and straight-RGBA additive fire colors in `ambience.rs`.

- **Fix front-end screens, label alpha cache thrashing, and sanitized boot save reload (`street-game/src/{boot,credits,loading,loading_view,movie,options_view,school_menu,score_view,trax_view}.rs`).**
  Sanitized boot/retry save reload and synced created ballers and teams into
  `Disc` plus guarded real-time dialog pulse clocks in `boot.rs`; prevented
  `Labels::text` alpha cache thrashing on pulsing/fading lines across
  `credits`, `options_view`, `score_view`, and `trax_view`; guarded loading
  strip composition and special-cover ordering in `loading.rs`; matched
  offense/defense controls page fallback names in `loading_view.rs`; held
  the final movie frame for one frame before looping in `movie.rs`; and
  guarded category scale zero-height plus full-alpha RGB dimming in
  `school_menu.rs`.

- **Polish front-end views, alignment, pulsing, and bounds safety (`street-game/src/{bracket_view,completed_view,create_team,event_intro,map_view,region_view,rewards_view,transition}.rs`).**
  Added right-alignment squeezing in `bracket_view`, single-pass multiline
  centering and legend-star middle alignment in `completed_view`, diagonal
  column stepping, explicit/escaped newline wrapping, and my-team header
  pulsing in `create_team`, out-of-bounds event fallbacks in `event_intro`,
  saturating reputation bars and focused name pulsing in `map_view`, locked
  boss meter dimming and full-logo tiling in `region_view`, safe diagonal
  grid stepping, grouped numbers, and closeup/static-trophy guards in
  `rewards_view`, and queued overlay cleanup on interrupted transitions in
  `transition.rs`.

- **Harden player ticks/glide, snapshot `Option` tags and `snap_hold`, and expose native live/ball queries (`street-sim/src/{lib,player,snapshot}.rs`).**
  Saturated action ticks and `shot_tail_over` and guarded zero-release glide/
  unscripted dunk math against `NaN` in `player.rs`; rejected invalid `Option`
  tags and hardened `snap_hold` serialization in `snapshot.rs`; and exposed
  `World::native_ball_state()` and `World::is_live()` in `lib.rs`.

- **Harden world validation, story persistence/sanitization, and court net sheet loading (`street-sim/src/{validation,story}.rs`, `street-assets/src/court.rs`).**
  Added stricter action-tick, clock, pass-tail, look, and dribble-speed checks
  in `validation.rs`; hardened `story.rs` section reading, bounded `write`
  lengths/team/roster encoding, `sanitize` deduplication/clamping/legacy DP
  handling, and career/league event bounds; and added `"net.ssh"` to
  `SHARED_SHEETS` in `street-assets/src/court.rs`.

- **Implement Choose Team class `0x1c` simultaneous two-side selection (`street-game/src/{chooseteam,exit_ask,game,menu}.rs`).**
  Added `chooseteam::Screen` and unified `Page::ChooseTeam`; returned `0x1c`/
  `0x1b` from `screen_of` while preserving `screen_class` `26` for
  `help_view::TABLE`; added per-controller `choose_team_step` with disconnect
  fallback to `0x1b`, sequential `duties.sides` online picking, `rposition`
  last-controller coloring in `0x1c`, `spawn_menu`/`PlayersOutcome::Left`
  re-initialization, and 5 disc-free unit tests.

- **Compute gloss sphere-map UVs per vertex in `gloss.wesl` (`street-render/src/{gloss.rs,gloss.wesl}`).**
  Moved gloss sphere-map UV projection into the `gloss.wesl` vertex stage via
  `@location(8) gloss_st` (matching `Texture_ToonShade_Skin` and
  `Texture_ToonShade3` in `docs/TRACE.md`), added finite/zero-safe
  `gloss::sphere_map_st`, and added `ShaderCache` compilation tests covering
  rigid, skinned, morph/dither/compressed, and no-normal variants.

- **Harden `street-sim` core bounds, resets, replay state, and block/pass invariants (`street-sim/src/{advanced,ball,block,contact,crowd,dribble,lib,ordinary,passing,replay,stats,street,trick}.rs`).**
  Hardened `advanced::wrap_frame`, `ball` `steepen_entry`/`forecast` caps,
  `block_test` teammate guard and `block_deflect` ordering,
  `contact::pin_box_outs` containment, finite `floor_joint` in `crowd`,
  `dribble` clearance guard, `FUN_0016c908` `23.75`/`22.5` arc thresholds and
  reset clears in `lib`, `rate_speed`/finite/`place_restart` in `ordinary`,
  `Launched` `pass_kind` and `NO_CATCH` clearing in `passing`,
  `slow_motion`/Manual `offer`/`slam_release` sentinel in `replay`, gap/OOB
  bounds in `stats`, `street::set_meter`/staged end/slot `< 8`, and the
  `b < 8` mask guard in `trick`.

- **Fix audio, SFX, song replay cues, setup, online lobby, and viewer display space (`street-game/src/{audio,sfx,song,setup,online}.rs`, `street-viewer/src/main.rs`).**
  Fixed Rucker Classic song 12, opposite-mode preview preservation, failed-load
  guards, screen-exit preview clearing, `SpeechManager::init`/`Narration::launch`
  resets, `MenuSfxBus` tagging, and cloned progression records in `audio.rs`;
  bounded `Bus::{commands,alive}`, isolated per-screen `MenuSfx` buses, fixed
  tiny-negative-z handling in `place`, and resumed speech on
  `MeterDropped`/`Pocket` in `sfx.rs`; added slots 58/59 `BREAK`/`MAIN_NOW`
  replay cues in `song.rs`; matched `FUN_001d84d0` league uniforms and made
  `apply_progression_to_record`/`match_meter_weight` non-mutating in
  `setup.rs`; hardened `online.rs` early-return shutdown, menu/seat/smooth
  clears, `Setup` preservation, `same_sent_setup`, `validate_composed_picks`,
  and safe names/router port; and switched `street-viewer` to `display_camera()`
  with linear clear color.

- **Sync recovery documentation with ported simulation, frontend, and camera behavior (`docs/{TRACE,FRONTEND_RECOVERY,CAMERA_RECOVERY}.md`).**
  Updated previously marked "not ported" and "still differing" entries across
  `TRACE.md`, `FRONTEND_RECOVERY.md`, and `CAMERA_RECOVERY.md` to reflect
  ported simulation, frontend, audio, crowd, rim, and camera behavior.

- **Harden `street-net` reassembly, lobby/session/gait checks, and extractor tools (`street-net/src/{browser,client,protocol,roster,server,session}.rs`, `tools/{iso_extract,c0fb,tests/test_extractors}.py`).**
  Isolated byte-capped `Reassembly` pools; validated borrowed gaits via
  `shared.anims`; guarded lobby `move_side` and throttled `Join`/`Ready`/
  `Pick`/`Inputs` handling; validated `heard_at` and rejected round-0
  `Restart`/`RestartAck`; pruned stale events and used saturating/`try_from`
  tick math in `Session::resync`; and hardened `tools/{iso_extract.py,c0fb.py}`
  against path traversal, malformed ISO records, and cyclic directory LBAs with
  disc-free unit tests.

- **Align R1/L2 turbo bit masks with the original executable (`street-sim/src/{player,ai/pad,played_capture,snapshot,tests}.rs`, `street-game/src/{clip,game}.rs`, `docs/TRACE.md`).**
  Mapped turbo combo masks directly to `0x4000` (L1), `0x8000` (L2), `0x10000`
  (R1), and `0x20000` (R2) across `NativeTricks::turbo_mask`,
  `clip::turbo_mask`, `ai::pad::to_input`, `played_capture::sim_buttons`,
  cross-crate tests, and `docs/TRACE.md` to match `0x3d01d0`/`0x466878`.

- **Fix AI queue retirement, varint/state bounds, handler team guards, and `GoalTend` safety (`street-sim/src/ai/{mod,defence,fastbreak,loose,offence,playbook,plays,spots,team}.rs`).**
  Stopped re-inserting finished front nodes in `run_player`; rejected 5-byte
  varint overflow in `State::decode`; validated `LooseBall::mode`,
  `Defense::{samples,ring,timers}`, `FastBreak::respot`,
  `Drive`/`KeepAway`/`PostUp` timers, and `fast_break.flip` in `Act::valid` /
  `Coach::valid`; switched decrement timer checks to `<= 0`/`> 0`; returned
  immediately after `PostCut` pushes `PostPause`; guarded `POST_CUT`
  `self.invalid`, `has_ball(h)`, and `h != s`; reset `Playbook::shot_wait` in
  `start()`; guarded `handler()` team membership in `playbook`/`spots`; and
  guarded/clamped/saturated `GoalTend` timing math.

- **Harden rendering bounds, effects, story preparation, save load/reset, and menu state (`street-game/{art,ballfx,banner,boot,bracket_view,head_turn,loading,main,menu,movie,prompts,roster,school,screen_fx,sony_hid,squeak,story,trails,transition}.rs`).**
  Made `roster` reload/`with_save`, `school::prepare`, and `story::prepare` /
  `prepare_league` atomic; capped/deduplicated `screen_fx::queue`, ignored
  negative `meter_full`, and cleared `staged` on missing script; used checked
  rumble deadlines and spawn-failure cleanup in `sony_hid`; cleared `squeak`
  state during staged sequences; clamped `story` `tier` to `255` and switched
  direct table indexing to `.get()`; switched `trails` and `ballfx` to finite
  bounded stepping, moved `ballfx` to `active_view` (15 params), and cleared
  `streamer`/`trail` on replay/disabled/dead-ball/over/teleport; gated
  `Transition::starts` recording behind `--at-transition`; checked texture
  bounds and allocations in `art`, `bracket_view`, `banner`, and `boot`; added
  minor guards in `movie`, `loading`, `head_turn`, and `prompts`; and updated
  `menu.rs` with case-insensitive user deletion, `ChoosePlayers` disconnect
  pruning, full `ReloadData::{Load,Reset}` reporting success only after reload
  completes and clearing `seats`/`lineups`/`user_stages`, `clear_editing`
  cleanup on cancel/error paths, and checked `.get()` on `UpdateStage::Accept`.

- **Harden `crowd`, `clip`, `gc_discs`, `gcdisc`, `vif`, and `lzari` bounds and finite guards (`street-assets/{crowd,clip,gc_discs,gcdisc,vif,lzari}.rs`).**
  Added checked `Animation::pose`, checked part vertex ranges, a cumulative
  animation-byte cap, and safer `seats` parsing (no unchecked `with_capacity`,
  finite floats, `0x`/`0X`, `head < 4`) in `crowd.rs`; returned `Option` from
  `clip::sample_at` on empty/non-finite frames and added `try_normalize_quat`;
  verified `Arc::ptr_eq` and serialized `DISCS -> LOADED` write-back in
  `gc_discs.rs`; used `usize::try_from`, parent-clamped directory ends, deduped
  `order`, and chunked reads in `gcdisc.rs`; added checked `walk_chain` math,
  `vl == 3 && vn != 3` rejection, and payload bounds for all opcodes in
  `vif.rs`; and used checked bit-limit math plus bounded incremental `Vec`
  growth in `lzari.rs`.

- **Harden roster validation, hi-res pack loading, script bounds, and V1 animation offsets (`street-assets/{roster_edits,roster_rules,roster_share,hires,scripts,gc_v1}.rs`).**
  Enforced `Created(n) < CREATED_SLOTS` with checked `TEMPLATE_RECORD` math and
  numbered gap records in `roster_edits.rs`; aligned `Held::of`, validated
  `SharedLook::Wear` via `check_values`, validated `looks`/`anims`/`gamecube`
  bounds, returned early on `MAX_ROSTER_PLAYERS`/`MAX_ADDED`, and preserved
  disagreements during `check_shared` deduplication in `roster_rules.rs`;
  checked `base`/`teams_len` in `SharedRoster::is_empty` and switched to
  checked `try_encode`/`MatchRoster::pack` casts in `roster_share.rs`; skipped
  symlinks/non-files in `hires::walk`, tracked expected strips across all rows,
  capped PNG dimensions/output bytes at `MAX_PICTURE_BYTES`, and used checked
  math in `thumb`/`compose_strips`; capped `finisher_bodies` at 4096 steps,
  checked `MoveScripts::generic_row` via `.get()`, and used checked address
  math in `scripts.rs`; and added early `frames == 0` return plus checked
  offset/delta bounds in `gc_v1.rs`.

- **Harden AEMS, `SCHl`, `PathFinder`, patch, bank, music, and speech guards (`street-audio/{aems,schl,path,patch,bank,music,speech}.rs`).**
  Replaced mutual `run_sends -> fire -> run_sends` recursion with an iterative
  drain (preserving the 64-message cap), widened/checked/saturated node math
  (`COUNTER`, `DEMUX`, `SUB`, `TABLE16`, `LOOKUP`, `envelope`, `timer`, `lfo`,
  and `ramp`), capped `SUM`/`SCALE`/`MAX`/`MIN` loops at `c.inputs.len()`,
  fixed `random_pick` shuffle mode 2 wrap and `i16::MAX` reset, and added
  checked parser math plus `MAX_PARSED_ELEMENTS` budget in `aems.rs`; checked
  `Stream::at` bounds/payload slices, `Reader::fill` EOF stickiness, and
  per-channel `max_n` budget in `schl.rs`; guarded `event >= self.events`,
  table validation, and `counts.clear()` on `Cue::Stop` in `path.rs`; checked
  `Patch::data_offset` tag math and cumulative multichannel `Bank::clip`
  samples; tightened `pathsong` whitespace and quote-aware `//` stripping in
  `music.rs`; and preserved 1:1 `h.lines` indexing, first-wins duplicate
  `(kind, id)` resolution, explicit `0x2002` matching, and pre-RNG
  `checked_line_start` filtering in `speech.rs`.

- **Harden turbo ownership, restart holds, brackets, staged clocks, `head::normalize`, and `World::install` (`street-sim/{turbo,control,lib,bracket,gamebreaker,head,disc}.rs`).**
  Preserved self-trick passers as turbo holders in `update_turbo_owner`;
  cleared `control.hold` on all six restart/reset paths and called
  `lower_ready_flags()` on same-team `DeadBall` `snap_formation`; used
  `u16::try_from` for `Entrant::Boss`, validated disjoint/contiguous win masks
  in `Bracket::decode`, and bounded `play_out`; ignored sentinel `6` in
  `ball_at`/`ball_roles`, capped `NativeMotion::step` at `2048.0` and wrapped
  looping frames with `rem_euclid`, aligned unblended `NativeClock::start` when
  `previous.is_none()`, and guarded `clip_pose` extrapolation and
  `hand_position`; guarded `head::normalize` against zero/non-finite vectors;
  and rolled back `World::install` on validation errors.

- **Fix Latin-1 table strides, `LOCL` bounds, non-finite FX/matrices, recipe expansion budget, and ISO walk cap (`street-assets/{locale,big,courtfx,gc_character,character,iso}.rs`).**
  Used raw Latin-1 character counts for `locale::c0fb` and `big::table`
  strides; added `checked_add(2)` bounds checks in `locale::texts`; filtered
  `courtfx::number` to finite `f32` and added 4-float guards on
  `INDICATOR_CIRCLE`/`INDICATOR_STAR`; threaded a 4096-step expansion budget
  through `V3::{recipe,add,parse,inline}` in `gc_character.rs`; guarded
  non-finite bind/local matrices in `bind_mismatch` and `!det.is_finite()` in
  `invert_affine`; and added a 64 MiB cumulative directory cap to `iso::walk`.

- **Harden animation, launcher, NFX, net roster checks, and export guards (`street-render/{animation,app}.rs`, `street-launcher/src/main.rs`, `street-video/src/nfx.rs`, `street-net/src/roster.rs`, `street-export/{headshot,check}.rs`).**
  Guarded `animation.rs` against non-finite headings, fade progress, and tail
  weights (falling back to `1.0`) and called `end_tail()` before same-clip early
  return; ignored empty `STREET_ISO` in `street-render/src/app.rs`; ignored
  dropped files during `Stage::Starting` and skipped empty `game.parent()` in
  `street-launcher`; switched `nfx.rs` to lazy `Vec::new()`; added non-finite
  and saturating checks for ratings and reach in `street-net/src/roster.rs`;
  rejected non-finite span/area/weights/depth in `headshot::render`; and
  clamped `build`, `weight_lb`, and `clothing_variant` in
  `street-export/src/check.rs`.

- **Guard `dive`, `pose`, `records`, and `restart` edge cases (`street-sim/{dive,pose,records,restart}.rs`).**
  Prevented `World::dive_catch` from colliding with or stealing from a
  teammate holder and guarded `dive_hop` against non-finite/near-zero `t`;
  rejected mapped channel indices `k > u8::MAX` or short frames in
  `Poses::new`, non-finite `frame.time` in `Poses::local`, and
  non-finite/`<= 0` `sum` in `Hinge::rotation`; computed `User::percent` in
  `u64` and used `saturating_add(1)` in `Records::played`; and clamped
  `inbounder`/`team`/`slot` indices with an `OTHERS[inbounder][0]` fallback in
  `restart::{plan,spot_at,spot}`.

- **Harden LAN/browser/UDP limits, disc pose/curve bounds, MPEG-2 parsing, and export I/O (`street-net/{lan,browser,transport,disc,disc/staged}.rs`, `street-video/src/mpeg2.rs`, `street-export/{out,picture,model,glb,export,gamecube}.rs`).**
  Validated `Beacon::decode` fields, lengths, and trailing bytes and capped
  `Finder` packets, resets, and `heard` entries (`64` total, `4` per IP);
  capped `Browser` packets per update at `64` while preserving `id` across
  unanswered retries; capped `UdpTransport::recv` retries at `32` for
  `ConnectionReset`/`Interrupted`; used `u8::try_from` for skeleton bone
  `parent` and curve `slot` (`<= 6`) with saturating rerun end; validated
  MPEG-2 header/matrix bit lengths, dimensions (`<= 2048`), non-zero matrix
  entries and `qscale`, bounded `MB_ADDRESS` escape loops with `checked_add`,
  and stored reference frames in `Arc<Frame>`; validated `Out` relative paths
  with atomic temp-file writes and error cleanup; validated PNG dimensions and
  RGBA buffer length while propagating `Result` from `picture::encode` and
  `glb::character`; and guarded `Clip::seconds` on finite positive `fps`.

- **Harden credits parsing, lobby authority, GC pad handling, CLI flags, STUN, custom rules, and lineup bounds (`street-game/{credits,lobby,online,teams,rewards,menu,mac_gc,main,reach,myrules,lineup}.rs`).**
  Bounded `credits::entries` count and slices with `checked_add`; passed
  `creator_seats` into `lobby::compose` from `online.rs`; formatted team logos
  in `u16` (`teams::rows`); invoked `rewards::repair_card_unlocks_for` on save
  load/import in `menu.rs`; trimmed `mac_gc` `TakeoverTracker::active` down to
  `max_active`, despawned disconnected pad entities, and mapped non-finite
  axes/triggers to `0.0`; validated `--shot-clock`, `--speed`, and
  `--demo-delay` CLI values; returned the hosted port on `Outcome::Closed` and
  verified source address, RFC 5389 magic cookie, random transaction ID, and
  stray-packet retries in `reach.rs`; clamped `trick_points`, called
  `edit.settle()`, and used `saturating_add` in `myrules.rs`; and used checked
  `Book::player` lookup plus `saturating_mul` in `lineup.rs`.

- **Harden baller commits, pause/notice precedence, menu flows, and `clothing_variant` clamping (`street-game/{ballers,cab_view,game,menu,original_save}.rs`).**
  Resized `disc.players` from `BALLER_RECORDS` in `apply_commit` and switched
  unchecked `disc.players[...]` indexing in `menu.rs` to `.get()`; cleared
  `challenge`/`asking` in `Paused::hold` and prioritized `paused.notice` over
  `paused.challenge` in `pause`/`draw_pause`; reset `Rematch` before
  `setup::load_match`; reset `HudState` on lesson launch; checked
  `champ_before` before `story.play` so `StreetChamp` fires once and cleared
  `menus.update` on `Completed(1)`, `exit_to_main`, and `leave_completed`;
  synced `user_stages` and `naming`/`typing.field` in
  `prune_disconnected_seats`; resolved unedited premades via
  `cab_view::premade_values_for` and `premade_player`; matched `u.ev == ev` in
  `leave_bracket`; protected crew/career ballers from deletion and stripped
  deleted ballers from league rosters; restored league/rewards return stacks
  and reset `menus.rewards`; committed before popping `MoveSlots` on `alone`
  exit; and clamped `clothing_variant` to `2` in `original_save.rs`.

- **Harden `street-assets` bounds, playback rates/waits, bitstream alignment, EAGL selection, and kit clamping (`street-assets/{ssh,playback,anim,eagl,eagl_gc,db,font,timeline}.rs`).**
  Used checked pixel/RGBA/RGB sizes in `ssh::decode`; dropped the off-by-one
  `0x8d` peek (`0xef => WaitTicks::Other`), rejected non-finite/`<= 0`
  `per_frame` in `playback::compile`, and wrapped `SpanKind::Free` with
  finite/progress guards; aligned `raw_states` bitstreams before kinds `3..=5`
  and validated `frames`/`channels` and checked stream bounds before allocating
  in delta decoders; made `eagl` batch selection deterministic by lowest VU
  address (filtering `!u.unsigned` inside `after`), used checked conversions
  in `bone_list`, and validated ELF section/string/reloc ranges in
  `Object::read`; validated per-stream strides in `eagl_gc::stream_tables`;
  guarded male `tone_build < 4`, `c < 9` `top_sheet`, and hair/beard/shoe
  clamps in `db::Player::created_model`; checked `Font::render` coverage lookup
  and `font::layout` table bounds before allocating; and guarded `u16::MAX`
  records in `parse_timelines` plus `(delta as f32) + 1.0` in
  `Key::interpolate`.

- **Keep torn rims down, guard `release_point` edge division, align rebound blend counter, reset `pump_fake` flags, gate `post_cancel` on `rules.tricks`, and fix `self_toss` math/root solver (`rim.rs`, `receiver.rs`, `rebound.rs`, `scoring.rs`, `self_toss.rs`, `lib.rs`).**
  Cleared `Rim::returning` in `Rim::tear` and prevented `Rim::update` from
  clearing `bend` while `torn`; guarded zero perpendicular velocity in
  `release_point` before dividing; aligned `rebound_channel`'s blend counter
  with `rebound_clock` (`tick.max(1)`); added `clear_pump_fake` called on tip,
  inbound, `snap_formation`, and possession changes; gated `post_cancel`'s
  trick points on `rules.tricks`; and switched `self_toss::target_for_player`
  to `crate::math::{sin,cos}` while returning `None` in `solve_bounce_time`
  when no sign-change bracket exists.

- **Harden crowd group limits, mesh skinning/net math, canonical/GameCube scaling, GLB/UI exports, viewer camera args, launcher projection, and server CLI/bind order (`street-assets/{crowd,canonical}.rs`, `street-render/{crowd,player,convert,net}.rs`, `street-export/{export,gamecube,glb,ui}.rs`, `street-viewer`, `street-launcher/src/court.rs`, `street-server`).**
  Capped crowd group IDs at `4096` with checked arithmetic and guarded
  indexing; required matching `weights.len()` alongside `joints.len()` in
  `player::spawn` and `convert::mesh`; guarded Verlet net links and ball
  collisions against `NaN`/`Inf`/subnormal lengths; rejected non-finite or
  `<= 1e-3` hip heights and rig scales in `canonical::rebind` and `gamecube`;
  deduplicated `--only vol2:` IDs and warned on invalid entries in `export`;
  hardened `glb` (`floats` alignment and finite bounds, `finish` `u32::try_from`,
  `weights` overflow rescale and joint-index bounds, empty skins/primitives,
  positive finite `clip.fps`); checked `usize` math and slice bounds in
  `ui::crop`; validated `--at`/`--view`/`--focus`, clamped camera pitch, and
  switched `street-viewer` zoom to exponential scaling; guarded `next_pointer`,
  `Camera::project`, zero-size screens, and `norm` in `street-launcher`; and
  matched `street-server` flags before consuming values, checked
  `--max-matches`, and bound UDP before loading the disc.

- **Guard `look` font/position/slider lookups, `boards` event/logo/star handling, `hud` trick bounds and School replay prompt alignment, `cab_view` scroll/swatch highlights, and `rewards_view` label alpha (`look.rs`, `boards.rs`, `hud.rs`, `cab_view.rs`, `rewards_view.rs`).**
  Replaced unchecked `look.fonts[...]` indexing and `position().unwrap()` with
  safe lookups and reused `rect_crop` for the legacy slider crop; guarded
  `EVENTS.get(ev)` and omitted blank `"For "` lines on non-`'78` Street
  Challenges, stopped negative `tm.logo` from falling back to logo `0`, and
  deferred latching `boards::star`'s `*shown` until `scene.players.get(slot)`
  succeeds; bounds-checked `hud.last_trick.get_mut(player)` and applied
  `school_shift` to the `REWIND` sprite; guarded `cab_view::scrolled` for
  `shown == 0` and out-of-range cursors and outlined the active Hair/Facial
  Hair colour swatch; and applied `row_pulse` to `Piece::colour` alpha in
  `rewards_view` instead of baking pulsing alpha into the `Labels` cache key.

- **Harden speech parsing/queueing, resampler EOF, and in-game SFX playback/cues (`speech.rs`, `resample.rs`, `sfx.rs`).**
  Checked `SpeechHeader::parse` offset shifts in `u64` and guarded
  `HeaderTable::parse`/`Commentary::open` header slot arithmetic against
  `u16` overflow and `u16::MAX`; clamped `words_packet` to 19 words; replaced
  narrowing `as u16` casts with `u16::try_from` in speech selection and player
  header loading; made `SpeechQueue::service` superseding compare wrapping
  tick order; latched `Resampler::ended` on initial empty input; fixed looped
  PCM intro interpolation and non-looped final-frame playback in `sfx::Voice`;
  included `staged_start` in `Event::Gamebreaker`'s `fx.level2`; switched
  `sfx::fire_events` resumes to `resume(false)` to keep same-tick commentary;
  cleared `ready_level2` on `Cancel`/`MeterDropped`; reset `fx.staged` on
  script rewind/restart; applied `.abs()` before `as i32` in `contact_level`;
  and enabled `MenuSfxBus` during `Screen::Boot` and `Screen::Loading`.

- **Reset transient restart/intercept/toss state, unify alley-oop `Launched` flag, filter AI pass targets, preserve locomotion `step`, and fix tournament card/slot assignment (`lib.rs`, `passing.rs`, `touch.rs`, `story.rs`).**
  Cleared `ball.shooter` and player `flight.recover`/`posting`/`dribble`/
  `cooldown`/`box_cooldown` in `snap_formation`, and gated `recover_hold` on
  `jump::scripted`; returned early in `self_toss_launch` when
  `bounce_velocity` is `None`; masked `is_computer()` pads on mid-loop
  `self.sequence.is_some()` exits; copied `p.step = ran.step` on post-script
  locomotion hand-off; cleared `opening_toss` and `catching` on `intercept`
  and `touch::give` (and `catching` on alley-oop lob launch); emitted the
  checked `leaper` flag in `Event::Launched`; filtered `pass_press`'s AI
  target to teammates; granted tournament cards in `Story::clear_event` even
  when the rival is already unlocked; and rejected `EMPTY_MOVE_SLOT` / reused
  vacant holes in `CreatedBaller::assign`.

- **Fix career-side Gym bump, online highscore exclusion, preview/next/School-pause audio, zero-size viewports, remote camera seat check, distinct pad reassignment, and card dialog sizing (`setup.rs`, `highscores.rs`, `online.rs`, `audio.rs`, `song.rs`, `options.rs`, `controls.rs`, `view.rs`, `card.rs`).**
  Added `setup::crew_bump` so Be A Legend (`Run::StoryEvent`) applies Gym
  upgrades on `CAREER_SIDE` (`1`) instead of side `0`; excluded online matches
  in `highscores::record_match` and cleared `setup.users` when entering Online;
  marked preview `MusicLink`s opened in `preview_menu_song` and
  `preview_match_song`, checked for an active `MatchSong` before
  `sounds.rotate_song()` in `next_song`, and paused/silenced Street School
  narration in `pause_audio` even when Playlist mode is active; guarded
  `w == 0 || h == 0` in `options::{scene_box,ui_box,letterbox}`; added
  `Control::is_person` (local + remote, false in demo) for `view::step_camera`
  and assigned distinct free pads across disconnected seats in one pass via
  `resolve_seat_devices`; and included `CAUTION_GAP` in `card::box_pieces`
  height while bounding dialog rows to `ROW_UP.len()`.

- **Harden netcode lead/budget/lobby-ready/session/roster checks and render strip/tail/hoop-skin guards (`client.rs`, `online.rs`, `server.rs`, `roster.rs`, `session.rs`, `protocol.rs`, `game.rs`, `hires.rs`, `animation.rs`, `court.rs`).**
  Clamped `Client::note_lead`'s step calculation in `i32` and clamped
  `Client::due`'s budget and `lead_guard` jump to `max_prediction`; cleared
  client/online `ready` on lobby `Welcome` seat/setup updates; refreshed
  `heard_at` on repeated `Server::join` and restricted `Message::Side` to
  `round == 0 && restart_ack`; ran trick slot-level validation on empty
  `roster_data` and validated trick slot levels against `TRICK_SLOT_LEVELS`;
  bounded `Session::confirm` and `prune_local` windows;
  shared `MAX_WORLD_SNAPSHOT` (`192 * 1024`) between `protocol::setup_in` and
  `Match::from_snapshot`; broke out of `hires::join_strips` once `x0 >= w`;
  cleared `Animator::{lower,tail}` on clip switch; and required matching
  `weights.len()` before inserting `HoopSkin`.

- **Stop Level 1 Gamebreaker pocket/cancel double-dip, reject zero-speed and short replay snapshots, guard small-squad AI switches and interleaved fast breaks, harden snapshot/validation checks, and clamp `CarrierPause` at the rim (`street.rs`, `replay.rs`, `ai/{defence.rs,strategy.rs,team.rs,plays.rs,offence.rs}`, `snapshot.rs`, `validation.rs`).**
  Required idle live possession without an active gamebreaker in
  `World::pocket`; rejected `<= 0` replay speeds and short `newest`/`heights`
  arrays in `Replays::{decode,validate}`; restricted `Manager::set_option`
  leaving Manual to active offers; bounded `DefenseCoach::switch` to
  `squad.len().min(3)`; matched `self.holder` by player ID instead of `% 3` in
  `FastBreakCoach::deal`; stopped `Play::named` from masking `< -1` values
  so `Coach::valid` rejects `< -1` sentinels; guarded `d <= 1e-4` in
  `CarrierPause::enter`; replaced truncating `as u16`/`as i16` casts in
  `snapshot.rs` with checked conversions; and validated held poses, gait
  channel share/root/motion fields, `stand.{coast,plant,held}`,
  `catching.{facing,lower}`, and `passout.back` bounds in `validation.rs`.

- **Guard `block_knock` on live phase, `lay_in` on stand-in mode, `check_goaltend` against gamebreakers, `begin_reaction_by` stand/box-out cleanup, `jump::aim` `asinf` clamp, `stand_path_with` double-start, `box_out_contact` pointer reset, and `Ball::fly_on` bank leak (`block.rs`, `shooting.rs`, `trick.rs`, `jump.rs`, `stand.rs`, `ball.rs`).**
  Required `self.game_phase.live()` before `block_knock` credits a block;
  gated `World::lay_in`'s random swat check on `self.poses.get().is_none()`;
  disallowed stand-in goaltending on Level 1/2 gamebreaker shots in
  `check_goaltend`; cleared `stand` and released box-out pairings in
  `begin_reaction_by`; clamped `inner / r_base` before `libm::asinf` in
  `jump::aim`; prevented `stand_path_with` from double-starting `POST_STANCE`
  (or letting restart flair overwrite it); cleared `boxer.partner`/`boxed.boxer`
  instead of hardcoded `a`/`b` in `box_out_contact`; and cleared `Ball::bank`
  on both `Shot -> Loose` transitions in `Ball::fly_on`.

- **Fix Edit Baller free/owned/cheaper equips, `exit_to_main` online leak, lobby `SidePick` authority/validation, premade career slot isolation, typing cancel, Create Team save rollback, created-team deletion shifts, Watch A Game back, and attract lineup staleness (`ballers.rs`, `menu.rs`, `lobby.rs`, `online.rs`, `typing.rs`, `attract.rs`).**
  Added `ballers::edit_equip` for `<= 0` DP outfit/shoe selections (special
  outfits, owned/free shoes, colour variants, and cheaper-outfit refunds) in
  Edit Baller; blocked `select_asks` while online picking and cleared online
  pick fields in `exit_to_main`; restricted `lobby::compose` and
  `online::mirror_picks` to each side's authorized seat with team/player bounds
  checks (and `.get()` errors in `online::creation`); allocated a separate
  `career_star_slot` from unedited disc premades on Be A Legend `PremadeAsk`
  YES; tracked `Typing::confirmed` so Escape/East steps back in
  `crew_navigate`/`team_navigate`; rolled back `save.story.teams` if a Create
  Team card save closes unsaved; shifted `league_team`, user `league.team`, and
  `setup.teams` on created-team deletion; allowed backing out of Watch A Game
  `ChoosePlayers`; and cleared `setup.lineups` before `attract::set_up` draws.

- **Suppress possession flips during shot-clock waits, clear stale `advanced`/combo/reset state, guard non-live `body_knock` blocks, fix weak rim sway latching, and prevent `hand_case` underflow (`game_phase.rs`, `lib.rs`, `advanced.rs`, `passing.rs`, `touch.rs`, `scoring.rs`, `rim.rs`, `pose.rs`).**
  Suppressed possession and phase flips in `World::take_ball` and
  `GamePhase::update` while `clock.{loose,pass,shot}` waits are active (matching
  `FUN_001405f0`); required `pass.from == pass.to` in `advanced_leg` and cleared
  `self.advanced` on restarts, `PASS_TAIL` expiry, pass deflections, and takes;
  reset player/world transient state and dropped the ball before taking it in
  `World::inbound` and `World::restart_formation`; cleared `snap_hold`, shot-clock
  wait/stop/side flags, `assist`, `pump_fake_*`, and player cooldown/posting
  flags in `World::start_opening_toss`; required `self.game_phase.live()` before
  `body_knock` credits a block; cleared `combo.{row,total}` alongside
  `combo.ring.clear()` in `post_rebound`; set `Rim::swaying` only when `self.sway`
  remains active; and used `wrapping_sub` in `pose::hand_case`.

- **Fix audio channel truncation loop, stream/ABK/AEMS bounds and parameter clamping, path transition fallback, squeak replay rewind wipe, School relaunch resets, zero-speed intro hang, and unscripted Level 2 flash latch (`patch.rs`, `schl.rs`, `aems.rs`, `path.rs`, `squeak.rs`, `game.rs`, `street-sim/src/lib.rs`, `intro.rs`, `screen_fx.rs`).**
  Rejected `0` and `> 8` channel counts before narrowing `u32` in
  `patch::Patch::parse`; guarded `ch == 0`, checked offsets, and bounded
  allocations by decodable frame size in `schl::{Stream::decode,Reader::fill}`;
  validated ABK module/node table lengths before allocating in
  `aems::Program::parse`, stopped per-action clamping from bleeding across
  sibling actions or clobbering `globals` in `aems::Engine::{apply_global,params}`,
  and hardened `MOD`, `RANDOM`, and `extra` sizing in `aems.rs`; checked
  `track == 0` segment offset scaling and fell through dead transition nodes
  without leaving stale `state.after` in `path.rs`; moved `squeak_system` state
  to a match-scoped resource ordered after `tape::step` and skipped replays
  before comparing `last_tick`; cleared `gamebreaker_task`, `ScreenFx`, `Replay`,
  `Tape`, `GamebreakerTask`, and `Director` when launching a Street School
  lesson; exited `MatchIntro::advance` on non-positive `Rerun` speed; and
  cleared `ScreenFx::flash_at_script_end` when no script is active.

- **Preserve created-baller fields in `roster_edits::apply_edits`, harden `.e3b`/BIG/script/DOL/hires/varint/headshot parsing, copy created-baller portraits in `check-roster`, and resolve relative launcher disc paths (`roster_edits.rs`, `crowd.rs`, `big.rs`, `gcdisc.rs`, `scripts.rs`, `gc_v1.rs`, `hires.rs`, `roster_share.rs`, `street-export/src/{check.rs,headshot.rs}`, `street-launcher/src/main.rs`).**
  Initialized `roster_edits::apply_edits` from `roster_share::fields_of` so
  saved `CreatedBaller` struct fields are no longer wiped back to template
  defaults; bounded `crowd::decode` vertex/part/animation/delta/index
  calculations and `program` MPG lengths; shared `big::header_len`'s
  `16..=16 MiB` validation with `GcDisc::big_index` and checked `u64 -> usize`
  conversion; guarded window-tail reads in `scripts::self_toss_timing`; added
  checked math in `gc_v1::dol_offset` and a frame cap plus checked offsets in
  `V1Animations::root`; guarded integer overflow in `hires::{gx_size,sheets_in,build_table}`;
  rejected overflow bits on the 10th byte of `roster_share::Reader::uv`;
  copied `b.icon.min(6)` into `p.portrait` and synced `p.fields` in
  `street_export::check::created_player`; guarded `size == 0`, checked buffer
  sizing, and truncated texture reads in `street_export::headshot::render`; and
  resolved relative disc paths before switching `current_dir` in the launcher.

- **Fix transition early-end hangs, Gamebreaker meter drain/pulse resets, `eye == focus` camera singularity, HUD/ambience stale camera reads, online replay draw rewinds, portrait bounds/aspect scaling, and redundant material mutations (`transition.rs`, `movie.rs`, `hud.rs`, `game.rs`, `view.rs`, `ambience.rs`, `portraits.rs`).**
  Handled `clip.ended()` while unshown in `transition::Phase::Holding`; cleared
  stale `m.drain` in `Event::Pocket`/`Event::GamebreakerReady` and restored
  `m.lit_size` in `reset_meter`; guarded zero distance in
  `PositionedCameraHelper::follow`; reset `row_focus` on `Event::Inbound` after
  non-celebrating gamebreaker baskets; gated `step_camera`'s `camera_draws`
  loading off during online replays; ordered `hud::draw` after
  `InGameOverlayInput` and `view::follow_camera` and projected off-screen
  indicators from current `(&Transform, &Projection)`; extracted
  `view::camera_pose` so `FixedUpdate` ambience reads `ActiveCamera` instead of
  stale `GlobalTransform`; guarded `Assets<StandardMaterial>::get_mut` and
  `Visibility` writes in `sync_indicator` and ambience systems; and hardened
  `Portraits::get` with checked offsets, `i64` frame bounds, zero-dimension
  guards, and separate X/Y scaling.
- **Harden shared-roster rollback/restore, autosave overwrite protection, atomic saves, free legend repair, School trophy latching, reward card bounds, text-entry Escape/Alt+Enter handling, and `Story::sanitize` dedup (`roster.rs`, `card.rs`, `street-game/src/{story.rs,rewards.rs,typing.rs}`, `street-sim/src/story.rs`).**
  Rolled back `roster_edits::shared` if `reload` fails in `play_shared`/`leave_shared`
  and re-applied `story::apply_progression_fields` in `leave_shared`; restricted
  silent `Op::Autosave` to `Holds::Data` so `Holds::Damaged` asks before
  overwriting; wrote `Save::store_now` via a synced `.tmp` sibling and rename;
  included free (`cost == 0`) legend cards in `repair_card_unlocks` and guarded
  `card.id >= 0` in `grant_cheat`; latched `school_trophy` on completing all 26
  lessons even when an imported profile's `payout_known` is `false`; rejected
  negative `card.id`/`card.cost` (and non-positive `DEVELOPMENT` `card.index`)
  in `story::reward_buy`; ignored `Alt+Enter` in `typing::type_text` and stopped
  `Escape`/pad `East` from launching a join for `Field::Server`; and
  deduplicated inactive `Career::crew` lists and `Story::league_roster` in
  `Story::sanitize`.
- **Fix rim-push and `board_point`/`CutMove::round` singularities, block-jump press-tick validation, rebound box-out release, and rim-hang resets (`contact.rs`, `validation.rs`, `ai/offence.rs`, `lib.rs`, `ai/spots.rs`, `ai/loose.rs`).**
  Guarded `n == 0` in `contact::rim_push`; allowed `block::Jump`'s press-tick
  `tick == u16::MAX` sentinel in `World::validate` while `!up && flown == 0 && landing == 0`;
  matched `passing.rs::glass_point`'s `side * denom > 1e-4` guard in
  `ai::offence::board_point`; called `release_box_out` on the rebound branch of
  `World::jump_press`; called `rim_hands(..., false)` before moving players in
  `inbound`, `snap_formation`, and `start_opening_toss` (plus `release_box_out`
  and clearing `stand`/`barred` in `start_opening_toss`); floored
  `native_sin_1024(ang).abs()` in `CutMove::round`; and clamped
  `((apex - top) * 2.0 / g)` with `.max(0.0)` before `.sqrt()` in `ai::loose`.
- **Fix unstarted-lobby timeout server panic, `street-render` strip join/shadow bugs, resync `latest` eviction, late-join budget explosion, match tick bounds, rematch `Closed` wrapping, join validation order, `Round` datagram sizing, and varint overflow (`server.rs`, `client.rs`, `session.rs`, `game.rs`, `wire.rs`, `street-render/src/{hires.rs,shadow.rs}`).**
  Returned whether `Server::drop_remote` closed the match so `Server::run`
  returns cleanly instead of panicking on `.expect("listed")` when an unstarted
  lobby creator times out; captured `host.round` before removing `addr` from
  `self.owners` so `Closed { TimedOut }` wraps inside `Message::Round` on
  rematches; validated `Join` requests before dropping a client from its prior
  match; accounted for `Message::Round` overhead when sizing `Frames`/`Inputs`
  datagrams; updated `Session::resync` to derive `latest` from retained
  `arrived` entries; clamped late-join clock `budget` with `i128` arithmetic
  and reset `budget`/`lead`/`lead_guard` on `State` jumps; capped `Match::tick`
  at `u64::MAX - 1024`; rejected overflow bits on the 10th byte of `Reader::uv`;
  hardened `street_render::hires::join` via checked `join_strips` with a
  256 MiB cap; and guarded singular root transforms and cached `ShadowMaterial`
  handles across spawn frames in `shadow.rs`.
- **Harden sound banks, music end/rotation races, SFX voice loops/lifetime/shot-clock cues, movie failure caching and bounds, ball FX timing, and lesson menu scroll (`bank.rs`, `song.rs`, `audio.rs`, `sfx.rs`, `movie.rs`, `ballfx.rs`, `school_menu.rs`).**
  Used checked arithmetic and header/channel/sample bounds in `Bank::parse` and
  `Bank::clip`; guarded `song::to_stereo` against zero sample rates; prevented
  game-winning Gamebreakers and pending `link.next` rotations from replacing
  the outro across `song.rs` and `audio.rs::next_song`; made `Voice::frame` wrap
  loops in O(1) with `channels.max(1)` and finite/non-empty guards; reported
  remaining voice IDs on `Drop for SfxSource`; gated shot-clock cue tracking
  off during replays and moved `Event::ShotClockCall` outside the `ceil()`
  change check; cached failed `FilmRoom` clips, skipped silent-loop audio
  decoding, and guarded zero dimensions / non-positive or `NaN` frame rates in
  `movie.rs`; read `sim.world.ball.position` directly in `ballfx::sparks` and
  cleared hidden trails even when `frames == 0`; and reset `LessonMenu::top`
  when `open_on` switches categories.
- **Reset online `actor_order`, isolate online progression, allow remote career stars, bound `NetLooks` cosmetics, pad/note imported created teams, fix stale GCI assertions, prune disconnected user seats in lockstep, and guard `chooseteam::step(0, 0)` (`setup.rs`, `online.rs`, `attract.rs`, `net_looks.rs`, `original_save.rs`, `highscores.rs`, `menu.rs`, `chooseteam.rs`).**
  Cleared `MatchSetup::actor_order` on `online::go_offline`,
  `online::back_to_lobby` teardown, and `attract::set_up`, and guarded
  `setup::load_match`'s slot reorder skip with `!(setup.actor_order && setup.online)`;
  skipped local `crew`, `gym`, `sixth_men`, and `apply_progression_fields`
  during online matches; shared `setup::player_allowed` so online matches
  accept remote career stars past `disc.players.len()` when backed by
  `NetLooks` and the create-a-player template; validated `hair_color`,
  `facial_hair_style`, `facial_hair_color`, and `icon` in `NetLooks::decode`;
  filled short imported created-team rosters with distinct DB IDs and logged
  padding/truncation notes in `original_save::import`; updated stale
  `STREET_GCI_SAVE` test assertions for mapped `payout_known` and `settings`;
  bounded `highscores::cycle_user` to `setup.seats.len()` with ASCII
  case-insensitive matching and pruned `setup.seats`/`setup.users` in lockstep
  in `menu.rs`; and returned early on `(dx, dy) == (0, 0)` in
  `chooseteam::step`.
- **Fix passout zero-tick launch, glass pass NaN, freestyle/clearout state, elsewhere reaction double-stepping, caught-root sync, loose-ball flags, scripted celebrate re-fire, bank-miss angle clobber, and zero-rating star weights (`passout.rs`, `passing.rs`, `trick.rs`, `held.rs`, `ball.rs`, `game_phase.rs`, `shooting.rs`, `stats.rs`).**
  Clamped `board_release`'s first leg to at least 1 tick to prevent division by
  zero; guarded degenerate `mirrored - p[0]` denominators in `glass_point`;
  updated `wanted` for both actors in `freestyle`, cleared `stand` in
  `freestyle` and `start_clearout`, and gated `reaction_tick` gravity/drift on
  `shown_start.6.is_none_or(|k| k == i)`; matched `caught_root`'s
  `(flight - k + 1)` clip step to `catch_tail`/`channel_zero`; cleared `bank`
  and `dunked` in `Ball::drop_loose`; moved `CELEBRATE_AT` firing inside
  `if !v.scripted` in `GamePhase::update`; avoided mutating `call.angle` in the
  bank-miss trial loop in `launch_shot`; and guarded `total == 0` in
  `Stats::star_weights`.
- **Fix straight-alpha compositing, catalog export paths, BIG/SHPS/NFX/DB parser bounds, empty glTF tracks, invalid-disc launcher back bypass, minimized window NaN, and camera comparison counts (`gc_character.rs`, `street-export/src/{export.rs,glb.rs}`, `big.rs`, `ssh.rs`, `db.rs`, `street-video/src/nfx.rs`, `street-launcher/src/{main.rs,court.rs}`, `tools/compare_camera_*.py`).**
  Fixed straight-alpha Porter-Duff compositing in `gc_character::compose`;
  tracked succeeded character exports explicitly and gated `model`/`portrait`
  paths on export success and `logo` on `!no_ui`; used checked 64-bit bounds in
  `big.rs` with a 16 MiB `read_index` header cap; widened
  `ssh::SpriteFrame::bounds` to `i64` and bounded `ssh::raw_32bit` by
  `img.body` with checked multiplication; skipped empty animation key tracks
  in `glb::animation`; matched `parse_teams_over` shape checks to
  `parse_players_over`; dropped invalid saved discs in `Launcher::new` so
  `Back` cannot return to `Ready`; guarded zero screen dimensions in
  `street-launcher/src/court.rs`; used `checked_add` in `nfx.rs`; and counted
  observations rather than coefficients for `matrix_within_four_ulps` in both
  camera comparison scripts.
- **Fix `KeyP` pause collision, intro-skip pause race, stale passout popups, commentary races, pause voice ducking, loading cover memory, and overlay SFX (`menu.rs`, `intro.rs`, `game.rs`, `hud.rs`, `audio.rs`, `loading.rs`).**
  Removed `KeyCode::KeyP` from `MenuInput::pause`/`paused_by` so `P` stays
  dedicated to `SELECT` (pocket/cancel Gamebreaker); tracked
  `MatchIntro::skipped` and ordered `intro::step` before `InGameOverlayInput`
  so skipping an intro with `Start`/`Esc` does not also open Pause; cleared
  stale `hud.passout`/`passout_board` on turnovers, rebounds, inbounds,
  fumbles, scores, violations, game over, and pickups; sequenced slot 61 court
  intro and featured boss/legend/Lunatics commentary instead of racing on the
  same tick; skipped Gamebreaker hype event `2` on game-winning shots alongside
  event `0xf`; tagged pause-silenced `CommentaryVoice` streams with
  `SilencedVoice` so volume updates never unmute them and unpausing despawns
  them even while a full meter or sequence holds `SpeechManager::paused`;
  updated `LoadingCards::last_cover` on the `Some(_) => by` branch; and routed
  `in_game_menu_sounds` cues per active overlay (`Start` closes Pause/Trax
  with `MENU_BACK`, Back is silent on Rematch Rules/notices, and shoulders
  only chime in the Street School lesson menu).
- **Harden `street-net` bounds, lobby lifecycle, rematch resets, and fix `Edit Baller` hover charging and online picking disconnects (`wire.rs`, `protocol.rs`, `server.rs`, `client.rs`, `online.rs`, `ballers.rs`, `menu.rs`).**
  Used checked/widened tick math in `Message::Inputs`; defined `MAX_MESSAGE`,
  bounded `ROUND`/`STATE`/`Setup` payloads, and returned empty `Vec` instead of
  panicking in `Message::datagrams`; capped global `Reassembly::pending` at 256
  entries with oldest-first eviction; closed unstarted lobbies in `drop_remote`
  when the creator leaves; required matching `seat_teams` and sent explicit
  `Refused` replies in `Server::reconfigure` (clearing `Client::proposed`);
  reset tick-indexed guards, lobby state, and `Smooth` offsets on rematch
  `Restart`; tracked committed `equipped` outfit/shoes separately in
  `Edit Baller`, reset `editing.bought` across editor/wizard/premade entries,
  and showed `outfit_row() + 1`; and tore down disconnected sessions during
  `Stage::Picking` while allowing Back from `Picked`/`Building`/`Proposed`.
- **Fix advanced dunk pass events, buzzer-beater shot-clock violations, Street School edge cases, `offer_win` return index, staged shot stats, Vol. 2 trophy career check, and `swipe_lands` bounds (`advanced.rs`, `shot_clock.rs`, `lib.rs`, `school.rs`, `records.rs`, `street.rs`, `story.rs`).**
  Emitted `after_throw` (`Event::Pass` / `post_pass_thrown`) on advanced dunk
  self-tosses and dropped `.abs()` from the frontcourt zone check so Street
  School Lesson 21 completes cleanly; cleared shot-clock wait flags on
  `Phase::Over`/`start_restart` and gated wait violation handling on live play
  so buzzer-beater baskets do not trigger bogus violations or clobber game
  over; replaced the `Via::Floor` `unreachable!()` panic in `school::Run::advance`
  and cleared `run.fades` on `Action::Layup`; returned the post-sort rank from
  `Records::offer_win`; recorded `stats::shot` on staged Level 2 shots and
  carried dunks; required legend completion and max reputation in the same
  career for the fourth trophy; and bounds-checked `self.people` in
  `swipe_lands`.
- **Fix `street-render` gloss cache leak, shadow bounds/projection math, texture reuse, `hires::swap` alpha checks, `props` material key, `end_tail`, and minor guards (`gloss.rs`, `shadow.rs`, `convert.rs`, `court.rs`, `crowd.rs`, `player.rs`, `props.rs`, `animation.rs`, `app.rs`).**
  Pruned unreferenced `GlossMaterial` cache entries in `gloss::apply` without
  waiting for `SpecularMaps` changes; bounds-checked `ShadowSource` indices and
  `weights`, guarded empty `joints`/`weights` and non-finite/`direction.y == 0`
  sun vectors, and clamped shadow ray parameter `t >= 0` in `shadow::project`;
  added `convert::display_image_with_alpha` so court and player `AlphaMode`
  reflect the swapped HD texture; cached shared `Handle<Image>` instances
  across court depth-bias layers, crowd tints, player slots, and lit/unlit
  props; keyed `props::spawn` materials by `(texture, lit)`; cleared `lower` in
  `Animator::end_tail`; guarded `Track::advance` for zero-frame tracks; used
  `first()` in `hip_height`; and guarded `sync_court_sun` with `try_normalize`.
- **Harden `street-assets` and `street-video` parsers against OOM, overflow, cycles, and corrupt headers (`anim.rs`, `hires.rs`, `font.rs`, `iso.rs`, `refpack.rs`, `locale.rs`, `street-video/src/mpeg2.rs`).**
  Rejected zero-stride `FnRawPoseChannel` headers before allocating frames,
  switched HD loading-strip composition in `hires::compose_strips` to checked
  arithmetic with a 256 MiB budget, validated `0xb3` MPEG-2 sequence headers
  into locals before mutating `Decoder` while clearing stale `refs`/`held` on
  size changes and validating reference plane lengths before `fetch`, bounded
  `FNTS` `line_height`, fixed the kerning table off-by-one after the 4-byte
  count header, and guarded `Font::render` with checked `i64`/`usize` sizing
  and a 64 MiB cap; measured ISO disc length in `Iso::new`, bounded directory
  reads to 16 MiB, checked `read_range` additions, and rejected repeated
  directory LBAs; capped RefPack initial allocation and rejected literal/copy
  writes past declared size; and checked `LOCL` header overlap, offset
  overflow, and cumulative decoded size budget in `locale::texts`.
- **Harden audio ADPCM, resampler, speech event, and GameCube EAGL parsers (`street-audio/src/adpcm.rs`, `resample.rs`, `speech.rs`, `street-assets/src/eagl_gc.rs`).**
  Capped `Vec::with_capacity` in `ea_xa_frames` and `vag` by decodable frame
  count, handled `from == 0` and widened `pos` to `u64` with clamping and
  saturating adds in `Resampler`, validated `SpeechEvent::parse` root table
  bounds upfront and checked `line_start` overflow in `SpeechEvent::choose`,
  and bounded `eagl_gc` offsets and batch indices against `MAX_BATCHES` with
  checked arithmetic.
- **Harden simulation snapshot validation across AI, rims, `foot_sync`, replays, block jumps, and `staged_start` (`ai/mod.rs`, `ai/pad.rs`, `ai/defence.rs`, `ai/loose.rs`, `ai/offence.rs`, `rim.rs`, `held.rs`, `replay.rs`, `block.rs`, `validation.rs`).**
  Validated bounded finite AI spots/trick points, `motion.level`, and all `Act`
  variants (clamping levels in `ai/pad.rs` and bounds-checking player indices
  in `Defense`, `BoxOut`, and `Pass`), bounded `Rim` floats and guarded zero
  `kick`/`amplitude` divisions, normalized `f0` via `rem_euclid(n0)` in
  `held::foot_sync`, required valid replay ramp invariants in decode and
  `Manager::update`, bounded `block::Jump` counters/facing with saturating
  arithmetic, and reused `validate_sequence` for `staged_start`.
- **Persist `snap_hold`, restore Off the Heezay counter checks, fix self-toss windup underflow, clear stale pass/sequence state, and guard zero-length AI vectors (`snapshot.rs`, `validation.rs`, `passing.rs`, `lib.rs`, `ai/offence.rs`, `ai/picks.rs`).**
  Bumped snapshot format version to 143 and compactly serialized
  `World::snap_hold` with validation, removed the shadowing `Via::Head`
  countered arm in `passing::carry_pass` so `passout::head_leg` handles both
  countered and uncountered passes, fixed `u8` underflow on self-toss windups,
  cleared transient pass/catch/sequence fields in `snap_formation`,
  `start_opening_toss`, and `launch_lesson`, and guarded zero-length
  directions in `keep_clear` and `RunPick::new`.
- **Harden netcode `confirm`/`resync` and portable launcher upgrades (`street-net/src/session.rs`, `street-net/src/client.rs`, `street-launcher/src/main.rs`).**
  Used checked/saturating tick arithmetic in `Session::confirm` and client
  lobby start handling, reconciled `local`/`local_base`/`input_ack`/`latest`
  before resimulation while clamping `resync` targets to `max_prediction`,
  unpacked portable embedded builds into hash-versioned `game-<hash>` folders
  with stale-copy pruning, and preferred the unpacked binary over stale
  sibling executables when `embedded_game` is enabled.
- **Harden online roster anti-cheat for power, weight, created templates, and duplicate keys (`street-net/src/roster.rs`, `street-assets/src/roster_rules.rs`, `online.rs`).**
  Included `power` in `WORLD_RATINGS` checks, verified world `weight` against
  records (syncing `plain_world`), enforced per-rating and size/weight bounds on
  unknown/created players without disc tables, stopped exempting shared
  created-template edits from rebuilt-equality in `check_match`, and rejected
  duplicate player, look, animation, GameCube, team, and created-slot keys in
  `check_shared`.
- **Fix bracket prompt cursor, locked league boss reveal, map return row, split help classes, and rewards dialogs (`bracket_view.rs`, `region_view.rs`, `map_view.rs`, `rewards_view.rs`, `menu.rs`).**
  Skipped the hidden forfeit row when stepping decided tournament brackets,
  hid locked League Challenge boss team names/ratings/help text until every
  ordinary team in the region is beaten, returned from Be A Legend events to
  the flattened `MARKERS` city row index, split `screen_class` for League
  Region (42) and Story Crew (98) Help overlays, opened Reward unlock prompts
  on `No` (1) while keeping insufficient-points on `Continue` (0), and
  paginated the development-points recipient dialog to 7 visible rows.
- **Fix non-square palettised icon rotation, trick-point spot clamping, and User Setup inner border symmetry (`look.rs`, `myrules.rs`, `rematch_rules.rs`, `users.rs`).**
  Rotated `ssh::Texture::indices` alongside `rgba` in `look::turn_quarter`,
  clamped trick-point spot reductions in `myrules::Edit::settle` using the step
  down from `value` (including `fine_spot` rematch steps at 100,000), and moved
  the right/bottom inner black lines in `users::frame` to sit symmetrically at
  4..6 px inside the outer border.
- **Preserve completed career trophies, clear stale Be A Legend users, fix Reputation level-up hookups, and save PC Settings on Back (`story.rs`, `menu.rs`, `boards.rs`, `game.rs`).**
  Checked all saved Be A Legend career slots in `Story::trophies` so
  completing Be A Legend in one career keeps its trophy and the fourth trophy
  after switching careers, stopped carrying Pick Up named users into Be A
  Legend (`seat_career_user`) and guarded `highscores::record_match` off
  `Kind::Legend`, added `reputation_level_up` to `boards::Report` so Be A
  Legend hookups show `+10 Progress Points` on level-up instead of checking
  `Ordering::Equal`, and saved Options on Back when only PC Settings changed.
- **Reset Street School overlays and mode rules, keep rematch card saves, and gate User Setup cheats (`game.rs`, `school.rs`, `menu.rs`, `myrules.rs`).**
  Cleared `school_prompt::Page`, `Prompt`, and `audio::Narration` on match
  entry and gated School overlay systems on `Run::School`, removed premature
  Lesson 0 narration before picking a lesson, preserved difficulty/cheats in
  `school::prepare` while resetting Pick Up / Watch rules to standard 21-point
  defaults (and clamped `myrules::Edit::from_rules` points), kept `AfterGame`
  across Pick Up rematches until leaving `Screen::Returning`, and gated User
  Setup cheat chords to `UserStage::Ready` while disabling cheats in Street
  School.
- **Fix portrait shadows, Win32 USB rumble and focus-loss input, macOS dual-pad promotion, and match-scoped state leaks (`game.rs`, `boards.rs`, `ballers.rs`, `street-render/src/player.rs`, `sony_hid.rs`, `mac_gc.rs`, `referee.rs`, `tape.rs`, `view.rs`, `smooth.rs`).**
  Removed `ShadowStyle` on match exit and stripped `ShadowSource` from
  3D portrait models so shadows do not leak onto Baller Breakdown / Create A
  Baller renders, restricted `ShadowSource` to default relaxed hand meshes,
  fixed synchronous Win32 `WriteFile` rumble calls plus focus-loss release and
  disconnect entity cleanup in `sony_hid`, capped `TakeoverTracker` active pads
  and required consecutive activity in `mac_gc`, fixed `referee::step`'s tick
  guard around `Referee::placed()`, moved match-scoped `Local`s in `tape`,
  `view`, and `game` onto reset resources, and cleared `SmoothClock`/`Smooth`
  across match entry and intros.
- **Restore Gamebreaker motion blur, fix staged Level 2 camera blend, correct Replay prompt text, and prune cached screen-copy textures (`screen_fx.rs`, `view.rs`, `hud.rs`, `street-render/src/screen_fx.rs`).**
  Applied the match `ScreenCopy` (including `BLUR` and >60 Hz frame-hold) to
  the final 2D camera whenever a `SidelineCamera` is active (updating
  `shown_updates` once per frame), blended staged Level 2 Gamebreaker endings
  from `Staged` into `Row` without double-stepping `row_helper` (and guarded
  `staged_pose` overhead `asin`/divide-by-zero), switched the Replay prompt
  label from `overlays.txt[41]` (`"Advanced"`) to `"Replay"` (`0x5935`) /
  `"Repeat"` (`0x5930`), and evicted despawned cameras from `ShownFrames` to
  prevent VRAM growth across rematches.

## v0.1.13-beta

- **Count remote online players when deciding whether to show The Opposition HUD panel (`hud.rs`).**
  Checked `Control::people()` (both local and remote seats) instead of only
  local `control.seats` in `opposition` so head-to-head online matches do not
  label the remote human opponent as CPU opposition.
- **Validate seat/team bounds in network messages and SHPS block offsets (`street-net/src/protocol.rs`, `street-assets/src/ssh.rs`).**
  Rejected out-of-range seat indices (`>= MAX_SEATS`) in `Message::Welcome`,
  `Message::Inputs`, and `Message::Lobby` (and `team >= 2` in `Message::Lobby`)
  during decode so malformed packets cannot panic indexing `seat_teams` or lobby
  arrays, and rejected SHPS blocks with a non-zero `next` offset smaller than
  the 16-byte header instead of panicking on an inverted slice range.
- **Play menu navigation SFX in the online lobby (`sfx.rs`).**
  Spawned the front-end `MenuSfxBus` on `OnEnter(Screen::Lobby)` and included
  `Screen::Lobby` in `run_menu_sfx` so navigation cues triggered by
  `audio::menu_sounds` play immediately in the lobby instead of staying silent
  and bursting out on the next screen.
- **Rumble on trick counters and suppress ball effects during match intros (`pads.rs`, `ballfx.rs`).**
  Included `Event::Counter` alongside `Event::Steal` in `pads::shake` so both
  the countering defender and countered ball-handler feel controller vibration,
  and suppressed ball sparks/trails/streamers while the match opening intro is
  running (matching `trails.rs`) so the Always-On GB2 Trails cheat does not
  draw a streamer during the intro.
- **Guard truncated SCHl headers, restore dunk-mix audio on Game Over, and trim single-part created team names (`street-audio/src/schl.rs`, `song.rs`, `teams.rs`).**
  Checked `data.get(start + 8..)` in `schl::Stream::at` so truncated `< 8`-byte
  `SCHl` blocks return `Error::Format` instead of panicking, cleared the
  dunk-mix mute on `Event::GameOver` so the outro always plays, and used
  `boards::join_name` in `teams::apply_all` and `teams::slot_items` so teams
  with an empty city or name do not get stray spaces.
- **Draw directional chevron arrows for 5P and 6P off-screen player indicators (`art.rs`, `hud.rs`).**
  Hue-shifted `/FE/OFFIND.SSH` into `Art::offind_people` using `PEOPLE_SHIFTS`
  (matching `Art::hud_people`) and drew the corresponding 8-direction chevron
  arrow beside 5P and 6P badges in `offscreen_indicators` during online 3v3
  matches.
- **Preserve GameCube League progress flags, wardrobe, nickname-pending, and 6th-man joins on GCI import (`original_save.rs`).**
  Added the missing big-to-little-endian conversions in `gamecube_scalar_fields`
  for `Section::Unlocks` 6th-man league team joins (`0x24..0x5e`),
  `Section::Users` `progress_flags` (`+0x30`), and `Section::Careers`
  `nickname_pending` (`+0x01`) plus wardrobe bitsets (`0x658..0x664`), and fixed
  spacing in the Street School import note.
- **Avoid creating orphaned matches when a creator's requested seats cannot fit (`street-net/src/server.rs`).**
  Checked `host.assign(&join, per_side)` before inserting a newly created match
  into `Server::matches` and emitting `ServerEvent::Created`, preventing empty
  orphaned matches when a creator requests more seats on a side than
  `seats_per_side` allows.
- **Clamp User Setup name picker when another seat claims a saved name (`menu.rs`).**
  Clamped `UserStage::Pick`'s cursor and scroll window in both `users_navigate`
  and `user_columns` via `clamp_pick` so another seat claiming a saved profile
  cannot leave a browsing seat pointing past the end of `saved_names` and panic
  on confirm.
- **Apply newly created teams to the live team table immediately and complete refused SFX cues (`menu.rs`).**
  Set `team_editing.dirty = true` when `My Team -> Create Team` commits a team
  so `teams::apply_commit` adds it to `disc.teams` immediately (without
  requiring a restart), and wired `MENU_REFUSE` on locked/empty move previews
  in The Moves / Move Slots, failed Reward/Edit Baller commits, and blank cells
  in Join Team.
- **Preserve League 6th-man Join Team flow on Back and play refused SFX on rejected menu actions (`menu.rs`).**
  Shared `leave_completed` between Back and Confirm on `Page::Completed` so
  pressing Triangle/Esc on the League Challenge completion board still opens
  `Page::JoinTeam` when the challenge team has created ballers (and returns to
  Main otherwise instead of popping one page), and wired `MENU_REFUSE` on
  rejected confirm actions across team/baller editors, Development Points,
  Be A Legend events/lineup, PC Settings Unlock Everything, and Online Browse.
- **Fix single-name baller completion board, PathFinder header bounds, and LAN beacon UTF-8 truncation (`completed_view.rs`, `street-audio/src/path.rs`, `street-net/src/lan.rs`).**
  Used `boards::join_name` and single-name font sizing when either first or last
  name is empty on the Be A Legend completion board, rejected truncated `< 0x24`
  byte `PFDx` headers before indexing in `path::Map::parse`, and truncated LAN
  beacon strings on UTF-8 character boundaries instead of splitting multi-byte
  codepoints at byte 32.
- **Stop lower-body animation channel when `Animator::hold` freezes playback (`street-render/src/animation.rs`).**
  Zeroed `lower.speed` alongside `current.speed` and `previous.speed` in
  `Animator::hold` so running-catch lower-body clips do not keep advancing
  between simulation steps or during Instant Replays.
- **Allow empty last names in Edit Baller and clean up Game Data delete formatting (`typing.rs`, `game_data.rs`, `menu.rs`).**
  Allowed `Field::BallerLast` to stay empty when editing a created baller
  (matching `Field::CabLast` in Create Baller), and used `boards::join_name`
  in `game_data::baller_row` and the baller-on-team delete notice so
  single-name ballers and teams do not render extra spaces.
- **Resume commentary on game over when a Gamebreaker meter was full (`sfx.rs`).**
  Called `SpeechManager::resume(false)` on `Event::GameOver` in `sfx::fire_events`
  when stopping `READY_LOOP`, so a match ending while either team's Gamebreaker
  meter is full still plays the queued closing commentary line.
- **Keep commentary paused when an Instant Replay ends while a Gamebreaker meter is full (`sfx.rs`).**
  Guarded `SpeechManager::resume(false)` on replay end in `sfx::fire_events`
  with `!w.teams.iter().any(|t| t.meter_full())` (matching `audio::pause_audio`
  and the PS2's separate `FUN_001ad958` slot-1 meter-full pause).
- **Resume interactive groove when song rotation has no replacement track (`audio.rs`).**
  Cleared `link.next` and restarted the active song's groove in `audio::next_song`
  when `sounds.rotate_song()` returns `None` (matching the load-error fallback),
  preventing a previewed interactive track from stalling silent with all music
  cues blocked when all catalog tracks are disabled in Trax.
- **Clamp post-game choice index when online rematch availability changes (`game.rs`).**
  Clamped `choice` to `options.len().saturating_sub(1)` in `game::results` so
  losing rematch eligibility (e.g. when an online opponent disconnects on the
  post-game menu while `CONTINUE` is highlighted) cannot panic on confirm.
- **Check all Be A Legend careers for Street Champ jersey unlock (`ballers.rs`).**
  Updated `ballers::outfit_extras` to check every career slot headed by the
  created baller (instead of stopping at the first matching career slot) when
  determining whether the Rucker Park '78 Street Champ jersey is unlocked.
- **Clear and hide limb glow ribbons immediately during replays, intros, or when Visual Effects are off (`trails.rs`).**
  Handled `suppressed` before the 60 Hz sample gate in `trails::sweep` and
  cleared `ribbon.past` immediately instead of decaying one sample per tick,
  preventing leftover limb ribbons from lingering into Instant Replays or
  after toggling Visual Effects off.
- **Fix Circle confirm sound on Credits and refused sounds on Rewards, Move Preview, and Edit Star (`menu.rs`).**
  Wired `audio::cue::MENU_SELECT` when pressing Circle on `Page::Credits` to
  open `CreditsRoll(CoreTeam)` (avoiding `MENU_BACK` after `MenuNavigate`
  pushes `CreditsRoll`), and wired `audio::cue::MENU_REFUSE` when previewing a
  locked move, redeeming Development Points with no baller/career, or opening
  Edit Star with no crew.
- **Avoid leading spaces or blank lines for single-name ballers on post-game boards and the HUD Opposition panel (`boards.rs`, `hud.rs`).**
  Handled blank `first_name` alongside blank `last_name` in `boards::full_name`,
  `Board::TopBallers`, `Board::Breakdown`, and `hud::opposition_panel`.
- **Order in-game menu SFX before overlay input and enable menu SFX in the online lobby (`game.rs`, `audio.rs`).**
  Added `game::InGameOverlayInput` and scheduled `audio::in_game_menu_sounds`
  before it so confirm/back presses that close Pause, Rematch Rules, Street
  School menus, or Post-Game boards do not race with overlay dismissal and
  drop their sound; also enabled `menu_sounds` during `Screen::Lobby`.
- **Show Be A Legend career progress on Created Baller slots (`careers.rs`).**
  Updated `careers::baller_slots` to look up each created baller's matching
  Be A Legend career standing (`points/500` or `Complete`) instead of always
  displaying `0/500`.
- **Show Created Baller icons on the post-game Top Ballers board (`portraits.rs`, `boards.rs`, `choose.rs`).**
  Added `portraits::sheet_for` mapping team-37 created ballers to their icon
  sheets (`0xb0..=0xb6`, `FUN_00223d88`) and negative portraits to
  `portraits::NONE` (`0x4d`), and used it in `Board::TopBallers` (and
  `choose.rs`) so created ballers no longer appear as blank tiles on Top
  Ballers.
- **Avoid UTF-8 boundary panics on Create Baller `RANDOM` names and stop key processing on `cancel` (`typing.rs`).**
  Replaced byte-based `String::truncate(max)` with char-based `clamp_chars`
  when rolling a `RANDOM` name on the Create Baller keyboard, and stopped
  consuming queued `KeyboardInput` events once `cancel` triggers.
- **Play refused sound when picking an already-selected or empty player in Create Team and Story Crew (`menu.rs`).**
  Wired `audio::cue::MENU_REFUSE` (`6`) when `Picker::pick` refuses a confirm
  in `Page::StoryCrew` and `Page::CreateTeam`.
- **Query `SidelineCamera` specifically in `head_turn::turn_heads` (`head_turn.rs`).**
  Restricted `turn_heads`'s camera query from `With<Camera3d>` to
  `With<SidelineCamera>` so `Aim::Camera` head-tracking cannot pick the
  post-game Baller Breakdown 3D preview camera when both exist during
  `Screen::Playing`.
- **Suppress special-pass ball motion trail immediately when a replay starts (`ballfx.rs`).**
  Added `&& !replaying` to the pass-trail visibility gate in `ballfx::step`
  (matching sparks and streamers) so high-refresh-rate frames with `frames == 0`
  do not briefly show the special-pass trail inside an Instant Replay.
- **Play traced cheat-entry feedback sounds (`9` accepted / `6` rejected) in User Setup (`menu.rs`).**
  Wired `cheats::Feedback::sound_event()` into `menus.cue` when entering cheat
  codes in User Setup (`FUN_002453e8`), playing `9` on accepted codes and `6`
  on rejected sequences instead of falling through to raw face-button menu SFX.
- **Play refused sound on empty/locked team and League Challenge confirmations (`menu.rs`).**
  Wired `audio::cue::MENU_REFUSE` (`6`) on empty/locked tiles in `ChooseTeam`
  and `LeagueTeam`, and on already-beaten or locked-boss confirmations in
  `LeagueRegion` (also skipping `team_set` when `start_league_match` refuses).
- **Report front-end mode 3 for Pick Up matches with two or more players on the same side (`game.rs`, `view.rs`).**
  Updated `game::front_end_mode` to check per-side seat counts (matching
  `FUN_00297c40`) so 2-player co-op and 3–4 player Pick Up games report mode 3,
  forcing the Wide camera (`view::native_camera_row`) and disabling Pause ->
  Camera Type (`pause::disabled`) just like the PS2 original.
- **Play front-end refused sound (`cue::MENU_REFUSE = 6`) on locked/refused confirmations and order `menu_sounds` after `menu::navigate` (`audio.rs`, `menu.rs`).**
  Added `audio::cue::MENU_REFUSE` (`6`, matching `FUN_001a1908(.., 6, 1)`),
  wired it on locked city (`Page::Story`), locked event (`Page::City`), locked
  court (`Page::ChooseCourt`), refused `ChoosePlayers` tiles
  (`Press::Refused`), and refused `UpdateTeam` baller/duplicate picks, and
  ordered `menu_sounds.after(crate::menu::navigate)` so per-action sound cues
  consume on the same frame instead of racing with `MENU_SELECT`.
- **Skip sneaker squeak / court-step detection while a player is airborne (`squeak.rs`).**
  Added `detect_grounded_cut` so airborne players (`height > 0.0`) do not fire
  mid-air sneaker squeaks or carry pre-takeoff velocity samples across landings.
- **Cancel remaining hoop-fire burn ticks and pending ignition on reset or replay start (`fire.rs`).**
  Cleared `Fire::burn` and `Fire::lit` inside `Fire::out` so extinguishing rim
  fireworks on game reset or Instant Replay start does not resume spawning
  leftover flames on subsequent updates.
- **Clamp rounded non-unbeaten `WIN%` averages to `.999` in High Scores and User Setup (`score_view.rs`, `users.rs`).**
  Used `u64`/`f64` arithmetic and clamped rounded thousandths to `999` when
  `losses > 0` so extreme records such as `2000W-1L` render `.999` instead of
  `.1000`.
- **Honor explicit `Button Prompts` override immediately in `prompts::xbox_pictures` (`prompts.rs`).**
  Checked `PROMPTS_XBOX` and `PROMPTS_PLAYSTATION` ahead of `nav.style` in
  `prompts::xbox_pictures` so explicit PlayStation/Xbox prompt overrides apply
  immediately without waiting for `PadNav::style` to re-sync.
- **Reset Create Team stage and logo state when starting a new team from Created Teams (`menu.rs`).**
  Reset `crew_stage`, `crew_logo`, and `team_help_gone` when opening
  `Page::CreateTeam` from `Page::Teams` (PC Settings -> Created Teams), matching
  `Page::MyTeam -> Create Team` so prior crew/team-creation state never leaks
  into a new team.
- **Preserve `Smooth Motion` and `Button Prompts` when cancelling Options changes (`menu.rs`).**
  Kept `smooth` and `prompts` alongside the other PC Settings fields in
  `put_back_options` so cancelling Options or exiting via Select does not revert
  settings already saved in Options -> PC Settings.
- **Remove deleted Created Ballers from league team 6th-man rosters immediately (`teams.rs`, `menu.rs`).**
  Stripped all created-baller records (`>= BALLER_RECORDS`) before re-attaching
  active sixth men in `teams::apply_all` and marked `team_editing.dirty = true`
  when deleting a baller in Options -> Game Data so a deleted baller who had
  joined a league team no longer lingers on that team's roster.
- **Avoid redundant autosave prompt on leaving Options -> Game Data after a manual Save (`menu.rs`).**
  Cleared `menus.data_deleted` when a memory card save succeeds in `card_menu`
  so manually saving after deleting data in Options -> Game Data does not
  trigger a second save prompt upon exiting Game Data.
- **Preserve premade baller outfit and variant when choosing Edit in Be A Legend (`menu.rs`).**
  Copied `clothing` and `clothing_variant` from the premade player record before
  computing `worn_wardrobe()` on `Page::PremadeAsk` Edit, matching My Team's
  premade Edit and Be A Legend's premade Yes paths.
- **Sync career progression fields and clear stale session state on Options -> Game Data -> Load (`menu.rs`).**
  Applied `story::apply_progression_fields` to `disc.players`, cleared stale
  `setup.users`, and reset `menus.data_deleted` in `reload_data` so loading a
  save restores career player fields and does not trigger an unnecessary
  autosave on leaving Game Data.
- **Allow changing `Display` in Options -> PC Settings when launched with a CLI/launcher display flag (`menu.rs`).**
  Removed `options::DisplayOverride` when stepping or confirming `Display` in
  Options -> PC Settings so switching between Window, Borderless, and Full
  Screen takes effect immediately even when launched with `--windowed`,
  `--borderless`, or `--fullscreen`.
- **Match created teams by baller roster membership when deleting a Created Baller in Options -> Game Data (`menu.rs`).**
  Removed created teams containing the deleted baller's record id rather than
  matching only by team nickname, preventing an unrelated created team with the
  same nickname (different city) from being deleted first.
- **Persist Pause menu settings changes when choosing `Quit Game -> REMATCH` (`game.rs`).**
  Saved gathered settings to `save.story.settings` and `street_save.dat` when
  transitioning from Pause -> Quit Game -> REMATCH into the Rematch Rules
  dialog, since the dialog's early-return path bypasses the normal
  closing-pause save.
- **Step `Display` backward when pressing Left in Options -> PC Settings (`options.rs`, `menu.rs`).**
  Added `options::pc_step_dir` so pressing Left on three-choice PC Settings rows
  (`Display` and `Button Prompts`) cycles backward (`Window -> Full Screen ->
  Borderless`) instead of stepping forward.
- **Keep explicit Options -> Trax and Pause -> Trax song previews playing when all catalog songs are disabled (`audio.rs`).**
  Marked previewed menu and match songs with `PreviewSong` so `rotate_menu_music`
  and `playlist_music` do not immediately cut off an explicit preview when every
  song in the active Trax catalog is toggled off.
- **Stop front-end menu music cleanly when all Playlist Trax songs are disabled (`audio.rs`).**
  Updated `rotate_menu_music` to stop active non-preview `MenuSong` playback and
  skip per-frame restart attempts when every Playlist song is switched off in
  Options -> Trax.
- **Stop match music cleanly and avoid per-frame restart loops when all Trax songs are disabled (`audio.rs`).**
  Added `Sounds::has_enabled_song`, cleared `Sounds::current` when `start_song`
  has no enabled track, and updated `playlist_music` to stop the active match
  song and skip restarting when every song in the active Music Experience is
  switched off.
- **Reset transient menu state (`layouts_before`, `rules_before`, user-setup mode flags, dialogs, help) on `exit_to_main` (`menu.rs`).**
  Cleared `layouts_before`, `rules_before`, `league_user_setup`,
  `school_user_setup`, `naming`, `data_ask`, `reward_ask`, and `help` in
  `exit_to_main` so exiting via Select ("Exit to Main Menu?") never leaks stale
  mode or dialog state into subsequent menu navigation.
- **Keep physical Square / Cross bindings for Instant Replay trigger and skip on Controller Layout B (`controls.rs`, `tape.rs`).**
  Stored unremapped physical button bits (`Seat::physical_buttons`) in
  `controls::read` and read them in `tape::step` so pressing Square (matching
  the on-screen replay prompt) triggers Instant Replay and Cross skips it even
  when using Controller Layout B.
- **Record the Be A Legend career star's name in Street Legends High Scores instead of opponent slot 0 (`game.rs`).**
  Resolved the Be A Legend completion Hall of Fame entry from
  `save.story.crew.first()` (`disc.players`) instead of `names.0.first()` (which
  is opponent actor slot 0 on side `0`, since Be A Legend's career crew plays on
  `story::CAREER_SIDE == 1`).
- **Play `MENU_SELECT` for Circle action bindings and Street School tutorial page dismissals (`audio.rs`, `game.rs`).**
  Updated `menu_sounds` and `in_game_menu_sounds` so pressing Circle (`O` /
  `GamepadButton::East`) on screens where Circle is an action button (Options ->
  Credits, Controller Layout vibration toggle, Be A Legend map/city Edit Baller,
  Edit Baller -> Edit Moves, Edit Moves preview, Rewards card flip, and in-match
  Pause -> Controller Layout) plays `MENU_SELECT` instead of `MENU_BACK` or
  silence, and included Street School tutorial pages (`school_prompt::Page`) in
  `in_game_menu_sounds`.
- **Keep Layout B / Layout C Shoot binding active during opening tip-off and own-team passes in flight (`controls.rs`).**
  Updated `controls::read` (`layout_offence`) so dual-purpose Shoot/Block
  buttons on Controller Layout B and Layout C map to `button::SHOOT` during
  `OpeningToss::Flight` (fixing tip-off jumps on Layout B/C) and while an
  own-team `BallState::Pass` is in flight (fixing alley-oop leaps on Layout
  B/C), while keeping `button::JUMP` for shots, rebounds, and loose balls.
- **Detect all in-match Pause option changes for post-match save and gate Layouts saves (`game.rs`, `menu.rs`).**
  Gathered full `Settings` (including `AudioSettings` volumes, `PadSettings`
  vibration, camera type, controller layouts, and Trax) in `AfterGame::options`
  at match start and in `spawn_return` so any setting changed in Pause triggers
  the post-match card save on return to the front end; gated front-end
  `Page::Layouts` Start/Exit card saves on dirty layout/vibration changes and
  synced `options_before` on entering Controller Layout.
- **Persist Options -> Trax changes into `save.story.settings` before card save and align Opposition HUD panel with `ActorLineups` (`menu.rs`, `hud.rs`).**
  Called `keep_options` in `trax_keys` before `menus.save_to_card()` so Trax
  changes saved on Start or Exit are written to `street_save.dat` instead of
  writing stale settings, and updated `hud::opposition` to read `ActorLineups`
  (falling back to `MatchSetup::lineups`) while omitting trailing spaces on
  single-name players.
- **Track the pausing player's slot (`DAT_003fef04`) and stop Circle from closing in-match Pause -> Controller Layout (`game.rs`).**
  Stored `Paused::pauser` from `input.paused_by()` when opening Pause so 2P–4P
  players view and edit their own controller layout in Pause -> Controller Layout
  instead of always editing Player 1's slot, and changed `Page::Layout` back
  handling to `else if input.back()` so pressing Circle on a controller toggles
  vibration without immediately closing the panel.

## v0.1.12-beta

- **Support Bluetooth DualSense / DualShock 4 controllers on macOS via Apple's `GameController.framework` (`mac_gc.rs`, issue #5).**
  Added a `#[cfg(target_os = "macos")]` `GameController.framework` (`GCController`
  / `GCExtendedGamepad`) backend that reads PlayStation controllers over Bluetooth
  without requiring Input Monitoring permission, automatically takes over when
  `gilrs` connects a silent Bluetooth pad (disconnecting the silent ghost entity),
  and stands down whenever `gilrs` is already delivering live input (e.g. USB-C).
- **Fix Windows fullscreen startup crashes, add launcher display mode toggle, and add portable mode (`options.rs`, `story.rs`, `street-launcher`, issue #6).**
  Mapped `DISPLAY_FULLSCREEN` on Windows to safe DXGI flip-model borderless
  fullscreen by default (opt-in exclusive fullscreen via
  `STREET_EXCLUSIVE_FULLSCREEN=1`) and changed `Alt+Enter` / `F11` to toggle
  Window / Borderless so GPUs such as AMD RDNA4 / HDR / multi-monitor setups no
  longer crash on startup. Added a persistent `Display` selector (`Auto`,
  `Window`, `Borderless`, `Full Screen`) to the launcher's Ready screen so
  display mode can always be changed without deleting `launcher.json`. Added
  portable mode (`--portable`, `STREET_PORTABLE=1`, or placing `portable.txt` /
  `launcher.json` beside the launcher/game) to keep config, saves, and unpacked
  binaries in one folder.
- **Populate unique `folder` keys on in-match Playlist songs so HUD Track Info updates on track changes (`audio.rs`).**
  Set `music::Song::folder` to the Playlist track's path in `playlist_song_meta`
  (used by `start_song` and `preview_match_song`) instead of an empty string, so
  `hud.rs`'s `song_key` detects subsequent Playlist songs and Pause -> Trax
  Playlist previews.
- **Suppress HUD Track Info pop-up panel in Street School (`0x2b2544..0x2b2550`, `hud.rs`).**
  Gated the HUD Track Info panel on `!school` in addition to `opts.track_info`
  and `!control.demo`, matching PS2 `FUN_002b2530` (`game+0x9c == 4`).
- **Use `ActorLineups` actor-slot order in commentary, match SFX, and post-game boards (`0x189f70`, `audio.rs`, `sfx.rs`, `boards.rs`).**
  Fixed `match_sounds`, `sfx::start_match`, `boards::board_pieces`, and
  `boards::star` to resolve on-court actor slots through `ActorLineups`
  (falling back to `MatchSetup::lineups` when absent) instead of the unsorted
  menu lineup order, so commentary identity/gender/nicknames, player grunts,
  speaking voices, heavy-shoe squeaks, signature trick/dunk SFX, Top Ballers
  stats/portraits, and the Baller Breakdown 3D star all stay aligned with the
  simulation's reordered actor slots.
- **Prompt to cancel dirty changes and persist saved changes on Options -> Controller Layout (`0x214880`, `0x2732e8`, `0x2736e0`, `menu.rs`).**
  Added `Page::LayoutsAsk` (`controlconfig.txt` string 2, Yes/No defaulting to
  No) when pressing Back after modifying any player's controller layout or
  vibration on front-end Options -> Controller Layout (reverting changes on
  Yes), and persisted saved layout/vibration changes via `keep_options` on
  Start or Exit.
- **Format Gamebreaker Wins spotted turbo in Rematch Rules as `%` / `GB1` (`0x25ede8..0x25ee50`, `rematch_rules.rs`).**
  Updated `rematch_rules::spot_text` in Gamebreaker Wins mode to display
  `"<N> %"` under 100, `"GB1"` (`0x5719`) at 100, and `"GB1 + <N> %"` past 100
  instead of `"<N> pts"`, matching My Rules and PS2 `FUN_0025dc88`.
- **Play menu navigation SFX in in-match overlays and match PS2 Options -> Controller Layout Circle/Start bindings (`0x1a1c40`, `0x273548..0x2735d0`, `sfx.rs`, `audio.rs`, `menu.rs`).**
  Kept the menu SFX bus active and unpaused during `Screen::Playing` so Pause,
  Rematch Rules, Street School lesson menu, and Post-Game boards play menu
  navigation sounds instead of staying silent, and wired Circle (toggle
  vibration) and Start (save and return to Options) on front-end Options ->
  Controller Layout.
- **Preview Playlist and Interactive songs from in-match Pause -> Trax (`0x219408..0x219528`, `0x1a00a8`, `game.rs`, `audio.rs`).**
  Wired Confirm on song rows in the in-match Pause -> Trax panel to preview
  both Playlist and Interactive songs immediately (switching the active match
  song and `MusicLink` cleanly), matching the PS2 Preview legend and radio
  widget behavior.
- **Match PS2 Pause -> Controller Layout vibration key and Pause -> Trax table (`0x2bd360..0x2bd3bc`, `0x4678d0`, `pause.rs`, `game.rs`).**
  Mapped Circle (`O` / East) to toggle controller vibration on the in-match
  Pause -> Controller Layout panel while allowing Back to close the panel
  (`0x2bd360..0x2bd3bc`), and updated Pause -> Trax to follow the PS2 table at
  `0x4678d0` (switching between Interactive and Playlist songs, adding Song
  Rotation, Track Info, and Exit rows, and clamping cursor bounds on mode
  toggle).
- **Preview Interactive songs in Options -> Trax and suppress Back to Basics combo lines / No Gamebreakers meter targets (`0x219408..0x219528`, `0x1a0148..0x1a0208`, `0x2adaa0..0x2adbd0`, `menu.rs`, `audio.rs`, `hud.rs`).**
  Added PathFinder/in-game song preview support when pressing Confirm on
  Interactive rows in Options -> Trax (stopping the interactive preview on
  leaving Trax so menu rotation resumes), suppressed the bottom combo line in
  Back to Basics (`0x2b8894..0x2b88a4`), and hid the Gamebreaker meter target
  bars in No Gamebreakers (`game_type == 3`, `0x2adaa0..0x2adbd0`).
- **Match PS2 HUD mode visibility, popup gates, and spotted-start initialization (`0x2afdd0..0x2aff94`, `0x2b8818..0x2b88a4`, `hud.rs`, `portraits.rs`).**
  Hid the HUD score numbers in Trick Point Challenge and Gamebreaker Wins
  (`0x2afdd0..0x2afe48`), hid the HUD trick-points readouts and suppressed
  pop-ups in Back to Basics (`0x2afee8..0x2aff34`, `0x2b8894..0x2b88a4`) as
  well as non-dunk basket pop-ups in Dunks Only (`0x2b8818..0x2b887c`), seeded
  score boxes and pocketed/filled Gamebreaker meters at match start so spotted
  points don't flash `+N` at tip-off and spotted turbo >= 100 shows the
  pocketed bar immediately (`0x2afe84..0x2aff94`), and clamped scaled portrait
  crop dimensions in `portraits.rs` to prevent row-stride mismatches on
  non-integer HD texture scales.
- **Stop re-firing stale `TickEvents` while paused or during a new match's intro (`game.rs`, `audio.rs`, `sfx.rs`, `pads.rs`).**
  Reset `TickEvents` on `OnEnter(Screen::Playing)` so a previous match's final
  events never replay during the next match's intro, and gated `match_sounds`,
  `song::cues`, `sfx::fire_events`, and `pads::rumble` on `!Paused::on` so
  pausing on an event tick never repeats commentary, SFX, music cues, or
  controller rumble at 60 Hz while the pause menu is open.
- **Accept special jersey outfit codes in online created-player sync (`net_looks.rs`).**
  Updated `NetLooks::decode` to allow special outfit codes `54..=81` (jersey
  cards, joined league team uniform `80`, and Street Champ jersey `81`) in
  addition to standard kit outfits `0..=10`, instead of rejecting created
  ballers wearing unlocked jerseys in online matches.
- **Clear cached gloss materials when court specular maps change (`street-render/gloss.rs`).**
  Cleared `gloss::apply`'s `Local<Made>` cache whenever `SpecularMaps` changes
  so switching courts never reuses a stale court's specular map on newly
  spawned meshes or retains previous matches' `GlossMaterial` handles.
- **Skip Smooth Motion blending during replays and while paused (`smooth.rs`).**
  Updated `smooth::blend` to check `Tape::replaying()` (clearing `Smooth::tick`
  so replays are never double-blended over `tape::pose_bones` and replay exit
  never blends from the last replay pose into the live pose) and `Paused::on`
  (freezing transforms immediately on pause without a 16 ms tail creep).
- **Keep paused commentary muted when adjusting volume sliders in Pause (`audio.rs`).**
  Updated `apply_volumes` to skip `CommentaryVoice` sinks while `Paused::on`
  is active so changing audio sliders in Pause -> Audio Options does not
  unmute a pause-silenced commentary stream before resuming.
- **Promote pending Track Info panels cleanly, respect live Track Info toggle, and hide off-screen badges after game over (`hud.rs`).**
  Updated `step_panel` so a `pending_song` queued during the intro (or left
  after an early busy-dismissal of the Opposition panel) promotes to `hud.panel`
  once clear instead of remaining stuck; cleared pending/active Track Info
  panels when `opts.track_info` is turned off in Pause; and hid
  `offscreen_indicators` during `Phase::Over` to match 3D floor indicators.
- **Match PS2 Slot 65, 67, and 70 (`Gamebreaker` over, `MeterDropped`, `Pocket`) SFX, music, and speech-resume gates (`0x1a6b80`, `0x1a3308`, `0x1a3868`, `0x1ab5f8`, `sfx.rs`, `song.rs`, `audio.rs`).**
  Wired `Event::MeterDropped` in `song::cues` to `settle(..., event::MAIN)`
  (`FUN_001ab5f8`), tracked per-team `ready_level2` (`listener+0x10`) in
  `Effects` so `MeterDropped` fires `ev::HUD` `0x13` (Level 2) or `3` (Level 1),
  gated `ev::READY_LOOP` stop and `speech.resume(true)` in `Gamebreaker` over,
  `MeterDropped`, and `Pocket` on the *other* team's meter not being full
  (`FUN_001a7740`), and tracked active gamebreakers (`listener+0x28`) in
  `Effects` so missed or blocked gamebreaker shots stop `ev::GAMEBREAKER_LOOP`
  and settle `ev::READY_LOOP` / speech (`0x1a6b80`).
- **Match PS2 sneaker-squeak court-step cadence, shoe-weight flag, and pause gating (`0x1a51e0`, `0x1a7560`, `squeak.rs`, `sfx.rs`).**
  Updated `squeak_system` so `COURT_STEP` (`0x46`) fires on squeaks 2, 6, 10,
  ... (`DAT_004bb2c8` even and `DAT_004bb2cc` odd at `0x1a51e0..0x1a5214`)
  rather than every odd squeak, derived the shoe-weight parameter from
  `weight_lb > 200` independent of gender (`FUN_001a7560`), and gated
  `squeak_system` on `!Paused::on` and advancing `sim.world.tick`.
- **Support live Visual Effects toggles and hide breath on invisible players in court ambience (`ambience.rs`).**
  Always spawn `BreathPuff`, `LitterPiece`, `FirePiece`, and `SteamPuff`
  entities on match entry and gate their visibility via `options::effects_on`
  in `blow_litter`, `vent_steam`, `breathe`, and `burn` (while preserving
  shared RNG draw order), so toggling Visual Effects on or off in Pause takes
  effect immediately. Also hide `BreathPuff` sprites when the owning player
  is hidden (non-cast intro players and post-game empty court) and reset
  `light_hoop`'s `replaying` flag between matches.
- **Match PS2 disabled-widget brightness on Choose Court (`choosecourt.rs`) and reset ball rotation on new matches (`view.rs`).**
  Updated `choosecourt::LOCKED_SHADE` from `0.45` to the native `0x7f / 255.0`
  widget disable brightness (`0x2692fc` / `FUN_00239990`), and reset
  `sync_ball`'s accumulated spin quaternion when `sim.world.tick < *last`.
- **Pause hoop net simulation while paused and ignore hidden ball colliders (`street-render/net.rs`, `game.rs`).**
  Added `street_render::net::NetPaused` synced from `Paused::on` before
  `net::step`, gated `show_rims` on `!Paused::on`, and filtered
  `NetCollider` queries by `InheritedVisibility` so nets freeze cleanly on
  pause and a hidden end-of-game ball never disturbs them.
- **Respect live Visual Effects toggles mid-match in limb trails and ball FX (`0x1f0224`, `0x2050cc`, `trails.rs`, `ballfx.rs`).**
  Removed `.run_if(options::effects_on)` from `trails::spawn_ribbons`/`sweep`
  and `ballfx::spawn`/`step` and checked `options::effects_on` inside the
  update systems instead, matching `SLUS_206.51` (`config+0x12c` bit 5):
  toggling Visual Effects off in Pause now hides active ribbons, sparks,
  streamers, and pass trails immediately rather than freezing them visible,
  and toggling it on mid-match works even when a match started with Visual
  Effects off.
- **Drive authored staged-script screen effect layers during match intros (`intro.rs`, `screen_fx.rs`).**
  Added `MatchIntro::effect_clock` and wired `screen_fx::stage` to sample
  `timeline.effect_layers(clock)` during court and player intro scripts in
  addition to Level 2 Gamebreaker sequences, advancing through freeze holds
  on the native manager clock.
- **Dispatch authored staged-script sound commands during match intros (`FUN_00331630`, `sfx.rs`).**
  Added `sfx::active_staged_script` and updated `sfx::fire_events` so authored
  AEMS sound commands (`c.sound()`) in `SCRIPTS.BIN` play during court and
  player intro scripts (`MatchIntro::current`), not only during Level 2
  Gamebreaker sequences, while remaining suppressed during replays.
- **Match PS2 Slot 61 player/boss/legend intro commentary (`0x1a58d8..0x1a59ec`, `intro.rs`, `audio.rs`).**
  Stored the second intro script's featured player record (`*(game+0x428)+0x2c`)
  on `MatchIntro::featured` and implemented `audio::intro_identity_packet` so
  Bobbito's pre-tipoff introduction announces Streetball Bosses (`FUN_001a78a0`),
  Legends (`FUN_001a7a90`, gated by `name_words_off`), Team Lunatics
  (`config+0x90 == 0x2f` -> `0x40`), and Be A Legend tournament finals
  (`rounds - round == 1` -> stage word `4`).
- **Match PS2 tournament-round court intro commentary word (`0x1a57dc..0x1a5840`, `audio.rs`).**
  Added `audio::intro_stage_word` so Slot 61's court-introduction commentary
  event (`id = 3`) passes word 2 = `2` in Be A Legend tournaments when
  `rounds - round == 2` (`FUN_001eae48 - FUN_001e82f8 == 2`) instead of
  hardcoding `1`.
- **Match PS2 Street School controller-layout button icons (`FUN_002b4288`, `0x48c190`/`0x48c1c0`/`0x48c1f0`).**
  Added `school_prompt::button_frame_for` covering all three native controller
  layouts (Layout A, B, and C) and wired `hud::draw` to pass the active user's
  `opts.layouts[pad]` so Street School lesson prompts display the correct face
  buttons when using Layout B or C.
- **Match PS2 HUD panel busy gates (`0x2b3300..0x2b3388`) and game-point suppression (`0x2b358c`, `0x2b3750`).**
  Updated `hud::step_panel` so that while the shot clock, violation, or combo
  line is visible, a Track Info / Opposition panel (`0x3f`) in its first two
  seconds holds at `counter = 0` (`alpha = 0`, skipping invisible draw calls)
  and a panel at/past two seconds or leaving is dismissed immediately instead of
  overlapping the bottom HUD. Updated `hud::game_point` (run after the panel
  step, as in `FUN_002b3048`) to suppress `"WIN BY TWO!"` / `"SCORE NOW FOR WIN!"`
  while element `0x3f` is active.
- **Smooth Motion interpolation for 3D on-court player indicators and match-reset/suppression for sneaker squeaks (`smooth.rs`, `squeak.rs`).**
  Added `Indicator`, `TeamIndicator`, and `ShotDot` to `smooth::track` (and
  reset `Smooth::tick` while hidden so reappearing indicators snap cleanly),
  eliminating 60 Hz indicator jitter under smoothly interpolated players on
  high-refresh displays. Updated `squeak_system` to suppress sneaker squeaks
  during staged sequences, intros, and `Phase::Over`, and to reset `CutState`
  history on a new match.
- **Suppress head-turn overrides during staged sequences/intros and reset on new matches (`head_turn.rs`).**
  Updated `head_turn::turn_heads` to skip bone-21 head-look overrides while a
  staged Level 2 Gamebreaker sequence (`w.sequence.is_some()`) or court intro
  is playing, and to reset per-player `Turn` state when `w.tick < t.tick` so
  a new match never inherits stale head rotations from the previous match.
- **Record and slerp ball orientation in instant and gamebreaker replays (`tape.rs`, `view::sync_ball`).**
  Added `ball_rotation: Option<Quat>` to `tape::Frame` and slerped it between
  recorded replay frames in `view::sync_ball` so the ball continues spinning
  smoothly during slow-motion replays instead of freezing at its live
  orientation.
- **Match PS2 gamebreaker ball streamer UV scroll rate (`0x1f856c..0x1f85a4`).**
  Fixed `ballfx.rs` to advance the streamer UV phase by `0.6 / 60.0` (`0.01`
  per frame, 0.6 repeats/second) rather than `1.0 / 60.0 / 0.6` (`0.0278` per
  frame, 2.78× too fast).
- **Match PS2 limb trail colour, state bits, and suppression gates (`0x204ff0..0x2051f8`).**
  Fixed `trails::PASSOUT_BLUE` from `[100, 169, 220, 245]` to the native
  `[100, 169, 245, 220]` (`0x205048..0x20507c`), added actor state bit 15
  (`Player::leaping`, `0x16e9e0`) and bit 6 (`Action::Passing`, `0x16e9a0`) to
  combo-coloured limb trails, and suppressed trails during staged sequences /
  intros (`FUN_0013e358`) and `Phase::Over` (`game+0xf4 == 9`).
- **Match PS2 behind-camera off-screen indicator projection (`0x2b6530..0x2b6630`) and Trick Point Challenge game-point hoop check (`0x2b3604..0x2b36ac`).**
  Updated `hud::offscreen_indicators` and `hud::offscreen_placement` to project
  behind-camera players directly from camera-space 2D direction, normalizing
  and scaling by `1260.0` with the PS2 South fallback (`len < 0.001`) so
  players directly behind or on the camera plane never disappear. Updated
  `hud::game_point` for Trick Point Challenge (`Goal::TrickPoints`) to require
  the ball to be strictly closer to the possessing side's attack hoop than the
  other hoop (`FUN_00140518` + `0x18cdb0`).
- **Track actor pelvis XZ (`FUN_0019cce8`, `0x314ab8` / `0x314b0c`) for 3D on-court player indicators.**
  Updated `view::sync_indicator` to place the team disc/star, 1P..4P 4-quadrant
  ring, and shot-range center dot at `World::actor_pose(slot)`'s root/pelvis XZ
  (`model+0x20`, `y = 0`), falling back to `p.position` without disc poses, so
  on-court indicators stay centered under the player's body through dunks,
  layups, dives, tricks, and stands.
- **Clear active stand and box-out when a block jump starts (`FUN_0015d3a0`).**
  Updated `World::jump_press`'s block jump branches to call `release_box_out`
  and clear `stand`, `boxing`, and `boxed` (matching `FUN_0019c2f8` replacing
  channel 0's stand script, as the rebound branch already did). Eliminated
  `p5`'s `0.104 ft` planted-foot swing on the first tick of his `u=3184` block
  jump (`0.1126 ft` → `0.0194 ft`, reducing `p0` at `u=3318` to `0.0001 ft`
  and `p4`/`p5` at `u=3374` to `0.005 ft`).
- **Preserve `channel+0x50` (`Standing::base`) across interrupted stand blends.**
  Updated `start_stand` to carry `prev.base.or(prev.from.map(|f| f.0))` forward
  when a new stand interrupts an in-progress stand blend (and gated gait-channel
  `base` inheritance on `caught.is_none()` so stands starting from action clips
  do not inherit stale gait rows), and updated `stand_blend_from_gait` to check
  `s.base.or(s.from)`. Fixed `p4`'s `u=3301..3335` `BOX_OUT` → `READY` →
  walk row `2` `RecordStart::Share` frame offset and extended the `attract3`
  `DBGSYNC=1280` draw horizon from `u=3355` to `u=3375` (+20 updates; +1,075
  updates past `u=2300`, 2,095 consecutive matching updates from `u=1280`).
- **Box-out locomotion hold (`0x16719c..0x167250`), `box_cooldown` (`actor+0x238`), and `stand_path_with` script row.**
  Passed the ending script's clip row (`script_row`) into `stand_path_with`
  when a callback-1 action (such as a block jump) finishes so defenders do not
  skip starting a defence stand when stale `gait_channel.row` is already in
  `DEFENCE_ROWS` (`65`). Wired `FUN_00163d40`'s box-out locomotion hold
  (`0x16719c..0x167218`), `actor+0x238` (`box_cooldown = fps / 10` on breakout,
  checked in `boxable` at `0x134fa0`), `release_box_out` on breakout, and
  immediate `boxing`/`boxed`/`speed = 0` initialization in `box_out_contact`
  (matching `FUN_0019c2f8`). Extended the `attract3` `DBGSYNC=1280` draw
  horizon from `u=3289` to `u=3355` (+66 updates; +1,055 updates past
  `u=2300`, 2,075 consecutive matching updates from `u=1280` to `u=3354`).
- **Refresh live hand (`actor+0x25c`) before stepping multi-clip stand scripts.**
  Updated `stand_first_output` and `stand_tick_turning` to sync `s.run.left`
  from `gait_channel.hand == 2` before each step so `8e f8` blends inside
  multi-clip stand scripts (such as dribble stops that switch hands before
  blending into `673`/`672`) pick the current live hand. Eliminated `p2`'s
  `u=2919` wrong-hand dribble flip and extended the `attract3` `DBGSYNC=1280`
  draw horizon from `u=2956` to `u=3289` (+333 updates; +989 updates past
  `u=2300`, 2,009 consecutive matching updates from `u=1280` to `u=3288`).
- **Dribble-stop `Step::Carry(1.0)` (`0xaa`) and pre-step `Call(7)` pelvis heading in `stand_tick_turning`.**
  Decoded opcode `0xaa` (`FUN_00194848`) in `trick_disc.rs` and added
  `Carry(1.0)` to all three dribble-stop scripts (`0x443ad4`, `0x443b1e`,
  `0x443b68`) in `stand_tables.rs`, preserved `flight.moved` (`actor+0x220`)
  across `Action::None` in `jump::flight_tick`, and updated `stand_tick_turning`
  to handle `Step::Carry` and read the pre-step pose (`prev`, `FUN_00154230`)
  for `Call(7)` (`ran.face`). Eliminated `p0`'s `u=2750..2800` dribble-stop
  position and heading drift (`0.00000` ft) and extended the `attract3`
  `DBGSYNC=1280` draw horizon from `u=2873` to `u=2956` (+83 updates; +656
  updates total past `u=2300`, 1,676 consecutive matching updates from `u=1280`).
- **Split `post_call_release` (`0x15ad84`) and `post_call_start` (`0x15b544`) around locomotion (`0x15b084`).**
  Moved `post_call_start` (`post_call_for_ball_2`) after `stand_path` while
  keeping `post_call_release` before locomotion, matching the PS2 update order
  so an off-ball offence player still runs `stand_path`'s draw (`0x1682dc`) on
  the update `post_call_for_ball_2` starts. Fixed the `attract3` `u=2748`
  divergence and extended the `DBGSYNC=1280` draw horizon from `u=2748` to
  `u=2873` (+125 updates; +573 updates total past `u=2300`, 1,593 consecutive
  matching updates from `u=1280`).
- **Keep `stick_run` (`actor+0xa0`) counting through running catches (`0x1589d0..0x1589e8`).**
  Preserved the unmasked pad stick strength for `stick_run` while `run_kept`
  holds channel 0 during a running catch (`0x15aabc..0x15aae0`), while keeping
  standing catches (`0x15ab08`) and restart recovery holds (`0x158a64`)
  clearing it. Restored `p0`'s dribble-stop selection (`DRIBBLE_STOP_FIRST + 1`,
  `0x443b1e`) at `attract3` `u=2683` and extended the `DBGSYNC=1280` draw
  horizon from `u=2683` to `u=2748` (+65 updates; +448 updates total past
  `u=2300`, 1,468 consecutive matching updates from `u=1280`).
- **Running-catch gait rate (`FUN_00163d40` `0x167e8c`) and active-clip live hand (`0x14cc40..0x14cd54`).**
  Passed the current frame's input into `touch::catching_start` / `catching_begin`
  and updated `gait_channel.frame_step` (and `rate_store`) from `record_speed`
  right after `select_gait` before `run_kept` locks channel 0, eliminating
  `0.041` ft of running-catch clip-root drift on `p0` at `attract3` `u=2607..2635`.
  Also updated `World::follow_hand` to read the active catch play-out or stand
  script clip's own hand flags instead of falling through to `stand_hands` during
  `stand::PLACEMENT`, preventing `p0`'s live hand from flipping from left (`2`)
  to right (`1`) during the `u=2246` inbound hold and extending the `attract3`
  `DBGSYNC=1280` draw horizon from `u=2635` to `u=2683` (+48 updates; +383
  updates total past `u=2300`, with five of six players at `0.00000–0.00003` ft).
- **Front-behavior pass target in `PICK_OFF_BALL` (`FUN_0013b900` -> `vt+0x24`).**
  Wired `plays::predicted` through `Brain::front_pass_target` (`FUN_00133380`,
  `vt+0x24`) instead of `ctx.heading_for` (`vt+0x1c`), so `CutKind::NetIn`
  clamps its predicted point to 10 ft from the rim while the cutter is still
  within 10 ft (`FUN_00110ae8`). Eliminated the premature `PICK_OFF_BALL` pass
  at `attract3` `u=2553` and extended the `DBGSYNC=1280` draw horizon from
  `u=2553` to `u=2635` (+82 updates; +335 updates total past `u=2300`).
- **Exact AI stick word in `stick_word` and `guard_stance` (`actor+0x88`).**
  Used `input.word` directly in `backdown::stick_word` and wired `guard_stance`
  through it instead of recomputing `atan2` from the quantized `i8` stick,
  eliminating a 1-unit boundary flip (`726` → `727`) at `attract3` `u=2503` and
  extending the `DBGSYNC=1280` draw horizon from `u=2503` to `u=2553` (+50
  updates; +253 updates total past `u=2300`).
- **EE chop-toward-zero rounding in `native_heading` / `native_atan` (`FUN_0018ce78`).**
  Switched `ordinary::native_atan` and `ordinary::native_heading` to PS2 EE
  chop-toward-zero arithmetic (`math::ee_atan`/`ee_atan2`/`ee_mul`/`ee_add`),
  eliminating a 1-unit heading boundary error at `attract3` `u=2291` (`667` vs
  PS2's `668`) and extending the `DBGSYNC=1280` draw horizon from `u=2397` to
  `u=2503` (+106 updates, `0.00000–0.00001` ft across all six players).
- **Formation restart placement script (`0x4574e2`).** Started `stand::PLACEMENT`
  on `snap_formation` and its one-update `snap_hold` (`FUN_001704e0`), restoring
  native clip-65 root sway during inbound waits and extending the `attract3`
  `DBGSYNC=1280` draw horizon from `u=2300` to `u=2397` (+97 updates,
  `0.00000` ft across standing players).
- **Crowd cheer parity for diving steals and intercepted passes.** Wired diving
  steals (`dive.rs`) and intercepted passes (`crowd.rs`) through the slot-15
  crowd cheer call (`FUN_0014cb28` -> `FUN_001a63e0`, `0x27`), matching the
  PS2 sound listener's unconditional crowd call on every steal.
- **On-court indicator / shadow depth layering.** Placed the four under-foot
  indicator layers at `y = 0.008..0.017` below `shadow::LIFT` (`0.03`) and
  aligned the shadow child's sort origin to `LIFT`, so player shadows blend
  cleanly over the under-foot indicators instead of depth-clipping them.

## v0.1.11-beta

Fixes decoding of the disc's `ind1.o` and `ind4.o` floor indicator meshes so
the authentic four-layer PS2 under-foot player indicators render in-game
instead of falling back to the placeholder ring, and fixes off-screen indicator
alignment in Street School. Online-compatible with `v0.1.10-beta` (protocol 28).

- **On-court indicator mesh decoding (`Color_ClipTexture`).** Added support for
  EAGL's `Color_ClipTexture` VU layout (`V4-32` positions at `0x17`, `V4-32` STQ
  UVs at `0x5f`) so `/XF/XF000003`'s `ind1.o` and `ind4.o` floor indicator
  meshes decode cleanly instead of falling back to the placeholder ring, along
  with disc-backed verification tests against the retail ISO.
- **Street School off-screen indicator alignment.** Stopped Street School's
  vertical HUD bar shift from offsetting screen-projected `OFFIND.SSH`
  off-screen player indicators.

## v0.1.10-beta

Authentic PS2 on-court and off-screen player indicators, plus a major leap in
PS2 move-for-move simulation accuracy — the third demo match now matches the
PS2 across updates 0–1446 free-running and reaches update 2300 with sync at
1280 (99.94% of all player-ticks within 0.0005 ft). Online, everyone in a
match needs this version (protocol 28).

- **Authentic PS2 on-court player indicators.** Replaced the placeholder floor
  ring with the disc's four-layer under-foot indicator system (`ind1.o`,
  `ind4.o`, `onscr2.ssh`, and per-court `COURTFX` colors): 1P–4P's 45°-rotated
  4-quadrant pad ring (plus 5P/6P online colors), the red / yellow / green
  shot-range center dot under the human ball handler, and the human team's
  backing disc and star when Onscreen Help is enabled.
- **Authentic PS2 off-screen player indicators.** Replaced the floating
  over-head badge with `OFFIND.SSH`'s 1P–4P numbered badges and 8-direction
  compass chevrons (NW, N, NE, W, E, SW, S, SE) clamped to the screen edge
  whenever a human-controlled player moves off-screen or behind the camera.
- **PS2 move-for-move simulation accuracy.** Closed dozens of subtle gaps in
  post-up defense, pick stances, trick/freestyle outgoing blends, contact push
  replanting, reaction facing & left/right hand selection, court-edge
  deflection, dribble-hand switching, AI juke/turbo combo inputs, inbound pass
  sweeps, and instant-replay camera timing.

<details><summary>Every change in detail</summary>

- Replaced the placeholder floor annulus and floating head badges with 1:1 PS2 on-court and off-screen player indicators (`art.rs`, `view.rs`, `hud.rs`, `game.rs`, `shooting.rs`):
  - **On-court 3D indicators (`0x313840`, `0x313d58`, `0x314390`, `0x3149a8`)**: loaded `ind1.o`, `ind4.o`, and `onscr2.ssh` (entries 0, 2, 3) from `/XF/XF000003`. Renders the 45°-rotated 4-quadrant pad ring (`ind4.o`, scale `0.2`) for 1P..4P (plus 5P/6P online), the red/yellow/green under-foot shot-range center dot (`ind1.o`, scale `0.05`, `World::shot_indicator_tier` via `FUN_00171690` against `0x49a278` thresholds `[48, 61]` / `[20, 30]`) for the human ball handler, and the human team's backing disc (`INDICATOR_CIRCLE`) and star (`INDICATOR_STAR` scaled by `3/5`) (`ind1.o`, scale `0.145`) from `/COURTFX/<COURT>.BIN` when Onscreen Help is enabled; all hidden in demo mode, intros, replays, and staged sequences.
  - **Off-screen 2D indicators (`0x22eb40..0x22ff90`, `0x2b64b0..0x2b6800`)**: draws 1P..4P's `OFFIND.SSH` numbered badges and 8-direction compass chevrons (NW, N, NE, W, E, SW, S, SE) clamped to `[107, 558] × [107, 403]` whenever a human-controlled player projects outside `[0, 670] × [0, 470]` or behind the camera (respecting `NoHud`, pause, demo, and replays).
- Captured the outgoing channel 0 pose (`Player::trick_held`, `trick::World::trick_outgoing`, `trick.rs`, `held.rs`) when a trick, freestyle, or clearout starts (preserving `blend_held` / `blend_from` when the press tick's locomotion just queued a new gait blend with `blend_counter == 7`, or the live stand/gait blend pose) and passed `trick_held` + `play.turn` into `held.rs::channel_zero` and `trick.rs::scripted_pose`, eliminating `p0`'s final error at third demo update 1967 (`0.02783` ft -> `0.00000` ft; `ball` error at update 1963 `2.016` -> `0.100` ft) and halving `p3`'s update 2028 error (`0.06860` -> `0.03421` ft).
- Restored `POST_STANCE`'s `TowardBall` callback (`0x457384`, `83 05`, `stand.rs`): on PS2, `0x168408` queues `POST_STANCE` and `0x16842c` writes `wanted = pair_word(i, nearest_opponent)`, after which the channel step executes `0x457377`'s `TowardBall` callback (`actor+0xb0` toward the ball's XZ), eliminating `p1`'s 15 remaining post-defence contact and `FACE_UP` plant errors at third demo updates 1659, 1661–1664, and 1687–1696 (`0.28875` / `0.16562` ft -> `0.00000` ft).
- Fixed `PICK_STANCE` (`0x44ba7b`, `lib.rs`, `backdown.rs`): `pick_stance_hold` (`0x15b7d4`) is skipped while `backdown_holds` holds (`0x15b084..0x15b088` jumps to `0x15b864` on channel 0 bit `0x2`), and `backdown_holds` now checks `s.run.pc < 8` (until `Flags(0x0)` at step 7) instead of `s.run.pc < 7`, so `PICK_STANCE` completes its 5-tick blend and plays `record 64`'s `PlayOut` root motion instead of restarting every tick (eliminating `p4`'s remaining errors at third demo updates 1859–1862, `0.02111` ft -> `0.00000` ft).
- `World::select_gait_with` (`lib.rs`, `gait_select::guard_clip`, `FUN_00163d40` at `0x166f94..0x166ff0` and `0x167eac..0x167ebc`) now compares `record.rows` against the blend's target clip (`+0x54`, `channel.row`) rather than the outgoing clip (`+0x50`, `playing`) while a moving gait blend is active, so switching back to the outgoing row mid-blend still runs `share_start` instead of resetting phase to `0` (eliminating `p3`'s opposite-phase gait sway across third demo updates 2195–2244, `0.02846` ft -> `0.00000` ft).
- `World::radius_toward` (`contact.rs`, `FUN_001337e0` at `0x13388c`) now reads the pre-step pair-angle table via `self.pair_word(me, other, &t.places)` (`FUN_0016f508`) instead of live post-step positions, eliminating `p0`'s single-tick missed contact push at third demo update 1517 (`0.07335` ft -> `0.00000` ft).
- `World::step` (`lib.rs`, `LatePress::Pick` before `0x15b6c0`) now updates `wanted` (`actor+0xb0`) and `course` (`actor+0xb4`) from the moving stick (`FUN_00163d40` at `0x167d34..0x167d38`) before `pick_press` starts the pick reaction and skips `Player::walk`, eliminating `p4`'s 14-word heading offset across all 30 ticks of his screen at third demo updates 1868–1897 (`0.04386` ft -> `0.00000` ft).
- Added `button::NO_TURBO` (`input.rs`, `ai/pad.rs`, `FUN_00182280` at `0x1823f4..0x182438` and `FUN_00163d40` at `0x167c0c`) so AI pads that hold trick/dunk combo shoulder bits (`0x4000..0x20000`) without `bits::TURBO` (`0x2000`) still select their combo slot (`input.turbos()`) without triggering turbo locomotion speed or turbo drain (`input.turbo()`), eliminating `p3`'s trick coast speed error at third demo updates 2024–2027 & 2029 (`0.02637` ft -> `0.00000` ft).
- `World::step` (`lib.rs`, `FUN_00163d40` at `0x16755c..0x16785c` before `0x167d10`) now updates a guarding defender's `wanted` (`actor+0xb0`) to `pair_word(i, nearest_opponent)` when moving the stick while `holds_post` holds him in post defence (`718 | 719`).
- `World::toward_rim` (`backdown.rs`, `FUN_0016f260` at `0x16f260..0x16f290`) now reads the pre-step hoop-angle table (`control.tables.places`, `game+0x35c` + 512) instead of the live post-step player position, keeping `post_slide` and backdown angle checks independent of player update order.
- `World::select_gait_with` (`lib.rs`) now looks up `gait_select::record_start` by `script_rows(index, record.rows, false)[0]` instead of `record.rows[0]`, so records whose gait-table rows are ordered opposite their `0x3e7370` script primary row (`shuffle_forward_1` `[43, 42]` and `shuffle_back_1` `[45, 44]`, plus record 72) preserve the channel's mid-blend `blend_held` pose on transition instead of dropping it (eliminating `p0`'s `1.1395` ft `stand 6` divergence at third demo updates 1801–1812 -> `0.00000` ft).
- Ported `FUN_00183be8` (`ai::offence::juke_percent`, adding `skill(0, 5, 40, 40)` when `recent_event` holds) to all four remaining AI callers (`PostUp::avoid_mode`, `Drive::juke_or_avoid`, `CarrierMove::update`, `FastBreak::update`), eliminating `p3`'s steering and planted jump-shot offset at third demo updates 2105–2128 (`0.1064`–`0.3840` ft -> `0.00000` ft).
- Ported post-defense wanted-facing updates (`backdown.rs`, `stand.rs`), cutting `p1`'s third demo updates 1660–1696 errors (`0.4025` -> `0.0005` ft at 1660, `0.0136` -> `0.00001`–`0.0026` ft across 1665–1686, and `1.003` -> `0.1656` ft across 1687–1696):
  - `World::post_slide` (`FUN_0015da28`, `0x15dca8..0x15dcf4`) now updates `wanted` (`actor+0xb0`) to `pair_word(i, nearest_opponent)` whenever `|angle_diff(heading, to)| > 43` (`0x422caa8b` truncated) on post-defense rows `718 | 719`, even when the slide branch itself is skipped.
  - Entering `POST_STANCE` (`0x168414..0x16842c`, `stand.rs`) now sets `wanted` via `pair_word(i, nearest_opponent)` and preserves it over `POST_STANCE`'s `TowardBall` callback (which ran before `0x16842c` on PS2).
- Player-to-player contact push (`contact.rs`, `FUN_001343e8` at `0x135f5c..0x135f94`) now calls `contain(i)` (`FUN_0016f900`) and shifts `stand.plant` and `flight.point` (`actor+0xf0`/`+0xf8`) by `after - before`, so a pushed player in a planted stand is not snapped back to his old planted foot (cutting `p0`'s third demo updates 1512–1516 error from `1.64` ft to `0.00001` ft).
- `World::step` (`lib.rs`) now calls `stand_replant` after callback-1 `turn_to_wanted` when a newly-started stand planted a foot on that update (matching `FUN_00156f48`, `0x157800..0x157954`, and the normal path at line 2398), eliminating `p0`'s `0.334` ft first-tick stand jump at third demo update 1994 (`0.00000` ft across updates 1969–2026).
- Fixed two PS2 parity gaps in reaction sector/mirror selection (`contact.rs`, `stand.rs`, `trick.rs`, `trick_tables.rs`), eliminating `p0`'s 58-update reaction/stand/walk divergence at third demo updates 1968–2026 (`0.56`–`2.12` ft -> `0.00000` ft):
  - `World::facing_units` (`FUN_0018d9f0` and `FUN_0018d1f8`) now reads `wanted` (`actor+0xb0`) instead of `heading` (`actor+0xa8`), while `BACKDOWN_IN` (`FUN_00177750`, `stand.rs`) explicitly reads `heading` (`actor+0xa8`).
  - Added `trick::Select::NearBall` (`8e f5`, `FUN_001978b0`) for the seven two-record reaction scripts (`REACTIONS[11, 12, 13, 14, 16, 18, 19]`), picking the alternate record when the actor's left hand (bone 15) is nearer the ball than his right hand (bone 19).
- Aligned post-defense clip checks in `contact.rs` (`FUN_001337e0`, `0x133878`) and `player.rs` (`FUN_00168ea8`, `0x168f9c`) with the full `FUN_0016ebe8` clip set (`0x18e`, `0x18f`, `0x2cc..=0x2cf`) instead of only `718`/`719`.
- `World::on_post_up_clip` (`FUN_0016ec80`, `backdown.rs`) now checks the live channel 0 clip (`channel(i)`) before falling back to `channel_row(i)`, so a trick started out of a post-up dribble does not keep disabling the trickster's limb contact radius (`contact.rs`, cutting the third demo match's update 1967–1968 contact error from `0.35` ft to `0.000008` ft).
- Fixed two PS2 parity gaps in swipe hand-over ordering and non-switch stand completion (`lib.rs`):
  - `swipe_hand_over` now runs alongside `shot_tail_over` before `select_gait_edge` and `touch_ball_posed`, matching the PS2's draw order (`0x168b84`/`0x168de8` before `0x15e6b4` at third demo update 1540) and eliminating `p1`'s `0.0052` ft/tick walk-row drift at updates 1547–1571.
  - Callback 1 completion for non-switch stands (such as `BACKDOWN_BACK`) now applies `FUN_00156f48`'s velocity step on that update instead of skipping it alongside `stand::SWITCH`, eliminating a `0.35` ft single-tick stall at update 1698.
- Fixed air-pass `wanted` facing in `passing.rs` (`0x1603d4..0x160414`, `0x160eb0`): only passes out of an airborne dive (`FUN_0016eab0`: channel 0 on record 71 or 72 with `height > 0.0`) preserve `wanted`; passes out of other jumps (such as a rebound jump) now update `wanted` to the model's pelvis word (`sp+0x234`), matching the PS2's landing root motion.
- Fixed four PS2 parity gaps in pre-step opponent distance, instant replay timing and camera cuts, restart formation snaps, and dead-ball pass sweeps (third demo match parity now reaches update 2300 — 55 updates past the PS2 sync span — with sync at 1280):
  - `dead_ball_barred_sweep` in `touch.rs` now skips `BallState::Pass` when `pass.from == i` so an inbound passer does not sweep his own newly-released pass while `game_phase` is still 6.
  - `World::nearest_opponent` (`FUN_00170dc0`) now reads from the pre-step pair-distance table (`FUN_0016e948`, `control.tables.places`), keeping restart flair selection independent of player update order.
  - `replay::INSTANT_DELAY` is now `53` (matching EE `mul.s(60.0, 0x3f666666)` chopping to `53.999996` at `0x32526c`), and `Replays::update` now draws attract-mode courtside camera placements on replay start, release slow-motion cut, and replay end (restoring `world.attract_positioned`).
  - `World::snap_formation` (`FUN_001704e0`) now resets channel 0 to stand row 65, clears `stand` and `barred`, and arms a one-update `snap_hold` (`actor+0x2b4`, `0x157a0c..0x157ad4`) that re-snaps position, heading, and channel 0 at the end of the actor's next update.
- Fixed three PS2 parity gaps in AI perimeter pauses, barred loose-ball entry, and dead-ball body deflections (third demo match parity now reaches update 2245 — 100% of the recorded PS2 sync span — with sync at 1280):
  - `CutMove::done` (`FUN_0010fb78`) now computes its `PerimPause` base duration via `ee_mul(60.0, 0x3ff33333)` (`113` updates instead of IEEE-754's `114`).
  - Ported `LooseBall::enter` (`FUN_0010e030`), seeding a 6-update wait (`trunc(ee_mul(60.0, 0x3dcccccd))`) when entering `LooseBall` while barred (`actor+0x1a8 != 0`).
  - Ported the phase-6/9 barred/cooldown body sweep (`0x15ba24..0x15ba74` and `0x15e444..0x15e498`) in `touch.rs` so a free ball during dead-ball restarts deflects off a barred actor's limbs (`FUN_00137ed8(0.15)`) instead of falling through him.
- Fixed four PS2 parity gaps in AI pre-step tables, pick stance/press ordering, and self-toss/trick completion (third demo match parity now reaches update 2126 with sync at 1280):
  - `ai::court::Ctx` `hoop_dist`, `hoop_angle`, and `angle_between` now read from the pre-step table (`control.tables.places`, matching `FUN_0016e930`, `FUN_0017dd30`, and `FUN_0017de28` filled by `FUN_0013fed0`), keeping `SetPick` spots and speed-level drops independent of update order.
  - Split `pick_stance` into pre-locomotion release (`0x15add8`) and post-locomotion hold (`0x15b7d4`), moved computer `pick_press` (`0x15b6c0`) to `LatePress::Pick` after locomotion, and avoided double-stepping `reaction_tick` on self-started picks.
  - `self_toss_launch` (callback 53, `FUN_001741a8`) now calls `release_bars` for teammates (`flight_updates`) and sets the self-tosser's own bar to `flight_updates - 1` (`0x174b7c`), preventing immediate self-catches and catching on the exact PS2 update.
  - `trick_tick` now updates `gait_channel` (`record = None`, `row = rec`, `blend_counter = 0`) when a trick finishes so callback 1 locomotion does not see a stale pre-trick backdown row.
- Fixed five PS2 parity gaps in court-edge locomotion, post-up defense, and stand script playback (third demo match parity now reaches update 1796 with sync at 1280):
  - Ported `FUN_0016fa68` (`locomotion_edge_deflect`) in gait selection so players crossing the `±25.0` / `±40.5` court boundaries while moving outward project their heading along the wall and clamp to the court when `on_court`.
  - `guard::holder_velocity` now includes a coasting dribble stand's velocity (`s.coast`), keeping the defender's guard gait in step while the holder coasts into a stand.
  - `backdown::post_slide` now runs through the holder's blend (reading the incoming clip) and uses the pair angle table (`FUN_0016f508`), and `contact::Counts::PostDefence` now counts post-defense clips (`0x18e`, `0x18f`, `0x2cc..=0x2cf`, matching `FUN_0016ebe8`).
  - `stand_steps` in `trick_disc.rs` now propagates `(record, frame)` across jumps, fixing `PlayOut`/`Loop` frame counts in `stand_tables.rs` for `into_backdown` (`to: 12, n: 24`), `defense_stand_postup_1` (`49`), `post_call_for_ball_2` (`46`), `bump_reaction` (`25/31`, `49`), and `0x443d2e` (`11`).
- A floor holder stripped by a swipe (`trick::STRIPPED`, `0x44ca8b`) now holds its blend counter and outgoing pose until the victim's own channel step (matching `World::react`), so the 39-update reel finishes on the exact PS2 update (third demo match parity now reaches update 1631 with sync at 1280).
- The ball handler's live dribble hand (`actor+0x25c`) through a gait blend now reads the incoming clip's start frame (`FUN_0014e060`, `0x14e2e8..0x14e4b4`) rather than the outgoing clip, so a handler blending into a left-hand dribble switches hands and chooses the matching left-hand stand clip on the next update.
- Player-to-player contact now treats a player coasting into a dribble stand (`s.coast != 0`, matching `actor+0x40`) as moving when deciding who takes the bump push, and backward jogs (`jogbackwards_1..3`, rows 18–20) now check callback 52's flag 2 (`0x43f0e8`) so they share phase only with other backward jogs instead of forward runs or walks (third demo match parity now reaches update 1447).
- A computer ball handler coasting into a dribble stand (`ae 0.25`) still counts as moving when checking juke eligibility (`FUN_00182878`, testing `actor+0x40 == 0`), keeping his juke decision in step with the PS2 (third demo match parity now reaches update 1413).
- A shooter's missed-shot face duration now lasts 3 seconds (`fps * 3`, matching `FUN_00141c38`'s delay-slot `addu` at `0x141cdc`) instead of 2 seconds, keeping his idle face draws in step with the PS2 (third demo match parity now reaches update 1410).
- A dribbling ball in flight between bounces now cancels the holder's current root height when not blending and uses the pre-turn facing for `actor+0xe0` as the PS2 does (`FUN_0014e060`), keeping the ball on the PS2's path through turns (third demo match parity now reaches update 1396).
- In attract mode, when the camera is on a courtside angle and a player gains the ball, the camera's cut to a new courtside angle now runs inside the update on the PS2's coin (`FUN_00302f00`, slot 24) rather than after it (third demo match parity now reaches update 1386).
- A player passing out of a rebound or block jump blends his pass animation and vertical root resync from the jump's clip instead of the walk underneath, so his mid-air height and landing match the PS2's (third demo match parity now reaches update 1345).

</details>

## v0.1.9-beta

New OpenGL fallback for older GPUs, true exclusive full-screen mode with
keyboard shortcuts, and another big jump in PS2 accuracy — the third demo
match now plays move for move with the PS2 through update 1338. Online,
everyone in a match needs this version (protocol 27).

- **OpenGL / GLES fallback renderer.** Older GPUs without full Vulkan
  support (such as Intel HD 4000 on Linux) can now run the game via OpenGL
  by launching with `WGPU_BACKEND=gl`, or automatically when no hardware
  Vulkan/DX12/Metal adapter is available.
- **True exclusive full-screen mode & hotkeys.** **Options → Adjust Screen
  (PC Settings) → Display** now cycles **Window / Borderless / Full Screen**
  (true exclusive full screen), saved across launches. Press **`Alt+Enter`**
  or **`F11`** anywhere in the game to toggle full screen, or launch with
  `--fullscreen`, `--borderless`, or `--windowed`.
- **Rebounds, jumps, and mid-air passes as on the PS2.** Rebound jumpers
  gather, take off, and show their jump frames on the PS2's timing; passing
  out of a rebound or block jump keeps the jump's motion and picks the pass
  from the body's shown facing; jump-shot landings play out before running
  off; and rim inner-edge bounces settle only at the PS2's shallow angle.
- **Animation, ball, and stride precision.** Root motion and knock-back
  drift use the PS2's exact rounding, looping animations slerp cleanly
  between last and first frames, facing angles use the PS2's arctangent,
  and dribbling walks start on the PS2's live-hand frame.
- **Computer play & defence.** Loose-ball scrambles track the nearest side
  each update, defenders box out toward the attacking rim, swipes blend and
  play from the shown pose, and receivers keep their steered stride pace.
- **Viewer tool:** `street-viewer` adds `--at <secs>` to pick the frame
  captured by `--screenshot`.

<details><summary>Every change in detail</summary>

- OpenGL/GLES fallback renderer via `bevy_render`'s `gles` feature and `FallbackRenderPlugin` (passes winit's display handle for EGL presentation and applies GL-safe compute/storage limits for older Mesa/Intel drivers; activates on `WGPU_BACKEND=gl` or automatically when no hardware primary adapter is found).
- PC Settings' Display option now cycles Window, Borderless, and Full Screen (exclusive `WindowMode::Fullscreen`), with backward-compatible save files, global `Alt+Enter` / `F11` hotkeys, and `--fullscreen` / `--borderless` / `--windowed` CLI flags.
- `street-viewer` accepts `--at <secs>` to set the screenshot capture time.
- A rebound jumper's first moments off the floor follow his animation as the PS2's do (his legs' push lifts him a little higher as he leaves the ground).
- A pass pressed out of a jump lines its animation up with the body the jump showed, as on the PS2 (it lined up with his stride underneath and kept his facing).
- A rebound jumper's body shows his jump's frame on the PS2's update (it ran a frame ahead), and a jumper who passes in the air chooses his throw from the body his jump showed, as on the PS2.
- A passer's choice of throw judges where his teammate is from the way his body faces as it is shown, as the PS2's does, rather than from his facing (they differ during turns and jumps, so he picked another pass).
- A player who passes out of a rebound or block jump in the air flies on from his jump as on the PS2: the pass starts from the jump's own motion (he stopped dead in the air for a moment), and the choice of pass reads where his jump is carrying him.
- As an animation comes round to its start (a run's stride, a stance's loop), the body turns from its last frame into its first the way the PS2 blends it (it mixed the two frames' raw values, so for a moment each loop a player's arms and legs sat a few centimetres off).
- A player's facing is read off his body with the PS2's own arctangent, as the game does when it lines a new animation up with the pose he shows.
- Three dribbling walks (the two-hand skip and hop and the under-the-knee) start from the frame the PS2 picks for the hand the ball is in (they always started as if it were in the left), so a dribbler setting off with the ball in his right hand no longer swings his facing round at the start.
- A player setting off into a run picks up his stride's pace from the moment he sets off, as on the PS2 (when he hit turbo a moment later his legs took the turbo pace, so a blend into a run after a pass started his legs a little ahead and moved him slightly off the PS2's line).
- Animations' root motion is decoded with the PS2's own rounding (each frame's step is added the way the PS2's vector unit adds it), and a player knocked off balance drifts with the PS2's rounding too: both had players creep a hair off the PS2's path, enough after a few hundred moments to tip a decision (a knocked player ended up a fraction of a centimetre out, and later aimed a run one notch off).
- When the ball comes off the rim too low to rebound, the computer's players go after it as on the PS2: they wait a moment before chasing it (they ran at it at once, two moments early), and a player who stood still sets off from the way he faces, not his last run.
- The computer reads who is nearest the ball in a scramble or rebound as the PS2 does, every moment by distance (it used the side that last held the ball), so the side away from the ball drops back to defend while the ball is loose, and those defenders keep at it until someone has the ball (they gave up at once).
- A blocker coming down from his leap keeps the facing he landed with while he plays the landing out, as on the PS2: only a player holding the ball turns to his stick then (he turned a few degrees, so his landing step went a little sideways).
- A player setting off out of a move's last frames steps his new stride's first frame at the pace the PS2 does, from the stride he set off on, even when another stride takes over on the next moment (his first step reused the pace from before his move, a frame too far).
- A player leaping for a rebound now gathers as on the PS2: his jump's animation carries him forward a step before he leaves the floor (he stood still, then took off from the wrong spot), his facing first matches the jump's first frame to the pose he showed and then turns to the ball, and a stance he was in ends at once (it moved him one more step).
- A shooter landing from his jump shot hands over to his walk an update later, as on the PS2: his shot's last step plays first, and his walk turns from the pose the shot left him in (he stopped dead for an update and set off facing a little off).
- A blocker comes down from his leap on the PS2's count, the time left from his rise and height when the landing starts (he finished his landing an update early, so a man beside him got bumped too far).
- A ball that clips the inside of the rim settles onto it only when it moves almost along the rim, as on the PS2 (the test measured the opposite angle, so a ball bouncing off the rim's inner edge could drop in where the PS2's rattles out; shots that should miss on the PS2 went in).
- A player who catches a pass out of a passout and passes straight on turns to the facing his catch left him, as on the PS2 (he kept turning toward where he faced before the catch, a few degrees too far).
- A blocker leaping at a shooter aims at the PS2's point beside him, toward the rim (his take-off went a degree off, so he flew a little wide).
- A shooter gathering on a planted foot keeps the step his shot's animation takes once its blend is done, as on the PS2 (the planted foot cancelled it, so he went up a few centimetres off and his shot left from the wrong spot).
- A receiver running to a pass in the air strides at the pace his stick and turbo ask for now while keeping the speed the pass gave him, as on the PS2 (his legs kept the turbo pace after he let go of turbo, so he drifted off his line).
- A defender boxing out turns to face the rim the ball is going to, as on the PS2 (he turned toward the other end of the court), and every move that turns a player to the rim measures it from the rim the side with the ball attacks, as the PS2's table does.
- A player who sets off from a stance that never finished blending in starts his run at the stride's own share of the step, as on the PS2: the game still names the walk under that stance, so his run doesn't snap his facing to the stance's pose first (he turned about 30 units too far and stopped facing off).
- After a jump shot a player plays out the end of his shot after he lands, as on the PS2: he settles through its last frames before he can run off, and without a push on the stick he plays the rest of it out (he ran off the moment he touched down). Online play needs this build on both sides (protocol 27).
- A catcher who sets off out of his standing catch blends into his walk from the catch's own pose, as on the PS2 (he blended from the stride underneath, so his body turned ahead of his facing and his next stance and shot faced a little off).
- When a shot goes up, the computer's defenders still guarding pick up the man in their own slot until the rebound plan takes over, as on the PS2 (they kept the matchups the defence had switched to).
- A patient computer shooter who was on the move waits a moment before his shot, as on the PS2 (he read his new behaviour's stopped stick and shot at once); and in the attract the camera's cut to a courtside view as a jump shot leaves the hand is decided inside the update on the PS2's coin, as on the PS2.
- A computer receiver running to a pass keeps the run the pass gave him, turbo and all, as on the PS2 (he slowed the moment his own play let go of turbo); once the ball is in the air his stride is chosen afresh each moment as on the PS2; and when he reaches his spot his standing catch starts at once without a new face, as on the PS2.
- A player's choice between walking, jogging and running follows the PS2's own thresholds for the stride he is on: they come from the first stride in the game's table that plays his current animation, so a receiver running on the inbounder's carrying stride slows to a jog toward a pass, as on the PS2 (he kept running).
- A swipe now plays as on the PS2 from its first frame: the defender blends into it from the pose he was showing (he used to blend from the stride he was about to take, his legs a step out), his body shows the swipe on the PS2's frame (it ran a frame ahead), and the stance he settles into after it blends from the swipe's last pose. The computer's defence also waits after a pass from the moment it leaves the passer's hands, as on the PS2 (it started waiting as he wound up, so a defender left his man to help a moment early).
- The held ball follows the PS2 through more of a dribble: where it eases toward the hands it keeps its place in the frame the player faces as the change begins, a dribble starting mid-bounce out of another move bounces at the height the PS2's does, and a swipe is chosen by the height of the swiper's body as it was shown (a defender crouching out of his stance took a different swipe).
- A ball handler who stops and passes in the same moment now turns, plants and passes as on the PS2: the stance his stop begins matches his facing to its first frame before the pass takes over (he turned a little less), the pass measures his planted foot and his body's facing from the pose he really showed, and the ball rises out of its bounce into his hands over the pass's blend instead of jumping straight there. A dribbler's ball eases into a change of stride from where it was, as on the PS2 (it skipped to the new stride's hand on the first frame of the change).

</details>

## v0.1.8-beta

Matches play even closer to the PS2's: the original's third demo match
now runs move for move with this build for over a thousand updates,
checked against the PS2 limb by limb. Online, everyone in a match needs
this version (an older copy is told so when it joins).

- **Players move with the PS2's own arithmetic.** Steps, turns, bumps,
  shot arcs and animation blends use the original's float rounding, its
  sine/cosine table, its slerp and its arc tangent, so players no longer
  drift from the original by tiny amounts that grew over a match.
  Knees, planted feet and limb lengths match the original's exactly.
- **Swipes as on the PS2.** A swipe tries for the ball on the update it
  is pressed, plays its last half step out, and breaks into a run or a
  stance from the swipe's pose the moment the stick says so.
- **Passes and catches.** A passer turns to his receiver at the PS2's
  pace, a receiver on his spot waits in the right stance, and a catch
  keeps the timing it started with. The Back 2 Papa off the board spins,
  flies and is caught back as on the PS2, and defenders try to pick it
  off at the PS2's moment.
- **Dribbling.** A ball handler keeps the ball in the hand he stood with
  as his run starts, keeps his stride when his own move switches hands,
  and crosses over when a defender closes in on his dribbling side.
- **Trick moves and fakes.** Moves are chosen with the PS2's random
  rolls, go round the defender on the PS2's side, and a faked-out
  defender stumbles from the pose he really showed. The crowd's gasp and
  the move's points come after its last footwork.
- **The computer's play.** Computer players read where a teammate is
  headed (his drive's point, his queue of moves), keep clear of a drive's
  path, pause on the wing for the PS2's time, keep their plan while a
  pass flies to them, press inbounds and run fast breaks as on the PS2.
- **Jumps and landings.** The tip-off jump animates and aims as on the
  PS2 (the jumpers face the centre at the original's angle), block jumps
  turn toward their jump and back, and a landing plays out before the
  next run.
- **Smaller fixes:**
  - Online, after a game REMATCH is the first and lit choice.
  - Defenders shuffle on the PS2's foot, guard on its angle table, and
    get up from a reaction straight into their guarding shuffle.
  - A player's turn at the end of a dunk, shot or move eases round at the
    PS2's speed instead of snapping.

<details><summary>Every change in detail</summary>

- A swiper who leaves the stick alone after his reach settles into his stance on the next update, as on the PS2 (he played the rest of the swipe out first).
- Computer teammates read a driving ball handler as headed where his drive is taking him, as on the PS2 (they read where he stood), so a cutter heading for the post keeps clear of the drive's path and takes the deep post spot when the PS2's does.
- A computer player waiting for a pass keeps the plan he made as the pass left (where to step once he has the ball), as on the PS2; he used to remake it every other moment of the flight, so he set off from where he caught it rather than from where he stood.
- A catch by a player who moves before the passer in the game's order carries on as on the PS2 after the ball reaches his hands: the rest of his catch animation and the steps it takes him keep the timing they started with (they ran as if the catch had begun a moment earlier).
- A passer who plants his feet to pass out of a walk turns toward his receiver at the PS2's pace (he turned at nearly twice that pace, his turn applied twice an update).
- A pass to a teammate already standing on his spot works out his stance in the passer's move, as on the PS2, and he waits on it without picking another (he picked his stance a moment later, on his own, which shifted the game's random rolls).
- A ball handler setting off from a standstill keeps the ball in the hand he stood with until his stride has blended in, as on the PS2, so his run starts on the right hand's or left hand's version as the PS2's does (he could start on the other one).
- A dribbler whose own move passes the ball to his other hand keeps walking in the same stride, as on the PS2 (he used to blend into the other hand's version of his walk on the spot, losing his step's sideways sway); and after a swipe the defender's guarding stance reads his recent facings as on the PS2.
- A swipe now finishes as on the PS2: after the reach the swiper plays the rest of his swipe at half speed, and from the next update a push on the stick breaks straight into a run at full pace from the swipe's pose (the swipe used to stop dead a frame early and lose its last half step); a computer defender starts steering again as his reach ends, and his head turns at the same moment.
- Computer players off the ball read where a teammate is headed as on the PS2: from his whole queue of moves, so a man pausing before a cut counts as already going where the cut takes him (only a move under way counted); and a computer player's pause on the wing lasts the PS2's length (its random length was drawn from one frame too wide a range).
- A swipe at the ball now comes as on the PS2: the swiper's hand tries for the ball on the very update he presses, once his run has moved him (it tried on the next update), and he keeps his stride through the swipe instead of picking a new one.
- A ball handler's crossover hands back to his run as on the PS2: the end of the move picks his run afresh and blends into it (he used to carry straight on in his old stride, and took an extra step on that update); and defenders judge who is nearest the basket from where everyone stood as the update began, as on the PS2.
- When the computer starts a play that sends the ball handler somewhere and a teammate on a cut, the cutter now keeps clear of where the handler is going, as on the PS2 (he kept clear of where the handler stood); and a player's running stride after a stand or a move picks up at the PS2's pace (a stand used to reset it).
- A defender shuffling forward or back leads with the PS2's foot (he shuffled on the other side's animation), and out of a reaction straight into a new shuffle or run his first stride is the PS2's length (it was the last one's from before the reaction).
- After a Back 2 Papa the game plays on as on the PS2: the defenders guarding the thrower keep their pace while the ball is in the air (they used to treat it as a pass to him and sprint), a defender getting up from a reaction drops straight into his guarding shuffle, and the thrower settles into his dribble the moment his move ends.
- A Back 2 Papa's thrower now shows his spin's animation all the way to his catch, as on the PS2 (from the toss his arms and legs jumped to the catch's pose straight away), so the players around him meet his body where the PS2 has it.
- A Back 2 Papa's flight is timed as on the PS2: defenders try to pick it off only near the end of its whole flight (they used to try near the end of its first leg off the board), the thrower takes it back on his own update at the flight's end as on the PS2, and while it flies and as he lands with it his team's plays treat him as catching rather than passing, so the computer's alley-oop call comes on the PS2's update.
- More turns and footwork as on the PS2: a Back 2 Papa's thrower turns toward the backboard as he throws; a defender who turns to look behind him at a pass off the board turns in the PS2's steps and starts moving on the PS2's update (he used to swing round twice as fast and set off a step early); and a runner changing from one run into a walk while his first change is still blending starts the walk's stride where the PS2 does.
- A Back 2 Papa off the backboard plays as on the PS2: the ball handler's spin carries him across the floor as its animation does (he used to stand rooted while it played), he catches it back on the animation's own timing, his face and the pass's random draws come in the PS2's order, and the receiver of an ordinary pass picks his run's footwork when the pass starts, as on the PS2.
- A computer ball handler crosses the ball over to his other hand when a defender closes in on his dribbling side as he runs, as on the PS2 (it never did); the third attract match's ball handler now crosses over just after his fakeout, as the original does.
- The crowd's gasp at a fakeout and a trick move's points come after the move's last footwork, as on the PS2 (they came first, so the move's next random draws were off).
- The computer reads how open a player is from where everyone stood as the update began, as the PS2's distance table holds it, and its team plans see this update's places rather than the last one's; a computer ball handler throws his Back 2 Papa trick pass on the update the PS2 does, and after his stand for that update, as on the PS2.
- A player coming out of a trick move picks his run afresh on the move's last update, as on the PS2 (he carried on with the run he had before the move, and his footwork's random draws came an update late).
- The computer ranks the players around each man by where they stood as the update began, as the PS2's distance table does (it used where the earlier players had already moved to), so a runner weighs the defenders in his path in the PS2's order and bends round them the same way.
- A player knocked or faked into a stumble now blends into it from the pose he was actually showing (a walk still blending in from a stand, say) rather than from the clip under it, and shows that pose on the update the stumble begins, as on the PS2; the third attract match's faked-out defender now moves limb for limb with the original.
- A defender faked out by a trick move is bumped with the pose he held when the fake landed, as on the PS2 (his new stumble's pose was used a frame early, so the ball handler slid off him a step short), and a ball handler keeps wanting to face the way his move points through the whole move.
- A player still sliding into a trick move takes his share of a bump as on the PS2 (the defender used to be pushed away instead), and a computer defender coming to a stand keeps his last step when he already wants to face his man, as the PS2 checks it (he turned in place a step early).
- A ball handler's trick move is chosen as on the PS2: the press is read after his footwork for that update (so the move gets the PS2's random roll), the side of the defender it goes round is worked out with the PS2's angles (one case was the wrong way round), and as the move starts he snaps to face the way its first frame does before turning, as on the PS2.
- The computer's defence and fast break follow the PS2 after an inbound: defenders press an inbound pass from deep the way the PS2 does (a second, closer reach for the ball while the shot clock is fresh), the fast-break outlet pass waits as long as on the PS2 (its wait used 15 where the PS2 uses 14), and the break and pull-up plays hold off while a shot is asked for, as on the PS2.
- A passer still on his pass animation keeps turning toward whoever the next pass is going to, as on the PS2, and a player coming out of a pass row starts his run from that animation (it used to start from the walk underneath, so his first strides and turn were off).
- A guard faces the ball handler on the PS2's own angle table (he was one step off before).
- Inbound passes play out as on the PS2: the receiver waiting on his spot settles into his ready stance and stops fidgeting, the passer keeps turning to face him through the windup, and the catch the receiver goes for is drawn as the PS2 draws it; a player getting up from a knock-down runs off at the right speed (he used to lurch a step), and a standing player's sway no longer stalls for a moment at the end of each loop.
- A blocker jumping at a dunker aims his hand from where his body really is at take-off, as on the PS2 (he jumped a little off line), and a player knocked down by a dunk now turns toward the way the PS2 sends him and hops that way, instead of snapping round at once.
- Players move with the PS2's own float rounding and in its order: an animation's own step (its root) comes first, rounded as the PS2's main processor rounds, then the update's velocity, rounded as its vector unit rounds, and a bump between two players is worked out with the PS2's arithmetic too. Players who run or stand side by side no longer drift apart from the original by a few millionths an update.
- The way toward the rim (a dunker's aim, the rim-facing turns, the post-up's tests) is the PS2's own angle, worked out from the rim with its arc tangent and rounding, so a dunk takes off along the original's line (one was a step off and drifted the dunker, and everyone he bumped, away from the PS2).
- Running players move by the PS2's own per-update speed and direction values and its float rounding, and a computer player bends round someone just ahead of him by the PS2's amount (one row of the steering table held wrong values), so fast breaks follow the original's paths.
- Knee (hinge) animations decode with the PS2's own arithmetic and are interpolated, normalised and turned as the PS2 does (on a whole frame the PS2 leaves them unnormalised, slightly shortening the leg), so knees and planted feet match the original: a passer's pivot no longer drifts through his windup.
- Animation blends now use the PS2's own slerp (with its own sine and arcsine series) instead of a normalised mix, so a player's limbs and his planted foot follow the original through every blend (a turnaround's hips used to differ by up to 0.2 degrees mid-blend).
- A player's model turns as on the PS2, by his facing rounded down to an even step, and his feet swing with it; the game's sine/cosine table now holds the original's exact values (it used computed ones), which also nudges the computer's court spots and steering onto the PS2's.
- Players face the centre at tip-off with the PS2's own facing angle, animation clocks advance with the PS2's float rounding, and each player's first step after the match intro takes the pace the intro left him (as on the PS2).
- A computer player who passes while walking now stops into a stand for that update and blends his pass from it, and turns around his planted foot as he turns, as on the PS2 (his feet used to slide a step through the start of the pass).
- Animations with knee (hinge) tracks now keep the original's stored rotation values instead of rescaling them, so limbs have the original's exact lengths: the tip-off jumpers now aim for the ball with the PS2's hand to within 0.0001 and match its jump exactly.
- Two players bump only when they stand within reach where they are after the update's moves, as on the PS2 (the knocked player after a dunk no longer gets pushed).
- Online: after a game, REMATCH is the first and lit choice, as after a Pick Up game.
- The tip-off jump animates as on the PS2: it blends in from the stance, runs on time, and keeps moving down to the landing (it used to lag a frame and freeze after the tip).
- After a dunk the dunker's run starts in step with the PS2's, and a player who stops for an update while blending out of a catch keeps his arms as on the PS2.
- A run that starts out of a short stop takes its first step at the PS2's pace, so legs stay in step with the original. Online play needs this build on both sides (protocol 26).
- A block jump turns the jumper toward his jump as it starts, then back to the ball, as on the PS2 (his body used to swing round too slowly through the first frames).
- At the end of a dunk, shot, move or reaction a player turns toward where his body faces at the PS2's turning speed instead of snapping round, and a stand he starts right then plays at once.
- After landing from a block jump a player finishes the landing animation and runs off from it as on the PS2 (he used to snap back into his old stride one frame early).
- Shot arcs use the PS2's own trigonometry (its tangent, arcsine and arctangent approximations and rounding) instead of the PC's math library.

</details>

## v0.1.7-beta

Online hosting works again, and matches play even closer to the PS2's,
checked update by update against the original. Online, everyone in a
match needs this version (an older copy is told so when it joins).

- **Online hosting fixed.** In v0.1.6-beta a host was sent straight back
  to the menu ("This roster breaks the online rules ... gait profile"):
  the game set each side's three in the PS2's order when it built the
  match, but sent them online in the order picked, so its own roster
  check refused the match. The match now goes online in the order it was
  built, and joiners load it as sent. Join by code, a laggy connection
  and a three-person lobby were all played through.
- **Finding Online.** It's on the Main Menu's Select button; with the
  keyboard the legend now reads "Online (P)", since the keyboard's Select
  is P.
- **Pasting join codes.** Ctrl+V pastes a code (or an address) into Join
  With Code, and the host's Ctrl+C copies its join code to send to
  friends.
- **Jumps as on the PS2.** Block and rebound jumps take off, fly and land
  like the original's: the crouch starts on the PS2's frame, the jumper
  moves with his animation until he leaves the floor, the backboard lets
  go as he comes down, and he plays his landing out (turning with the
  stick) before he can run again. A dunk plays its landing out in full,
  and a dunker meets a blocker in the air at the PS2's moment, so the
  same man wins.
- **Knockdowns as on the PS2.** A player knocked over falls, slides and
  is thrown up and over like the original's, held back by whoever he
  hits, gets up one of the PS2's two ways and walks off on the same
  moment. The two jump-ball jumpers share their bump instead of one
  drifting off.
- **Catches and passes on the run.** A receiver catching on the run keeps
  running underneath the catch (legs on the run, arms and head on the
  catch, the ball in those hands), and a pass thrown on the run plays
  over the run; both ease back into the run over five frames. A running
  pass carries the passer on at the PS2's speed and direction, and a
  pass just before landing uses the ground animations.
- **Footwork closer to the original's.** Players blend into each new
  animation from the exact pose they show, start each walk, run and
  dribble on the PS2's frame, sway with their walk, pivot on a planted
  foot a moment later as on the PS2, and break out of a move, a restart
  stand or a trick into a run in step with their feet. Limbs between two
  animation frames now sit where the PS2 puts them.
- **The ball in the hands.** The ball sits in the holder's hands as on the
  PS2 while he stands, catches and starts a walk; the advanced dunk's toss
  is drawn and leaves the hand it shows.
- **Animations picked as on the PS2.** Mid-air passes and the running
  alley-oop pass use the receiver's side, five lay-ups and dunks leap to
  the ball hand's side, the spinning jump shot turns the PS2's way, and
  moves started in the air stay up as long as the original's.
- **The computer's play.** Computer players run in exactly the direction
  their AI picks, stop as they wind up a pass, catch and wait the PS2's
  extra update before dribbling, try trick steals on the original's
  updates, run to passes on the PS2's lines and timing, guard the rim at
  the PS2's point, and pick their stride before a shot on the move.
- **Smaller fixes:**
  - After a basket, a player still landing waits for it before walking
    to his restart spot, and a defender stopping right beside the holder
    shows off his flair move on the PS2's moment.
  - A blocker jumping at a dunker reads the ball where the dunker holds
    it, so he swings the same arm.
  - The tip-off's and restarts' passes go to where the receiver stands.
  - The match intro's dunk goes to the right player again.
  - The crowd's gasp after a hard fall is part of the game, so the
    random rolls after it stay the PS2's.
  - A player's idle face after a jump comes back on the PS2's moment.

## v0.1.6-beta

Matches now play much closer to the PS2's, checked update by update
against the original running in an emulator. This release also brings
PlayStation controller support, Xbox button prompts and an Unlock
Everything option. Online, everyone in a match needs this version.

- **PlayStation controllers on Windows.** DualSense, DualSense Edge and
  DualShock 4 pads now connect even when Windows' own controller layer
  doesn't pass them to the game. They're read straight from the pad over
  USB or Bluetooth, with PlayStation button names, and vibration over
  USB.
- **Xbox button prompts** (issue #3). Every button picture in the menus,
  the pause screen, Help and Street School shows A, B, X, Y, LB/RB/LT/RT
  and View/Menu when an Xbox-style pad is in use, including Steam Input
  and the Steam Deck. PC Settings has a new Button Prompts row: Auto,
  PlayStation or Xbox.
- **Unlock Everything** (issue #3). A PC Settings row that gives you
  every reward card at once (legends, courts, jerseys, codes and tips).
  Press it twice to confirm. The original's unlock codes still work too.
- **Players and courts look like the PS2's.** The players get the
  original's gloss from each court's own highlight maps, so shoulders and
  arms catch the light as they should; the ball too. The picture keeps
  the PS2's exact colours, with no extra tone curve or dither, so
  shadows, fences, nets and the crowd are as dark or light as the
  original's (shadows were too light).
- **The opening tip plays as on the PS2.** Each side's three take their
  original places (the tallest centre jumps, the best ball handler takes
  the third spot; some teams had two players swapped, with each other's
  sizes and ratings). The players stand in their own poses at their
  spots, the jumpers move exactly as the original's from run-up to
  landing, the tip lands in the same update, and everyone starts
  reacting the moment it's caught.
- **Players turn as on the PS2** when a new animation starts: settling
  into a stance or starting to walk, they take the new clip's facing at
  once and pivot on the planted foot, instead of turning slowly the
  short way round.
- **The shot clock runs at the PS2's speed:** its 24 seconds tick down
  in 16 real seconds, one and a half times as fast as before.
- **Advanced dunks play as on the PS2:** from 8.5 or more out with four
  turbo bars, the dunker tosses the ball off the backboard, leaps for it,
  catches it in the air and slams it. (Before, an ordinary dunk played
  in its place.) The commentator now calls it a dunk.
- **Movement closer to the original's:**
  - A player who passes or switches to a lay-up in mid-air loses half his
    speed, so he lands where the original's does.
  - A dribbler who stops slides into his stance, and after a long run
    plays one of the three dribble-stop animations.
  - A running pass picks up the passer's stride.
  - An alley-oop leaper turns toward the rim twice as fast as before.
  - A tall player's dive was about 7% too fast.
  - A lob nobody caught slows down at the end of its flight.
  - A standing catch that plays its clip out holds for the right length.
- **The computer's choices follow the original's.** The camera's cuts,
  the crowd's reactions, the court's effects (steam, litter, breath, the
  hoop's fire, gamebreaker sparks), the match intros and the "21 on the
  clock" call now take their random numbers from the game's own at the
  PS2's moments, and the six players update in the original's order. So
  a match's random choices stay in step with the original's for much
  longer.
- **Fixes:**
  - Online matches no longer stop with an "invalid state" fault when a
    Level 2 gamebreaker ends in a dunk.
  - Level 2 gamebreaker replays end on the original's frame, and play
    the PS2's extra sound cue at the shot, the take-off and a high pass.
  - The match intros' ball follows the scripts again (in the players'
    hands, passed and shot) instead of sitting at centre court.
  - The court camera no longer bobs following a loose ball bouncing.
  - Street School's games have no spectators, as on the PS2.
  - After a pass goes loose, players watching it keep looking at the
    intended receiver.
  - Computer players read a pump-faked dribble as the PS2's do.

## v0.1.5-beta

Online play had a big pass this release. Everyone in a match needs this
version.

- **Steady online feel, like other sports games.** The input delay now
  covers your ping, so the other players' moves arrive before the game
  needs them and they almost never slide or jump. If a packet is late,
  the game corrects quietly instead of freezing. The delay comes from your
  real ping and keeps adjusting during the match: about 67 ms on a 40 ms
  connection, 117 ms at 115 ms. To trade steadiness for quicker presses,
  start the game with `--responsive`.
- **No more yo-yo ball.** Lag spikes no longer pull your own moves back:
  the host waits a moment for late controls instead of guessing them, and
  runs its server on its own thread so a busy host PC doesn't delay
  anyone. When a guess about another player turns out wrong, they glide
  back into place instead of snapping. In tests over a 115 ms connection
  with regular lag spikes, players jumped to new spots about twice in 90
  seconds, down from more than once a second.
- **Less stutter online:** about one hitch every 4 seconds on that same
  connection, down from about one a second.
- **Fixed: the other player's moves were often silent online.** Their
  shots, passes, jukes and dunks now play their sounds and effects, once
  each.
- **A player who drops is taken over by the computer** after a second,
  instead of running in the last direction they held. If they come back,
  they take over again. When the host's game closes, everyone is told
  within 5 seconds instead of after a 10-second freeze.
- **Host without playing.** Turn on Watch Only on the Online page, then
  host: your game runs and shows the match, and the people who join play
  it on equal terms, with nobody getting the host's ping advantage.
- **Online matches open with their intros,** as matches played alone do.
  Everyone sees them at the same time, and anyone pressing Cross skips
  them for everyone.
- **Fixed: a buzz under the match's sounds** (reported on GitHub). Sound
  volumes changed in steps many times a second instead of sliding, as the
  original's sound driver slides them, and looping sounds clicked at each
  pass of their loop. Both now play as the original does.
- **Music and movies at the original's levels,** measured from the
  original's own output. The menu songs had been about 5.5 dB too loud,
  so sounds on top of them clipped. The volume sliders now work like the
  original's (half the slider is half the volume).
- **Songs, movies and sounds are converted to 48 kHz the way the
  original's sound driver does it,** so the top end sounds like the
  console. (The crunchy hi-hats in "Chief Rocka" are in the record
  itself.)
- **The launcher:** the MyBaller arena turns behind it as you move the
  mouse, it has buttons for myballer.online and the Discord, and it shows
  its release's version (it read v0.1.0 in every release).

## v0.1.4-beta

- **Fixed: controllers on Choose Players in the league challenge and Be A
  Legend.** Entering the mode with a controller left only the keyboard
  able to pick players; the controller that entered the mode now picks.
- **The ball spins:** shots, passes and loose balls turn in the air, and
  the ball rolls on the floor through the moves that carry it there, as
  in the original (it used to hang unturned).
- **Rucker Classic song:** once you own the court, switching its song
  off in Trax plays the next song instead, as in the original.
- **Replays after a rim hang** film from the baseline, as in the
  original.
- **Passes to a player in the air or posting up** are aimed where the
  original aims them.
- **Box-outs** hold the boxed player where the original's animation puts
  him.
- **Per-player dunks:** a legend's turbo-combo dunk is his own signature
  dunk and a created player's are the ones he equipped, as in the
  original (everyone used to dunk the same set).
- **Open shots:** a defender on the floor or in his counter stance no
  longer counts as guarding the shooter, so the shot keeps its open-shot
  bonus, as in the original.
- **Per-player jump shots:** women shoot their own set shots, one legend
  his own jumper, the legends with signature hooks throw them off a side
  fade, and created players' turbo shots play the shots they equipped,
  as in the original (everyone used to shoot the same men's set).
- **Passout pop-ups** show the points the passout scored, as in the
  original: 5,000 off a defender's head, 3,000 off the board, less when
  repeated (they always read 3,000).
- **The swing sound** plays when a blocker's hands first miss the ball
  and when a swipe knocks it loose, as in the original, not at every
  block jump's take-off.
- **The pick call:** when the computer sets a pick and closes on the
  defender, a player on the attacking team calls it out, as in the
  original.
- **Street School narration:** the School's narrator introduces each
  lesson, reads the tutorial pages and reacts to each pass or fail, as in
  the original. The School had no voice-over before.
- **Missing dunk calls:** four sets of the commentator's dunk calls and one
  special introduction never played (their lines were read from the wrong
  place in the disc's files). They play now.
- **Score calls:** the commentator's score updates now play for every
  margin between the teams; all but six of them were silent.
- **Gamebreaker sounds:** a Level 2 gamebreaker opens with its own
  transition instead of the Level 1 loop, and a gamebreaker's basket gets
  the crowd's roar, as in the original.
- **Litter on the courts** (leaves and trash) moves the way the original's
  does: leaves lie still, then a gust lifts them and they tumble back down;
  trash rolls along with the wind; pieces blown away come back in out of
  the camera's sight.
- **Steam on the Philly court** rises and fades the way the original's
  does, and leans with the court's wind; one vent's steam no longer shoots
  sideways ten times too fast.
- **Breath on the Foster court** comes out the way the original's does:
  every two to five seconds each player breathes out a small cloud from
  his mouth that follows his head, then drifts off on the wind.
- **The rim's fireworks** go off on the basket that wins the game (or any
  basket with Explosive Rims), as in the original: a burst of blue and
  grey sparks that bounce off the floor and backboard, with a moment of
  flames. Before, a steady fire burned after every gamebreaker basket.

## v0.1.3-beta

- **Controllers in matches (issue #1):** playing alone, every controller
  now drives your player in a match, as in the menus. Before, a match
  listened only to the controller that confirmed the setup screens, so an
  Xbox pad did nothing if the keyboard had been used there (or the pad
  reconnected). With several people each keeps their own controller; a
  pad that reconnects takes its seat back.
- **Choose Sides:** the controller that started the game takes the first
  slot (1P), as in the original. An Xbox pad used alone no longer shows up
  in the player 2 slot behind the keyboard.
- **Song changes:** after four minutes of a song the music moves on as a
  restart's inbounder starts his walk, as in the original, not at any
  catch in the middle of play.
- **Ball and rim sounds match the original:** the ball off the backboard,
  rim, floor and through the net now sounds by how hard it hits; a dunker
  grabbing and letting go of the rim, a dribble's bounce and a slam's shake
  have their own sounds; every catch, steal, rebound and pickup plays the
  take sound, a ball knocked loose its knock, and a player's head into
  the backboard its thud. Gone: the clank the rewrite played on every
  miss and the wrong "swish" on made jumpers.
- **Hanging on the rim:** a dunker's hands turn to grip the rim, and
  follow it as it gives, as in the original.
- **Dunk and passout sounds:** dunks no longer play a passout's sound, the
  commentator's passout lines or an extra crowd cheer; an off-the-heezay
  pass bouncing off the board or a defender's head now plays them, as in
  the original. The dunk's crowd roar now scales with the dunk's finish,
  and the game-winning basket plays the win or loss sting.
- **Trick sounds on time:** a trick's whoosh, the signature players' own
  trick sounds and the music sting for the biggest tricks now play as the
  move starts, not when it ends.
- **Trick and dunk pop-ups:** a dunk no longer pops up the last trick's
  name as it leaves the hands. A trick's name shows in crowns only when it
  faked a defender out, and only those tricks get the crowd's gasp, the
  commentator and the player's taunt, as in the original.
- **Passout names:** the pop-up comes when the passout is caught, not when
  it's thrown, and uses all four of the original's names: Back 2 Papa,
  Back at Ya (to a teammate off the board), Off the Heezay and Downtown
  Rebound (an alley-oop off the board).
- **Busted rim:** a game-winning dunk or alley-oop now shows the
  original's "Busted Rim" pop-up, and the profile keeps count of busted
  rims as the original does (it isn't shown on screen there either).
- **Advanced alley-oops** are named by the finisher's dunk in the pop-up,
  as in the original.
- **Replays:** the rim's give plays smoothly in slow motion.
- **Alley-oop music:** the music stays down from the lob to the slam
  instead of coming back at the catch.

## v0.1.2-beta

- **Ultrawide screens (21:9, 32:9):** the court widens to fill the screen
  instead of the picture stretching; the menus and the in-game scoreboard
  keep their shape in the middle. Ordinary and maximized windows fill the
  window as before.
- **Smooth Motion:** on 120 and 144 Hz screens the court is drawn between
  the game's 60 updates a second. Gameplay, online play and replays are
  unchanged. On by default; Options → Adjust Screen → Smooth Motion.
- **Big dunks drop the music:** as in the original, a power dunk or an
  alley-oop pass silences the music from the take-off until the slam.
- **Sounds now match the original:** the "no turbo" buzz, the pass sound,
  the dunk and alley-oop take-off sounds, the block sweetener and the
  signature players' own sounds; jump shots no longer grunt, and blocks and
  steals lost sounds the original doesn't play.
- **PC Settings:** the project notice no longer overlaps the last row.
- README: a "Made for PC" section and Vj on X/Twitter (@UnLuckvj).

## v0.1.1-beta

- **Online:** the host's join code now shows in the lobby (it was hidden),
  with a note when the router can't open the game and the address on your
  own network.

## v0.1.0-beta

- First public beta: the one-file Windows download, the launcher, and the
  getting-started guide.
