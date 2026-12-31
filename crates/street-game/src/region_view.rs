//! The League Challenge's Choose Region (screen class 0x29, layout blob 12,
//! backdrop 6): the constructor `FUN_0026b408`, the build `FUN_0026b760`,
//! the refreshes `FUN_0026c430` (the region list), `FUN_0026c5c8` (the
//! team list) and `FUN_0026c6f8` (the panels). The trace is in
//! `docs/FRONTEND_RECOVERY.md`, "Choose Region".
//!
//! One screen in two states. Picking a region: the region's court picture
//! (`XACOURTS`, node 14) between the list's arrows (at (76, 327), 214
//! apart), its name ("North West" .. "South East", font 3) over the
//! court's, and on the right the "Vol. 2" logo over the meters at nought
//! and the region's teams' tiles (their logo sheets' image 1), all
//! disabled, a check on each team beaten and the boss's card (the
//! question mark on the star until the boss is beaten). Picking a team:
//! the focused team's big logo and name, its meters, the tiles live with
//! the cursor, and "Play against the %1S %2S." for help.

use bevy::prelude::*;
use street_assets::font::Layout;

use crate::{
    art::Art,
    choose,
    look::{self, Look, Piece, colours, fonts},
    setup::Disc,
};

pub const CLASS: u32 = 41;
/// The court picture's node, the list's arrows.
const PICTURE: u32 = 14;
const ARROWS: [Vec2; 2] = [Vec2::new(76.0, 327.0), Vec2::new(290.0, 327.0)];
/// The region's and the court's names, the team's logo and name.
const REGION: u32 = 22;
const COURT: u32 = 26;
const LOGO: u32 = 5;
const TEAM_NAME: u32 = 27;
/// The meters (Offense, Defense, Overall) and their words.
const METERS: [u32; 3] = [9, 8, 10];
const WORDS: [u32; 3] = [0, 1, 2];
/// The tiles' nodes (15..20, left-anchored on their middles), the boss's
/// (21), the checks (0x22..0x27 top-left, 0x28 centred at 1.5).
const TILES: [u32; 6] = [15, 16, 17, 18, 19, 20];
const BOSS: u32 = 21;
const CHECKS: [u32; 6] = [0x22, 0x23, 0x24, 0x25, 0x26, 0x27];
const BOSS_CHECK: u32 = 0x28;
/// The big court picture (`XACOURTS` frame 0).
const PICTURE_SIZE: Vec2 = Vec2::new(248.0, 174.0);
/// A logo sheet's tile, image 1's frame 0 of its 64x64.
const TILE: Rect = Rect {
    min: Vec2::ZERO,
    max: Vec2::new(55.0, 53.0),
};
/// A disabled piece's brightness: measured, a tile, the court picture and
/// the boss's card keep 0.30..0.33 of their light disabled (the list's
/// 0x9f under the disabled 0x7f, 0.31); the "Vol. 2" logo (a widget of its
/// own, `FUN_0036a0d0`) 0.15.
const DISABLED: f32 = 0.31;
const VOL2: f32 = 0.15;

/// The tiles' order: three across, two down, then the boss's card; a step
/// right off the row's end goes on to the next row, off the last tile to
/// the boss (the nodes' links, props 29..32); left from the first goes to
/// the boss too.
pub fn step(at: usize, dx: i32, dy: i32, teams: usize) -> usize {
    let boss = teams;
    let to = if at == boss {
        match (dx, dy) {
            (-1, 0) => Some(teams.saturating_sub(1)),
            _ => None,
        }
    } else {
        match (dx, dy) {
            (1, 0) => Some(at + 1),
            (-1, 0) if at == 0 => Some(boss),
            (-1, 0) => Some(at - 1),
            // Up and down only reach a tile (a region of five has no sixth).
            (0, 1) if at < 3 && at + 3 < teams => Some(at + 3),
            (0, -1) if at >= 3 => Some(at - 3),
            _ => None,
        }
    };
    match to {
        Some(t) if t < teams || t == boss => t,
        _ => at,
    }
}

/// Whether every ordinary team in the region has been beaten, opening the boss.
pub fn boss_open(beaten: &[bool], teams: usize) -> bool {
    (0..teams).all(|k| beaten.get(k) == Some(&true))
}

/// The team whose logo, name, and ratings show on the right panel: hides the
/// boss team's identity while the boss card is still locked.
pub fn shown_team(view: &View) -> Option<u16> {
    let boss_beaten = view.beaten.get(view.teams.len()) == Some(&true);
    view.focus.and_then(|k| {
        view.teams.get(k).copied().or_else(|| {
            (k == view.teams.len() && (boss_open(&view.beaten, view.teams.len()) || boss_beaten))
                .then_some(view.boss)
        })
    })
}

/// Help line when focusing a region's locked boss card.
pub fn locked_boss_help() -> String {
    "Beat every league team in this region to play its legends.".to_owned()
}

/// What the screen shows.
pub struct View<'a> {
    pub region: usize,
    /// The region's teams (5 or 6) and its boss's team.
    pub teams: &'a [u16],
    pub boss: u16,
    /// The region's court.
    pub court: usize,
    /// Each team beaten, then the boss.
    pub beaten: Vec<bool>,
    /// The focused team (the boss at `teams.len()`), or none while the
    /// region is picked.
    pub focus: Option<usize>,
}

fn element_at(layout: &Layout, id: u32) -> Option<Vec2> {
    choose::element(layout, id).and_then(choose::spot)
}

fn label_colour(e: &street_assets::font::Element, bright: bool) -> [u8; 4] {
    let mut colour = e
        .props
        .get(&10)
        .map_or(colours::CREAM, |&c| street_assets::font::argb(c));
    if !bright {
        for c in &mut colour[..3] {
            *c = (u16::from(*c) * 0x7f / 0xff) as u8;
        }
    }
    colour
}

/// The screen's pieces over its layout (the title, the help line and the
/// Help legend come with it).
pub fn pieces(
    look: &Look,
    labels: &mut look::Labels,
    images: &mut Assets<Image>,
    art: &Art,
    disc: &Disc,
    view: &View,
    ticks: u64,
) -> Vec<Piece> {
    pieces_with_tables(
        look,
        labels,
        images,
        &art.courts,
        &art.logos,
        &art.logos_big,
        &disc.courts,
        &disc.teams,
        &|t| crate::chooseteam::meters(disc, usize::from(t)),
        view,
        ticks,
    )
}

#[allow(clippy::too_many_arguments)]
fn pieces_with_tables(
    look: &Look,
    labels: &mut look::Labels,
    images: &mut Assets<Image>,
    court_art: &[Option<crate::art::CourtArt>],
    logos: &[Handle<Image>],
    logos_big: &[Option<(Handle<Image>, Vec2)>],
    courts: &[street_assets::db::Court],
    teams: &[street_assets::db::Team],
    meters_of: &dyn Fn(u16) -> [u8; 3],
    view: &View,
    ticks: u64,
) -> Vec<Piece> {
    let mut out = Vec::new();
    let (Some(layout), Some(pm)) = (
        look.layouts.iter().find(|l| l.class == CLASS),
        look.prematch.as_ref(),
    ) else {
        return out;
    };
    let picking_region = view.focus.is_none();
    let tint = |on: bool| {
        let b = if on { 1.0 } else { DISABLED };
        Color::srgb(b, b, b)
    };
    // The region: its court's picture, its arrows while it is picked, its
    // name and its court's.
    // The region list is disabled while a team is picked.
    if let (Some(at), Some(Some(court))) = (element_at(layout, PICTURE), court_art.get(view.court))
        && let Some(picture) = &court.picture
    {
        let mut p = Piece::new(picture.clone(), Rect::from_center_size(at, PICTURE_SIZE));
        p.colour = tint(picking_region);
        out.push(p);
    }
    for (k, &at) in ARROWS.iter().enumerate() {
        let image = if k == 0 {
            &pm.arrow_left
        } else {
            &pm.arrow_right
        };
        let mut p = Piece::new(
            image.clone(),
            Rect::from_center_size(at, pm.arrow_side_size),
        );
        p.colour = tint(picking_region);
        out.push(p);
    }
    let text = |out: &mut Vec<Piece>,
                labels: &mut look::Labels,
                images: &mut Assets<Image>,
                id: u32,
                s: &str,
                bright: bool| {
        if let Some(e) = choose::element(layout, id)
            && let Some(at) = choose::spot(e)
        {
            let font = e.props.get(&13).map_or(fonts::LIST, |&f| f as usize);
            let colour = label_colour(e, bright);
            choose::place(out, labels, look, images, font, s, colour, at, e.align);
        }
    };
    let region = look.text("choosergn.txt", 7 + view.region).unwrap_or("");
    text(&mut out, labels, images, REGION, region, true);
    if let Some(court) = courts.get(view.court) {
        text(&mut out, labels, images, COURT, &court.name, true);
    }
    // The right panel: the Vol. 2 logo, or the focused team's.
    let shown = shown_team(view);
    if let Some(at) = element_at(layout, LOGO) {
        match shown {
            // The logo widget (0x8c9) is disabled: half brightness.
            None => {
                if let Some((image, size)) = &pm.vol2 {
                    let mut p = Piece::new(image.clone(), Rect::from_center_size(at, *size));
                    p.colour = Color::srgb(VOL2, VOL2, VOL2);
                    out.push(p);
                }
            }
            Some(team) => {
                if let Some((image, size)) = teams
                    .get(usize::from(team))
                    .and_then(|t| usize::try_from(t.logo).ok())
                    .and_then(|l| logos_big.get(l))
                    .and_then(|l| l.as_ref())
                {
                    out.push(Piece::new(image.clone(), Rect::from_center_size(at, *size)));
                }
            }
        }
    }
    if let Some(t) = shown.and_then(|t| teams.get(usize::from(t))) {
        text(&mut out, labels, images, TEAM_NAME, &t.full_name(), true);
    }
    let levels = shown.map_or([0; 3], meters_of);
    for (k, &id) in METERS.iter().enumerate() {
        if let Some(at) = element_at(layout, id) {
            for mut p in crate::chooseteam::meter(pm, at, levels[k]) {
                p.colour = tint(shown.is_some());
                out.push(p);
            }
        }
    }
    for &id in &WORDS {
        if let Some(word) = choose::element(layout, id)
            .and_then(|e| e.props.get(&14))
            .and_then(|&t| look.text_id(t as u16))
        {
            text(&mut out, labels, images, id, word, shown.is_some());
        }
    }
    // The tiles, the checks, the boss's card and the cursor.
    let mut cursor = None;
    for (k, &id) in TILES.iter().enumerate() {
        let (Some(node), Some(&team)) = (element_at(layout, id), view.teams.get(k)) else {
            continue;
        };
        let rect = Rect::from_corners(
            Vec2::new(node.x, node.y - TILE.height() / 2.0),
            Vec2::new(node.x + TILE.width(), node.y + TILE.height() / 2.0),
        );
        if let Some(logo) = teams
            .get(usize::from(team))
            .and_then(|t| usize::try_from(t.logo).ok())
            .and_then(|l| logos.get(l))
        {
            let mut p = Piece::new(logo.clone(), rect);
            p.colour = tint(!picking_region);
            out.push(p);
        }
        if view.beaten.get(k) == Some(&true)
            && let Some(at) = element_at(layout, CHECKS[k])
        {
            out.push(Piece::new(
                pm.check.clone(),
                Rect::from_corners(at, at + pm.check_size),
            ));
        }
        if view.focus == Some(k) {
            cursor = Some(rect);
        }
    }
    if let Some(node) = element_at(layout, BOSS) {
        let boss_beaten = view.beaten.get(view.teams.len()) == Some(&true);
        let (image, size) = match teams
            .get(usize::from(view.boss))
            .and_then(|t| usize::try_from(t.logo).ok())
            .and_then(|l| logos_big.get(l))
            .and_then(|l| l.as_ref())
        {
            Some((logo, size)) if boss_beaten => (logo.clone(), *size),
            _ => (pm.star_card.clone(), pm.star_card_size),
        };
        let rect = Rect::from_corners(
            Vec2::new(node.x, node.y - size.y / 2.0),
            Vec2::new(node.x + size.x, node.y + size.y / 2.0),
        );
        // The boss's card stays disabled until every ordinary team is beaten (or beaten itself).
        let open = boss_open(&view.beaten, view.teams.len());
        let mut p = Piece::new(image, rect);
        p.colour = tint((open || boss_beaten) && !picking_region);
        out.push(p);
        if boss_beaten && let Some(at) = element_at(layout, BOSS_CHECK) {
            out.push(Piece::new(
                pm.check.clone(),
                Rect::from_center_size(at, pm.check_size * 1.5),
            ));
        }
        if view.focus == Some(view.teams.len()) {
            cursor = Some(rect);
        }
    }
    if let Some(rect) = cursor {
        let mut c = Piece::new(pm.cursor.clone(), rect);
        c.colour = Color::WHITE.with_alpha(f32::from(look::row_pulse(ticks)) / 255.0);
        out.push(c);
    }
    out
}

/// The help line: "Select a region in which to play." (0xf0e) while a
/// region is picked, "Play against the %1S %2S." (0xf01) on a team.
pub fn help(look: &Look, disc: &Disc, team: Option<u16>) -> String {
    match team.and_then(|t| disc.teams.get(usize::from(t))) {
        None => look
            .text("choosergn.txt", 14)
            .unwrap_or("Select a region in which to play.")
            .to_owned(),
        Some(t) => look
            .text("choosergn.txt", 1)
            .unwrap_or("Play against the %1S %2S.")
            .replace("%1S", &t.city)
            .replace("%2S", &t.nickname),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiles_link_across_down_and_to_the_boss() {
        assert_eq!(step(0, 1, 0, 6), 1);
        assert_eq!(step(2, 1, 0, 6), 3, "on to the next row");
        assert_eq!(step(5, 1, 0, 6), 6, "the last tile to the boss");
        assert_eq!(step(0, -1, 0, 6), 6, "the first tile's left to the boss");
        assert_eq!(step(6, -1, 0, 6), 5);
        assert_eq!(step(1, 0, 1, 6), 4);
        assert_eq!(step(4, 0, -1, 6), 1);
        assert_eq!(step(4, 1, 0, 5), 5, "a region of five: the boss next");
        assert_eq!(step(2, 0, 1, 5), 2, "no sixth tile");
    }

    #[test]
    fn locked_boss_stays_hidden_until_region_teams_are_beaten() {
        let teams = [1u16, 2, 3];
        let locked = View {
            region: 0,
            teams: &teams,
            boss: 40,
            court: 0,
            beaten: vec![true, false, true, false],
            focus: Some(3),
        };
        assert!(!boss_open(&locked.beaten, teams.len()));
        assert_eq!(shown_team(&locked), None);
        assert!(locked_boss_help().contains("Beat every league team"));

        let unlocked = View {
            beaten: vec![true, true, true, false],
            ..locked
        };
        assert!(boss_open(&unlocked.beaten, teams.len()));
        assert_eq!(shown_team(&unlocked), Some(40));

        let beaten = View {
            beaten: vec![false, false, false, true],
            ..locked
        };
        assert_eq!(shown_team(&beaten), Some(40));
    }

    #[test]
    fn locked_boss_dims_zeroed_meters_and_tiles_use_whole_logo_image() {
        use std::collections::{BTreeMap, HashMap};
        use street_assets::font::{Element, Font, Glyph};

        let mut images = Assets::<Image>::default();
        let h = |images: &mut Assets<Image>| images.add(Image::default());
        let meter_frame = h(&mut images);
        let team_logo = h(&mut images);
        let pm = look::PrematchArt {
            arrow_up: h(&mut images),
            arrow_down: h(&mut images),
            arrow_size: Vec2::splat(16.0),
            arrow_left: h(&mut images),
            arrow_right: h(&mut images),
            arrow_side_size: Vec2::splat(16.0),
            pad_icon: h(&mut images),
            pad_icon_size: Vec2::splat(16.0),
            tab_wide: std::array::from_fn(|_| h(&mut images)),
            tab_wide_size: Vec2::splat(16.0),
            corner: std::array::from_fn(|_| h(&mut images)),
            corner_size: Vec2::splat(16.0),
            line: std::array::from_fn(|_| h(&mut images)),
            tabs: std::array::from_fn(|_| h(&mut images)),
            tabs_size: Vec2::splat(16.0),
            cursor_wide: h(&mut images),
            cursor_wide_size: Vec2::splat(16.0),
            cursor: h(&mut images),
            cursor_size: Vec2::splat(16.0),
            cursor_court: h(&mut images),
            cursor_court_size: Vec2::splat(16.0),
            name_star: h(&mut images),
            name_star_size: Vec2::splat(16.0),
            meter: [
                meter_frame.clone(),
                h(&mut images),
                h(&mut images),
                h(&mut images),
            ],
            meter_frame_size: Vec2::new(80.0, 12.0),
            meter_fill_size: Vec2::new(10.0, 8.0),
            meter_fill_levels: std::array::from_fn(|_| h(&mut images)),
            badge: h(&mut images),
            badge_size: Vec2::splat(16.0),
            tile_back: Vec::new(),
            tile_back_size: Vec2::splat(16.0),
            tile_frame: h(&mut images),
            tile_size: Vec2::splat(16.0),
            tile_mystery: h(&mut images),
            tile_mystery_size: Vec2::splat(16.0),
            check: h(&mut images),
            check_size: Vec2::splat(16.0),
            tile_back_small: Vec::new(),
            tile_back_small_size: Vec2::splat(16.0),
            tile_frame_small: h(&mut images),
            tile_small_size: Vec2::splat(16.0),
            star_card: h(&mut images),
            star_card_size: Vec2::new(55.0, 53.0),
            vol2: None,
        };
        let mut glyphs = BTreeMap::new();
        for ch in ('A'..='Z').chain('a'..='z').chain([' ']) {
            glyphs.insert(
                ch,
                Glyph {
                    x: 0,
                    y: 0,
                    width: 8,
                    height: 12,
                    advance: 8,
                    x_offset: 0,
                    top: 0,
                },
            );
        }
        let font = Font {
            line_height: 16,
            text_height: 12,
            width: 8,
            height: 12,
            coverage: vec![255; 96],
            glyphs,
            kerning: HashMap::new(),
        };
        let pack_xy = |x: u16, y: u16| u32::from(x) | (u32::from(y) << 16);
        let mut look = Look::empty();
        look.fonts = vec![font.clone(), font.clone(), font];
        look.prematch = Some(pm);
        let word_elem = Element {
            id: WORDS[0],
            kind: 4,
            align: 0,
            props: BTreeMap::from([(3, pack_xy(350, 160)), (14, 0)]),
        };
        look.layouts.push(Layout {
            class: CLASS,
            elements: vec![
                Element {
                    id: METERS[0],
                    kind: 20,
                    align: 0,
                    props: BTreeMap::from([(3, pack_xy(400, 160))]),
                },
                word_elem.clone(),
                Element {
                    id: TILES[0],
                    kind: 10,
                    align: 0,
                    props: BTreeMap::from([(3, pack_xy(350, 260))]),
                },
            ],
        });

        let teams_db = vec![street_assets::db::Team {
            index: 0,
            name: "Team".into(),
            city: "City".into(),
            nickname: "Nick".into(),
            roster: Vec::new(),
            logo: 0,
        }];
        let logos = vec![team_logo.clone()];
        let region_teams = [0u16];
        let mut labels = look::Labels::default();

        // Focusing a locked boss leaves `shown` as None: zeroed meters must be dimmed,
        // and the ordinary team's tile must be a full `Piece::new` (`source == None`).
        let locked_view = View {
            region: 0,
            teams: &region_teams,
            boss: 0,
            court: 0,
            beaten: vec![false, false],
            focus: Some(1),
        };
        let locked_pieces = pieces_with_tables(
            &look,
            &mut labels,
            &mut images,
            &[],
            &logos,
            &[],
            &[],
            &teams_db,
            &|_| [3, 3, 3],
            &locked_view,
            0,
        );
        let meter_piece = locked_pieces
            .iter()
            .find(|p| p.image == meter_frame)
            .expect("meter frame piece");
        assert_eq!(
            meter_piece.colour,
            Color::srgb(DISABLED, DISABLED, DISABLED)
        );
        let tile_piece = locked_pieces
            .iter()
            .find(|p| p.image == team_logo)
            .expect("team tile piece");
        assert_eq!(tile_piece.source, None);
        assert!(label_colour(&word_elem, false)[0] < label_colour(&word_elem, true)[0]);

        // Focusing an ordinary team lights up the meters at full brightness.
        let open_view = View {
            focus: Some(0),
            ..locked_view
        };
        let open_pieces = pieces_with_tables(
            &look,
            &mut labels,
            &mut images,
            &[],
            &logos,
            &[],
            &[],
            &teams_db,
            &|_| [3, 3, 3],
            &open_view,
            0,
        );
        let meter_piece = open_pieces
            .iter()
            .find(|p| p.image == meter_frame)
            .expect("meter frame piece");
        assert_eq!(meter_piece.colour, Color::srgb(1.0, 1.0, 1.0));
    }
}
