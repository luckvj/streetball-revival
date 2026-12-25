//! The players' portraits: `/FE/XAPORTS.BIN`, the front end's sheet archive
//! 4 (`FUN_00210048(w, 4, sheet, 0, 0)`), one 128x128 picture a sheet. A
//! player record's field 14 names its sheet; a created baller's icon is
//! sheet 0xb0 + its field 14 (`FUN_00223d88`), and sheet 0x4d stands in
//! for a record with none (`FUN_00223698`).
//!
//! The archive is read once at startup and each sheet made into an image
//! the first time a screen draws it (the result boards, Choose Players'
//! grids, Update Team).

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use street_assets::{locale, ssh};

use crate::setup::Disc;

/// The sheet a created baller's icon starts from (`FUN_00223d88`: icons
/// 0..6 are sheets 0xb0..0xb6).
pub const ICONS: usize = 0xb0;
/// The sheet a tile shows for a record without a portrait (`+0xc0` -1).
pub const NONE: usize = 0x4d;

/// The `XAPORTS` sheet index for a database player record: created ballers
/// (team 37) use their icon sheet `0xb0..=0xb6` (`FUN_00223d88`), other
/// records use their portrait index or [`NONE`] when negative.
pub fn sheet_for(team: i16, portrait: i16) -> usize {
    if team == 37 {
        ICONS + usize::try_from(portrait).unwrap_or(0).min(6)
    } else {
        usize::try_from(portrait).unwrap_or(NONE)
    }
}

#[derive(Resource, Default)]
pub struct Portraits {
    data: Vec<u8>,
    /// Each sheet's offset and size in `data`.
    entries: Vec<(usize, usize)>,
    made: HashMap<usize, Option<Handle<Image>>>,
}

impl Portraits {
    /// Reads the archive (nothing, without the disc's file).
    pub fn read(disc: &mut Disc) -> Self {
        let path = "/FE/XAPORTS.BIN";
        let Some(size) = disc.iso.stat(path).map(|s| s.size as usize) else {
            return Self::default();
        };
        let Ok(data) = disc.iso.read_range(path, 0, size) else {
            return Self::default();
        };
        let entries = locale::c0fb(&data)
            .map(|e| {
                e.iter()
                    .map(|e| (e.offset as usize, e.size as usize))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            data,
            entries,
            made: HashMap::new(),
        }
    }

    /// Sheet `index`'s picture: its image 0 cut to frame 0, the part
    /// `FUN_00210048(w, 4, sheet, 0, 0)` draws (75x84 from (26, 21), or
    /// 74x83 from the corner, of the 128x128), which the tiles stretch to
    /// their size; an HD pack's image in its place, cut at its scale.
    pub fn get(&mut self, images: &mut Assets<Image>, index: usize) -> Option<Handle<Image>> {
        if let Some(made) = self.made.get(&index) {
            return made.clone();
        }
        let made = self.entries.get(index).and_then(|&(at, size)| {
            let end = at.checked_add(size)?;
            let sheet = ssh::parse(self.data.get(at..end)?).ok()?;
            let base = sheet.textures.first()?;
            if base.width == 0 || base.height == 0 {
                return None;
            }
            let t = street_render::hires::swap(base);
            if t.width == 0 || t.height == 0 {
                return None;
            }
            let [x, y, w, h] = sheet
                .frames
                .first()
                .and_then(|f| f.first())
                .map(|f| f.bounds())
                .filter(|&[x, y, w, h]| {
                    x >= 0
                        && y >= 0
                        && w > 0
                        && h > 0
                        && i64::from(x) + i64::from(w) <= i64::from(base.width)
                        && i64::from(y) + i64::from(h) <= i64::from(base.height)
                })
                .unwrap_or([0, 0, base.width as i32, base.height as i32]);
            let scale_x = t.width as f32 / base.width as f32;
            let scale_y = t.height as f32 / base.height as f32;
            let cut = |v: i32, s: f32| (v as f32 * s).round() as u32;
            let x = cut(x, scale_x).min(t.width.saturating_sub(1));
            let y = cut(y, scale_y).min(t.height.saturating_sub(1));
            let w = cut(w, scale_x).max(1).min(t.width.saturating_sub(x));
            let h = cut(h, scale_y).max(1).min(t.height.saturating_sub(y));
            if w == 0 || h == 0 {
                return None;
            }
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for row in y..y + h {
                let from = ((row * t.width + x) * 4) as usize;
                let to = from + (w * 4) as usize;
                rgba.extend_from_slice(t.rgba.get(from..to)?);
            }
            Some(images.add(Image::new(
                Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                rgba,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            )))
        });
        self.made.insert(index, made.clone());
        made
    }
}

/// Startup: read the archive.
pub fn start(mut commands: Commands, mut disc: ResMut<Disc>) {
    commands.insert_resource(Portraits::read(&mut disc));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_for_maps_created_ballers_to_icons_and_missing_to_none() {
        assert_eq!(sheet_for(37, 0), ICONS);
        assert_eq!(sheet_for(37, 6), ICONS + 6);
        assert_eq!(sheet_for(37, 99), ICONS + 6);
        assert_eq!(sheet_for(37, -1), ICONS);
        assert_eq!(sheet_for(5, 12), 12);
        assert_eq!(sheet_for(5, -1), NONE);
    }

    #[test]
    fn get_guards_overflowing_entry_range() {
        let mut images = Assets::<Image>::default();
        let mut portraits = Portraits {
            data: Vec::new(),
            entries: vec![(usize::MAX, 1)],
            made: HashMap::new(),
        };
        assert!(portraits.get(&mut images, 0).is_none());
    }
}
