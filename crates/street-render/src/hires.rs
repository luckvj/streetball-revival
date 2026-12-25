//! HD texture packs: a Dolphin pack for the GameCube Vol. 2 (`GNZE69`), such
//! as the Legendary Edition's, standing in for the PS2 images (see
//! [`street_assets::hires`]).
//!
//! Set one at startup with [`set_pack`]; from then on [`convert::image`]
//! (players, jerseys, shoes, logos, courts) gives the pack's image wherever
//! it has one, and [`swap`], [`join`] and [`picture`] serve images made
//! outside it (portraits, backdrops, loading screens).
//!
//! [`convert::image`]: crate::convert::image

use std::{
    borrow::Cow,
    path::Path,
    sync::{Arc, RwLock},
};

use street_assets::{hires::Pack, ssh};

static PACK: RwLock<Option<Arc<Pack>>> = RwLock::new(None);

/// Uses the pack in `dir` (searched recursively, e.g. the Legendary
/// Edition's `User/Textures/GNZE69`) for every image made from now on.
/// Returns the pack, so the caller can report how much of it is used.
pub fn set_pack(dir: impl AsRef<Path>) -> street_assets::Result<Arc<Pack>> {
    let pack = Arc::new(Pack::open(dir)?);
    *PACK.write().unwrap_or_else(|e| e.into_inner()) = Some(pack.clone());
    Ok(pack)
}

/// Back to the disc's own images.
pub fn clear_pack() {
    *PACK.write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The pack in use, if any.
pub fn pack() -> Option<Arc<Pack>> {
    PACK.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `t`, or the pack's image for it.
pub fn swap(t: &ssh::Texture) -> Cow<'_, ssh::Texture> {
    match pack().and_then(|p| p.replace(t)) {
        Some(hd) => Cow::Owned(hd),
        None => Cow::Borrowed(t),
    }
}

const MAX_PICTURE_BYTES: usize = 256 << 20;

/// A picture the PS2 cuts into `strips` laid left to right (the front
/// end's backdrops), `width` × `height` of the PS2's pixels from the top
/// left, at the pack's resolution; `None` unless the pack has every strip.
pub fn join(strips: &[&ssh::Texture], width: u32, height: u32) -> Option<ssh::Texture> {
    let pack = pack()?;
    let hd: Vec<ssh::Texture> = strips
        .iter()
        .map(|t| pack.replace(t))
        .collect::<Option<_>>()?;
    join_strips(strips, &hd, width, height)
}

fn join_strips(
    strips: &[&ssh::Texture],
    hd: &[ssh::Texture],
    width: u32,
    height: u32,
) -> Option<ssh::Texture> {
    if strips.is_empty() || strips.len() != hd.len() || width == 0 || height == 0 {
        return None;
    }
    let first_src = strips[0];
    if first_src.height == 0 {
        return None;
    }
    // The pack's texels per PS2 pixel, from the first strip.
    let scale = u64::from(hd[0].height / first_src.height);
    if scale == 0 {
        return None;
    }
    let w = u64::from(width).checked_mul(scale)?;
    let h = u64::from(height).checked_mul(scale)?;
    let (w_u32, h_u32) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    let byte_len = usize::try_from(w.checked_mul(h)?.checked_mul(4)?).ok()?;
    if byte_len > MAX_PICTURE_BYTES {
        return None;
    }
    for t in hd {
        if t.width == 0 || t.height == 0 {
            return None;
        }
        let need = usize::try_from(
            u64::from(t.width)
                .checked_mul(u64::from(t.height))?
                .checked_mul(4)?,
        )
        .ok()?;
        if t.rgba.len() < need {
            return None;
        }
    }
    let mut rgba = vec![0u8; byte_len];
    let mut x0 = 0u64;
    for (t, s) in hd.iter().zip(strips) {
        if x0 >= w {
            break;
        }
        if s.height == 0 {
            return None;
        }
        // Each strip at the same scale (the pack's strips scale alike).
        let sw = u64::from(s.width).checked_mul(scale)?;
        let sh = u64::from(s.height).checked_mul(scale)?;
        let tw = u64::from(t.width);
        let th = u64::from(t.height);
        for y in 0..h.min(sh) {
            let sy = (y.checked_mul(th)? / sh) as usize;
            let row_src = sy * t.width as usize;
            let row_dst = (y * w + x0) as usize;
            for x in 0..sw.min(w.saturating_sub(x0)) {
                let sx = (x.checked_mul(tw)? / sw.max(1)) as usize;
                let from = (row_src + sx) * 4;
                let to = (row_dst + x as usize) * 4;
                rgba[to..to + 4].copy_from_slice(&t.rgba[from..from + 4]);
            }
        }
        x0 = x0.checked_add(sw)?;
    }
    Some(ssh::Texture {
        name: first_src.name.clone(),
        width: w_u32,
        height: h_u32,
        rgba,
        indices: None,
    })
}

/// The pack's whole loading screen for `/FE/XAFELOAD.BIN` entry `entry`,
/// given the PS2's (`original`, 640x512): at the pack's resolution, unless
/// the pack's is only a smaller copy of the same picture.
pub fn picture(entry: usize, original: &ssh::Texture) -> Option<ssh::Texture> {
    pack()?.picture_over(entry, original)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tex(width: u32, height: u32, rgba: Vec<u8>) -> ssh::Texture {
        ssh::Texture {
            name: "t".into(),
            width,
            height,
            rgba,
            indices: None,
        }
    }

    #[test]
    fn join_strips_rejects_truncated_zero_and_oversized_inputs() {
        let src = tex(4, 4, vec![0; 64]);
        let truncated = tex(4, 4, vec![0; 4]);
        assert!(join_strips(&[&src], &[truncated], 4, 4).is_none());

        let zero_w = tex(0, 4, Vec::new());
        assert!(join_strips(&[&src], &[zero_w], 4, 4).is_none());

        let huge_src = tex(320, 240, Vec::new());
        let huge_hd = tex(1, 240 * 256, Vec::new());
        assert!(join_strips(&[&huge_src], &[huge_hd], 320, 240).is_none());

        // Second strip past output width breaks early instead of failing.
        let s1 = tex(4, 4, vec![10; 64]);
        let s2 = tex(4, 4, vec![20; 64]);
        let hd1 = tex(4, 4, vec![10; 64]);
        let hd2 = tex(4, 4, vec![20; 64]);
        let joined = join_strips(&[&s1, &s2], &[hd1, hd2], 4, 4).unwrap();
        assert_eq!(joined.rgba, vec![10; 64]);
    }
}
