//! The completion boards on their layouts: the League Challenge's (screen
//! class 0x3b, `FUN_002a46b8`: `FUN_002d7720(screen, 0x3b, 0x14)`, layout
//! 59, backdrop 20) and Be A Legend's (class 0x3c, `FUN_00261c48`:
//! `FUN_002d7720(screen, 0x3c, 0x10)`, layout 60, backdrop 16, filled by
//! `FUN_00261cc0`). Neither was grabbed from the original (no save state
//! reaches them), so they are built from the constructors alone.
//!
//! - The League Challenge's: "Congratulations!" (`nbatcend.txt` 0) as the
//!   title, "You have completed / League Challenge Mode." (1) and "%1d Reward
//!   Points" (2, element 1) of the reward (`setup + 0x1c0c`, the results'
//!   first entry) between two stars (elements 2, 3: `XACOMMON` sheet 0,
//!   image 1, frame 0), and Continue. Cross restarts the challenge
//!   (`FUN_001de8d0`) and leaves (`FUN_002d8460(.., 0x3f)`; to class 0x4d
//!   when the challenge's team holds a created player, `+0xf0`).
//! - Be A Legend's: "Be A Legend" (`bealegendend.txt` 10) as the title,
//!   "Congratulations!" (0, font 5) and "You have completed / Be A Legend
//!   Mode." (1, font 2); the baller's name on element 0 (the first name
//!   alone in font 3 when the last is empty, else "first last" in font 1)
//!   with a star 14 beyond each end (`FUN_00262100`); "Win / Loss Record:"
//!   (4) over "%1d - %2d" (7, element 3) of the career's wins and losses
//!   (`+0x28`, `+0x2c`); "Reputation Level:" (5) over its name
//!   (`reputation.txt` 1..5 by `FUN_001d83c8`, element 1); "Street
//!   Challenges:" (6) over "%1d / %2d COMPLETE" (9, element 2) of the
//!   street challenges cleared; Continue. Cross marks the career complete
//!   (`+0xf28 | 2`) and leaves.

use bevy::prelude::*;
use street_assets::font::Layout;

use crate::{
    choose::{element, place, spot},
    look::{self, Look, Piece, colours, fonts},
};

pub const LEAGUE_CLASS: u32 = 59;
pub const LEAGUE_BACKDROP: usize = 20;
pub const LEGEND_CLASS: u32 = 60;
pub const LEGEND_BACKDROP: usize = 16;

/// The screen class for a completion (0 the League Challenge, 1 Be A Legend).
pub fn class_of(mode: usize) -> u32 {
    if mode == 0 {
        LEAGUE_CLASS
    } else {
        LEGEND_CLASS
    }
}

pub fn backdrop_of(mode: usize) -> usize {
    if mode == 0 {
        LEAGUE_BACKDROP
    } else {
        LEGEND_BACKDROP
    }
}

/// What the boards read out.
pub struct Board {
    /// The League Challenge's reward.
    pub reward_points: u32,
    /// Be A Legend's baller: first and last names.
    pub baller: (String, String),
    pub wins: u32,
    pub losses: u32,
    /// The reputation level, 1..5 (`reputation.txt`).
    pub reputation: u8,
    /// Street challenges cleared, of all.
    pub streets: (usize, usize),
}

/// A layout's static words (kind 4 with a text id), each by its element's
/// font, colour and anchor.
fn static_words(
    out: &mut Vec<Piece>,
    labels: &mut look::Labels,
    look: &Look,
    images: &mut Assets<Image>,
    layout: &Layout,
    file: &str,
    file_id: u16,
) {
    for e in layout.elements.iter().filter(|e| e.kind == 4) {
        let Some(&id) = e.texts().first() else {
            continue;
        };
        if id >> 8 != file_id {
            continue;
        }
        let Some(words) = look.text(file, usize::from(id & 0xff)) else {
            continue;
        };
        write(out, labels, look, images, e, &words.replace("\\n", "\n"));
    }
}

/// Top y of a `lines`-line text block anchored at `at_y` with `align`
/// (`(align >> 2) & 3`: 0 top, 1 middle, 2 bottom).
fn block_top_y(at_y: f32, align: u8, lines: usize, text_height: f32, line_height: f32) -> f32 {
    let block_h = if lines == 0 {
        0.0
    } else {
        text_height + line_height * (lines - 1) as f32
    };
    at_y - match (align >> 2) & 3 {
        1 => block_h / 2.0,
        2 => block_h,
        _ => 0.0,
    }
}

/// Visual centre of a single-line text box of `(width, text_height)` anchored
/// at `at` by `align` (matching `event_intro::anchored`).
fn text_middle(at: Vec2, align: u8, width: f32, text_height: f32) -> Vec2 {
    let top_left = at
        - Vec2::new(
            match align & 3 {
                1 => width / 2.0,
                2 => width,
                _ => 0.0,
            },
            match (align >> 2) & 3 {
                1 => text_height / 2.0,
                2 => text_height,
                _ => 0.0,
            },
        );
    top_left + Vec2::new(width, text_height) / 2.0
}

/// `words` on element `e` by its font, colour (prop 10) and anchor, with
/// multi-line block height anchored once.
fn write(
    out: &mut Vec<Piece>,
    labels: &mut look::Labels,
    look: &Look,
    images: &mut Assets<Image>,
    e: &street_assets::font::Element,
    words: &str,
) {
    let Some(at) = spot(e) else { return };
    let font = e.props.get(&13).map_or(fonts::LIST, |&f| f as usize);
    let colour = e
        .props
        .get(&10)
        .map_or(colours::CREAM, |&c| street_assets::font::argb(c));
    let (line_height, text_height) = look.fonts.get(font).map_or((20.0, 20.0), |f| {
        (f.line_height as f32, f.text_height as f32)
    });
    let lines: Vec<&str> = words.split('\n').collect();
    let top_y = block_top_y(at.y, e.align, lines.len(), text_height, line_height);
    let horiz = e.align & 3;
    for (k, l) in lines.iter().enumerate() {
        place(
            out,
            labels,
            look,
            images,
            font,
            l.trim_start(),
            colour,
            Vec2::new(at.x, top_y + line_height * k as f32),
            horiz,
        );
    }
}

/// A star (`XACOMMON` sheet 0, image 1, frame 0) centred on `at`.
fn star(out: &mut Vec<Piece>, look: &Look, at: Vec2) {
    let (image, size) = look.row_star();
    out.push(Piece::new(image, Rect::from_center_size(at, size)));
}

/// The board's pieces (the title and the Continue legend come with the
/// layout).
pub fn pieces(
    look: &Look,
    labels: &mut look::Labels,
    images: &mut Assets<Image>,
    mode: usize,
    board: &Board,
) -> Vec<Piece> {
    let mut out = Vec::new();
    let Some(layout) = look.layouts.iter().find(|l| l.class == class_of(mode)) else {
        return out;
    };
    if mode == 0 {
        static_words(&mut out, labels, look, images, layout, "nbatcend.txt", 0x1e);
        if let Some(e) = element(layout, 1) {
            let words = look
                .text("nbatcend.txt", 2)
                .unwrap_or("%1d Reward Points")
                .replace("%1d", &board.reward_points.to_string());
            write(&mut out, labels, look, images, e, &words);
        }
        for id in [2, 3] {
            if let Some(at) = element(layout, id).and_then(spot) {
                star(&mut out, look, at);
            }
        }
        return out;
    }
    static_words(
        &mut out,
        labels,
        look,
        images,
        layout,
        "bealegendend.txt",
        0x1f,
    );
    if let Some(e) = element(layout, 0)
        && let Some(at) = spot(e)
    {
        let (first, last) = &board.baller;
        let own = e.props.get(&13).map_or(3, |&f| f as usize);
        let single = first.trim().is_empty() || last.trim().is_empty();
        let (font, name) = (
            if single { own } else { fonts::LIST_SMALL },
            crate::boards::join_name(first, last, " "),
        );
        let colour = e
            .props
            .get(&10)
            .map_or(colours::CREAM, |&c| street_assets::font::argb(c));
        place(
            &mut out, labels, look, images, font, &name, colour, at, e.align,
        );
        let (width, text_height) = look.fonts.get(font).map_or((0.0, 0.0), |f| {
            (f.measure(&name) as f32, f.text_height as f32)
        });
        let middle = text_middle(at, e.align, width, text_height);
        star(
            &mut out,
            look,
            Vec2::new(middle.x + width / 2.0 + 14.0, middle.y),
        );
        star(
            &mut out,
            look,
            Vec2::new(middle.x - width / 2.0 - 14.0, middle.y),
        );
    }
    let text = |k: usize, or: &str| look.text("bealegendend.txt", k).unwrap_or(or).to_owned();
    let values = [
        (
            3,
            text(7, "%1d - %2d")
                .replace("%1d", &board.wins.to_string())
                .replace("%2d", &board.losses.to_string()),
        ),
        (
            1,
            look.text("reputation.txt", usize::from(board.reputation.clamp(1, 5)))
                .unwrap_or("ROOKIE")
                .to_owned(),
        ),
        (
            2,
            text(9, "%1d / %2d COMPLETE")
                .replace("%1d", &board.streets.0.to_string())
                .replace("%2d", &board.streets.1.to_string()),
        ),
    ];
    for (id, words) in values {
        if let Some(e) = element(layout, id) {
            write(&mut out, labels, look, images, e, &words);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boards_take_their_constructors_layouts_and_backdrops() {
        assert_eq!((class_of(0), backdrop_of(0)), (0x3b, 0x14));
        assert_eq!((class_of(1), backdrop_of(1)), (0x3c, 0x10));
    }

    #[test]
    fn write_centers_multiline_block_once_and_legend_stars_follow_align_middle_y() {
        use std::collections::{BTreeMap, HashMap};
        use street_assets::font::{Element, Font, Glyph};

        let mut glyphs = BTreeMap::new();
        for ch in ('A'..='Z').chain('a'..='z').chain([' ']) {
            glyphs.insert(
                ch,
                Glyph {
                    x: 0,
                    y: 0,
                    width: 10,
                    height: 16,
                    advance: 10,
                    x_offset: 0,
                    top: 0,
                },
            );
        }
        let font = Font {
            line_height: 24,
            text_height: 16,
            width: 10,
            height: 16,
            coverage: vec![255; 160],
            glyphs,
            kerning: HashMap::new(),
        };
        let pack_xy = |x: u16, y: u16| u32::from(x) | (u32::from(y) << 16);

        // Multi-line middle-anchored block (align = 1 | 4): 2 lines -> block_h = 16 + 24 = 40.
        // Centered on y = 200: line 0 top = 180, line 1 top = 204 (bottom = 220, midpoint = 200).
        let mut look = Look::empty();
        look.fonts = vec![font.clone(), font.clone(), font.clone(), font];
        let mut labels = look::Labels::default();
        let mut images = Assets::<Image>::default();
        let elem = Element {
            id: 1,
            kind: 4,
            align: 1 | 4,
            props: BTreeMap::from([(3, pack_xy(320, 200)), (13, 2)]),
        };
        let mut out = Vec::new();
        write(
            &mut out,
            &mut labels,
            &look,
            &mut images,
            &elem,
            "LineA\nLineB",
        );
        assert_eq!(out.len(), 2);
        assert!((out[0].rect.min.y - 180.0).abs() < 1e-4);
        assert!((out[1].rect.min.y - 204.0).abs() < 1e-4);
        let block_mid = (out[0].rect.min.y + (out[1].rect.min.y + 16.0)) / 2.0;
        assert!((block_mid - 200.0).abs() < 1e-4);

        // Bottom-anchored 2-line block (align = 1 | 8): line 1 text bottom sits at y = 200.
        let mut bottom_elem = elem.clone();
        bottom_elem.align = 1 | 8;
        let mut out_b = Vec::new();
        write(
            &mut out_b,
            &mut labels,
            &look,
            &mut images,
            &bottom_elem,
            "LineA\nLineB",
        );
        assert_eq!(out_b.len(), 2);
        assert!(((out_b[1].rect.min.y + 16.0) - 200.0).abs() < 1e-4);

        // Be A Legend element 0 with top-anchored align (align = 1, valign = 0):
        // stars must sit at middle_y = at.y + text_height / 2 = 100 + 8 = 108.
        let board = Board {
            reward_points: 0,
            baller: ("ACE".into(), String::new()),
            wins: 10,
            losses: 2,
            reputation: 5,
            streets: (3, 3),
        };
        for (align, expected_y) in [(1u8, 108.0f32), (1 | 4, 100.0), (1 | 8, 92.0)] {
            look.layouts.clear();
            look.layouts.push(Layout {
                class: LEGEND_CLASS,
                elements: vec![Element {
                    id: 0,
                    kind: 4,
                    align,
                    props: BTreeMap::from([(3, pack_xy(320, 100)), (13, 3)]),
                }],
            });
            let ps = pieces(&look, &mut labels, &mut images, 1, &board);
            // 1 text piece + 2 star pieces.
            assert_eq!(ps.len(), 3);
            assert!((ps[1].rect.center().y - expected_y).abs() < 1e-4);
            assert!((ps[2].rect.center().y - expected_y).abs() < 1e-4);
            // "ACE" is 30 px wide -> stars at 320 ± (15 + 14) = 349 and 291.
            assert!((ps[1].rect.center().x - 349.0).abs() < 1e-4);
            assert!((ps[2].rect.center().x - 291.0).abs() < 1e-4);
        }
    }
}
