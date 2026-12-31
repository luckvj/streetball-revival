//! The boot's own loading screen (`FUN_002f57f8`) and the memory card's
//! check after it (`FUN_0029dc18`), before the boot's movies (the first
//! title's transition, [`crate::transition`]).
//!
//! While the boot loads, the game's own frame is held back (`DAT_00403af4`
//! set, `FUN_003129c8` drawing nothing) and a callback run as the loads go
//! (`FUN_002f4d00`) draws `xldscrn.bin` (`xldfrscn.bin` on a console set to
//! French, `FUN_00342088`), a 320x240 picture over the PS2's whole 640x448
//! frame (`FUN_002f57f8`: 640 by 448 about the frame's middle), and over it
//! the bar: a gold widget (`FUN_002332d0`, 0xfffdb813) 7 high at (226, 380)
//! of the frame, (226, 396) in the layouts' space, whose width grows 0.14 a
//! call (`DAT_004005d0`) up to 0.95 of 146 (`DAT_004005cc`) and is the whole
//! 146 once the front end's packages are in (`DAT_004005d4`, set by
//! `FUN_0029dca8` between its last two loads). `FUN_002f4f80` ends it, and
//! the boot's screen (class 4) makes the card widget and loads every
//! section (`+0x174` with 0x7f): Checking, then the card's state.
//!
//! The rewrite has nothing to load there, so it shows the picture and the
//! bar as the original's boot shows them, measured on three boots of the
//! project's PCSX2 runtime (PINE on 0x403af4, the bar's width at 0x4d81c0
//! and 0x4005d4 against the 100 Hz timer 0x4b32e4, PrintWindow frames each
//! 0.1 s): the picture shows 0.47 s after the flag is set, the bar stays
//! empty for 2.44 s, grows to 1.12 in two calls, stands while the IOP's
//! modules load (`FUN_002f5578`; its own 35 more is lost, the bar widget
//! being made anew each call), grows at 8.17 a second (0.14 a call, 58
//! calls a second) to 69.58, and is whole 12.57 s in; the picture stands
//! until the card's first dialog, 13.62 s in (13.53 to 13.68). The flag is
//! set at 103 or 104 hundredths and cleared at 1484 to 1492 on every boot.
//! No press is taken: the boot takes none while it loads.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
    Screen,
    card::{self, Holds},
    look::{self, Piece},
    menu::MenuInput,
    setup::Disc,
};

/// The picture's file (the US disc's; `xldfrscn.bin` for French).
pub const PICTURE: &str = "/xldscrn.bin";
/// The picture's part of its texture: 320x240 from the top left.
const SHOWN: Vec2 = Vec2::new(320.0, 240.0);
/// Where it stands: the PS2's whole frame, the layouts' rows 16..464.
pub const PICTURE_AT: Rect = Rect {
    min: Vec2::new(0.0, 16.0),
    max: Vec2::new(640.0, 464.0),
};
/// The bar's left and top in the layouts' space, its height and colour.
pub const BAR_AT: Vec2 = Vec2::new(226.0, 396.0);
pub const BAR_HEIGHT: f32 = 7.0;
pub const BAR_COLOUR: [u8; 3] = [0xfd, 0xb8, 0x13];
/// The bar's whole width (`DAT_004005cc`).
pub const BAR_WIDTH: f32 = 146.0;
/// How long the picture stands before the card's check (seconds).
pub const PICTURE_SECONDS: f64 = 13.62;
/// The boot's screen (`FUN_0029dc18`'s, the factory's class 4).
pub const BOOT_CLASS: u16 = 0x04;

/// The bar's measured width at hundredths of a second since the picture
/// showed; it holds the last.
const FILL: [(f64, f32); 6] = [
    (0.0, 0.0),
    (244.0, 0.0),
    (251.0, 1.12),
    (416.0, 1.12),
    (1254.0, 69.58),
    (1257.0, BAR_WIDTH),
];

/// The bar's width `t` seconds after the picture showed, as the original's
/// boot fills it.
pub fn bar_width(t: f64) -> f32 {
    let h = t * 100.0;
    let mut last = FILL[0];
    for &(at, w) in &FILL {
        if h < at {
            let (a0, w0) = last;
            if at <= a0 {
                return w;
            }
            let k = ((h - a0) / (at - a0)) as f32;
            // The jump to the whole width is one call, not a slope.
            if w == BAR_WIDTH {
                return w0;
            }
            return w0 + (w - w0) * k;
        }
        last = (at, w);
    }
    last.1
}

/// The boot screen's state.
#[derive(Resource, Default)]
pub struct Boot {
    picture: Option<Handle<Image>>,
    since: f64,
    /// The card's check has begun.
    checked: bool,
    /// The file's state as the boot found it (it was read at the start).
    holds: Option<Holds>,
}

pub struct BootPlugin;

impl Plugin for BootPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Boot>()
            .add_systems(OnEnter(Screen::Boot), start)
            .add_systems(Update, (run, draw).chain().run_if(in_state(Screen::Boot)));
    }
}

/// The picture, read from the disc (or the HD pack's for it).
fn picture(disc: &mut Disc, images: &mut Assets<Image>) -> Option<Handle<Image>> {
    let sheet = street_assets::fe::sheet(&mut disc.iso, PICTURE).ok()?;
    let t = sheet.textures.first()?;
    let t = street_render::hires::swap(t);
    if t.width == 0 || t.height == 0 {
        return None;
    }
    let src_row = (t.width as usize).checked_mul(4)?;
    let src_len = src_row.checked_mul(t.height as usize)?;
    if t.rgba.len() < src_len {
        return None;
    }
    // The part that shows, at the pack's scale.
    let scale = t.width as f32 / 512.0;
    let out_w = ((SHOWN.x * scale) as u32).min(t.width);
    let out_h = ((SHOWN.y * scale) as u32).min(t.height);
    if out_w == 0 || out_h == 0 {
        return None;
    }
    let out_row = (out_w as usize).checked_mul(4)?;
    let out_len = out_row.checked_mul(out_h as usize)?;
    let mut rgba = Vec::with_capacity(out_len);
    for y in 0..out_h {
        let row = (y as usize).checked_mul(src_row)?;
        let line = t.rgba.get(row..row.checked_add(out_row)?)?;
        for px in line.as_chunks::<4>().0 {
            // Drawn opaque over the cleared frame.
            rgba.extend_from_slice(&[px[0], px[1], px[2], 0xff]);
        }
    }
    Some(images.add(Image::new(
        Extent3d {
            width: out_w,
            height: out_h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )))
}

fn start(
    mut commands: Commands,
    mut boot: ResMut<Boot>,
    mut disc: ResMut<Disc>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time<Real>>,
    save: Res<crate::story::Save>,
) {
    // The boot's frame is black under its picture and the card's dialogs.
    commands.spawn((
        Camera2d,
        Camera {
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        DespawnOnExit(Screen::Boot),
    ));
    *boot = Boot {
        picture: picture(&mut disc, &mut images),
        since: time.elapsed_secs_f64(),
        checked: false,
        holds: Some(Holds::of(&save.path)),
    };
}

/// Re-reads `save.path` for the boot card check (including Retry after a
/// failed load), updating `boot.holds` and reloading `save.story`. When `sync`
/// supplies the disc's `(cards, players, base_teams, moves)`, the loaded story
/// is sanitized, updated with `trophy_rewards()`, and repaired for card unlocks
/// before replacing `save.story`. Without `sync`, an already-loaded
/// `Holds::Data` story is preserved so a pre-sanitized story is never replaced
/// with an unsanitized copy.
fn read_boot_save_with(
    save: &mut crate::story::Save,
    boot: &mut Boot,
    sync: Option<(&[street_assets::db::Card], usize, usize, usize)>,
) -> bool {
    match std::fs::read(&save.path) {
        Ok(bytes) => match street_sim::story::Story::read(&bytes) {
            Some(mut story) => {
                if let Some((cards, players, base_teams, moves)) = sync {
                    story.sanitize(players, base_teams, moves);
                    story.trophy_rewards();
                    crate::rewards::repair_card_unlocks_for(cards, &mut story);
                    save.story = story;
                } else if boot.holds == Some(Holds::Data) {
                    save.story.trophy_rewards();
                } else {
                    story.trophy_rewards();
                    save.story = story;
                }
                boot.holds = Some(Holds::Data);
                true
            }
            None => {
                boot.holds = Some(Holds::Damaged);
                false
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            boot.holds = Some(Holds::Nothing);
            false
        }
        Err(_) => {
            boot.holds = Some(Holds::Damaged);
            false
        }
    }
}

/// Re-reads `save.path` for the boot card check, sanitizing against `disc` and
/// syncing created ballers/teams into `disc` when present.
fn read_boot_save(save: &mut crate::story::Save, boot: &mut Boot, disc: Option<&mut Disc>) -> bool {
    let ok = match disc.as_deref() {
        Some(d) => read_boot_save_with(
            save,
            boot,
            Some((&d.cards, d.players.len(), d.base_teams, d.moves.len())),
        ),
        None => read_boot_save_with(save, boot, None),
    };
    if ok && let Some(d) = disc {
        crate::ballers::apply_all(d, &save.story);
        crate::teams::apply_all(d, &save.story);
    }
    ok
}

/// Computes `(bar_t, dialog_ticks)` from real elapsed time and active picture
/// hold: the progress bar scales across `hold` (guarded against zero), while
/// the memory-card dialog ticks advance at real 60 Hz.
fn boot_clocks(elapsed: f64, hold: f64) -> (f64, u64) {
    let real_t = elapsed.max(0.0);
    let bar_t = real_t * PICTURE_SECONDS / hold.max(1e-6);
    (bar_t, (real_t * 60.0) as u64)
}

/// The picture's time, then the card's check (`FUN_0029dc18`: Checking,
/// then Loading and "Load successful." for a file, "No game
/// data found" without one), then the title through its first transition,
/// the boot's movies ([`crate::transition::BOOT_REEL`]): the boot's screen
/// (class 4) asks for the title (class 0x63) as the card's last message
/// goes, and the menus open under the movies.
#[allow(clippy::too_many_arguments)]
fn run(
    time: Res<Time<Real>>,
    mut boot: ResMut<Boot>,
    mut card: ResMut<card::Card>,
    input: MenuInput,
    mut save: ResMut<crate::story::Save>,
    mut disc: Option<ResMut<Disc>>,
    opts: Res<crate::options::Options>,
    mut next: ResMut<NextState<Screen>>,
    mut transition: ResMut<crate::transition::Transition>,
) {
    if time.elapsed_secs_f64() - boot.since < crate::pace::hold(PICTURE_SECONDS, crate::pace::BOOT)
    {
        return;
    }
    let holds = boot.holds.unwrap_or(Holds::Nothing);
    if !boot.checked {
        boot.checked = true;
        boot.picture = None;
        card.flow = Some(card::Flow::new(card::Op::Boot, holds, opts.0.autosave));
    }
    let Some(flow) = card.flow.as_mut() else {
        return;
    };
    card::keys(flow, &input, f64::from(time.delta_secs()));
    match flow.work() {
        Some(card::Work::Read) => {
            let ok = read_boot_save(&mut save, &mut boot, disc.as_deref_mut());
            flow.read(ok);
        }
        Some(card::Work::Reset) => {
            save.story = Default::default();
            save.story.trophy_rewards();
            if let Some(d) = disc.as_deref_mut() {
                crate::ballers::apply_all(d, &save.story);
                crate::teams::apply_all(d, &save.story);
            }
        }
        Some(card::Work::Write) => card::write(flow, &mut save),
        None => {}
    }
    if flow.done {
        card.flow = None;
        transition.begin(
            crate::transition::Change::new(
                BOOT_CLASS,
                crate::attract::TITLE,
                crate::transition::Kind::Forward,
                false,
                None,
            ),
            time.elapsed_secs_f64(),
        );
        next.set(Screen::Menu);
    }
}

fn draw(
    mut commands: Commands,
    boot: Res<Boot>,
    card: Res<card::Card>,
    time: Res<Time<Real>>,
    look: Option<Res<look::Look>>,
    gm: Option<Res<crate::boards::Gm>>,
    mut labels: ResMut<look::Labels>,
    mut images: ResMut<Assets<Image>>,
    mut panels: Local<crate::boards::Panels>,
    mut slots: Query<(&look::Slot, &mut ImageNode, &mut Node, &mut Visibility)>,
) {
    // The bar fills across the hold in use, at the original's shape, while
    // the card dialogs pulse on real 60 Hz time.
    let hold = crate::pace::hold(PICTURE_SECONDS, crate::pace::BOOT);
    let (t, dialog_ticks) = boot_clocks(time.elapsed_secs_f64() - boot.since, hold);
    let mut pieces = Vec::new();
    if let Some(picture) = &boot.picture {
        pieces.push(Piece::new(picture.clone(), PICTURE_AT));
        let w = bar_width(t);
        if w > 0.0 {
            let mut bar = Piece::new(
                Handle::default(),
                Rect::from_corners(BAR_AT, BAR_AT + Vec2::new(w, BAR_HEIGHT)),
            );
            let [r, g, b] = BAR_COLOUR;
            bar.colour = Color::srgb_u8(r, g, b);
            pieces.push(bar);
        }
    }
    if let (Some(flow), Some(look), Some(gm)) = (card.flow.as_ref(), look.as_deref(), gm.as_deref())
    {
        pieces.extend(card::pieces(
            look,
            gm,
            &mut labels,
            &mut images,
            &mut panels,
            flow,
            0.0,
            dialog_ticks,
        ));
    }
    look::show(&mut commands, &mut slots, &pieces, Screen::Boot);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_fills_as_the_original_boot_measured() {
        assert_eq!(bar_width(0.0), 0.0);
        assert_eq!(bar_width(2.4), 0.0);
        assert!((bar_width(3.0) - 1.12).abs() < 1e-3);
        assert!((bar_width(4.16) - 1.12).abs() < 1e-3);
        // 8.17 a second between the modules' loads and the packages'.
        let slope = bar_width(10.0) - bar_width(9.0);
        assert!((slope - 8.17).abs() < 0.05, "{slope}");
        assert!((bar_width(12.54) - 69.58).abs() < 0.01);
        assert_eq!(bar_width(12.57), BAR_WIDTH);
        assert_eq!(bar_width(13.6), BAR_WIDTH);
        // Never past 0.95 of the whole before the packages are in.
        assert!(bar_width(12.55) <= 0.95 * BAR_WIDTH);
    }

    #[test]
    fn boot_clocks_pulse_dialogs_in_real_time_and_guard_zero_hold() {
        // Under the fast 1.0 s boot hold, the bar scales by PICTURE_SECONDS
        // while dialog ticks stay at real 60 Hz (not 13.62x faster).
        let (bar_t, ticks) = boot_clocks(0.5, crate::pace::BOOT);
        assert!((bar_t - 0.5 * PICTURE_SECONDS).abs() < 1e-6);
        assert_eq!(ticks, 30);

        let (zero_bar, zero_ticks) = boot_clocks(0.5, 0.0);
        assert!(zero_bar.is_finite());
        assert_eq!(bar_width(zero_bar), BAR_WIDTH);
        assert_eq!(zero_ticks, 30);

        let (neg_bar, neg_ticks) = boot_clocks(-2.0, crate::pace::BOOT);
        assert_eq!(neg_bar, 0.0);
        assert_eq!(neg_ticks, 0);
    }

    #[test]
    fn read_boot_save_reprobes_file_on_retry_and_reloads_story() {
        let path = std::env::temp_dir().join(format!(
            "street-boot-retry-{}-{}.dat",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let _ = std::fs::remove_file(&path);
        let mut save = crate::story::Save {
            path: path.clone(),
            story: Default::default(),
            last_error: None,
        };
        let mut boot = Boot {
            holds: Some(Holds::Damaged),
            ..Default::default()
        };

        // Missing file updates holds to Nothing and fails.
        assert!(!read_boot_save(&mut save, &mut boot, None));
        assert_eq!(boot.holds, Some(Holds::Nothing));

        // Corrupt file updates holds to Damaged and fails.
        std::fs::write(&path, b"corrupt").unwrap();
        assert!(!read_boot_save(&mut save, &mut boot, None));
        assert_eq!(boot.holds, Some(Holds::Damaged));

        // Retry after replacing with a valid save reloads story and runs trophy_rewards.
        let mut valid = street_sim::story::Story {
            reward_points: 777,
            school: (1 << 26) - 1,
            ..Default::default()
        };
        std::fs::write(&path, valid.write()).unwrap();
        assert!(read_boot_save(&mut save, &mut boot, None));
        assert_eq!(boot.holds, Some(Holds::Data));
        assert_eq!(save.story.reward_points, 777);
        valid.trophy_rewards();
        assert_eq!(save.story.school_trophy, valid.school_trophy);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn read_boot_save_sanitizes_out_of_range_entries_and_repairs_card_unlocks() {
        let path = std::env::temp_dir().join(format!(
            "street-boot-sanitize-{}-{}.dat",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let _ = std::fs::remove_file(&path);

        let mut dirty = street_sim::story::Story {
            reward_points: 500,
            crew: vec![5, 999],
            unlocked_players: vec![10, 999],
            unlocked_teams: vec![2, 999],
            league_roster: vec![0, 1, 999],
            ..Default::default()
        };
        std::fs::write(&path, dirty.write()).unwrap();

        let cards = [street_assets::db::Card {
            id: 15,
            category: 1,
            index: 6,
            cost: 0,
            poster: 0,
            param: -1,
        }];

        // Retry reload (`Holds::Damaged` -> `Holds::Data`) sanitizes out-of-range
        // entries and repairs legend card unlocks.
        let mut save = crate::story::Save {
            path: path.clone(),
            story: Default::default(),
            last_error: None,
        };
        let mut boot = Boot {
            holds: Some(Holds::Damaged),
            ..Default::default()
        };
        assert!(read_boot_save_with(
            &mut save,
            &mut boot,
            Some((&cards, 200, 40, 100)),
        ));
        assert_eq!(boot.holds, Some(Holds::Data));
        assert_eq!(save.story.crew, vec![5]);
        assert!(save.story.league_roster.is_empty());
        assert!(!save.story.unlocked_teams.contains(&999));
        assert!(save.story.unlocked_teams.contains(&2));
        assert!(save.story.unlocked_teams.contains(&29));
        assert!(!save.story.unlocked_players.contains(&999));
        assert!(save.story.unlocked_players.contains(&10));
        assert!(save.story.unlocked_players.contains(&168));

        // Normal boot (`Holds::Data`) with `sync` also produces the sanitized
        // and card-repaired story rather than raw disk data.
        assert!(read_boot_save_with(
            &mut save,
            &mut boot,
            Some((&cards, 200, 40, 100)),
        ));
        assert!(!save.story.unlocked_players.contains(&999));
        assert!(save.story.unlocked_players.contains(&168));

        // Without `sync`, an already-loaded `Holds::Data` story is preserved
        // rather than overwritten with an unsanitized copy from disk.
        dirty.sanitize(200, 40, 100);
        save.story = dirty.clone();
        assert!(read_boot_save(&mut save, &mut boot, None));
        assert!(!save.story.unlocked_players.contains(&999));
        assert_eq!(save.story.crew, vec![5]);

        let _ = std::fs::remove_file(&path);
    }
}
