//! Sound banks: `BNKl` banks and the AEMS `.ABK` files that carry one.
//!
//! `BNKl`, u16 version (5), u16 sound count, u32 bank size, 8 bytes, then one
//! u32 per sound: the offset of its `PT` header from that u32 (0 = empty
//! slot). A sound's data offsets (tags 0x88, 0x89) count from the `BNKl`
//! tag. Channels are stored one after the other, each a complete mono stream
//! (XA frames without the history that SCHl blocks carry, or PS-ADPCM).
//!
//! An `.ABK` (`AB`, version 9) is an AEMS module bank: AEMS scripts (read
//! by [`crate::aems`]) and a `BNKl`, whose offset is the u32 at 0x1c. Sounds the scripts stream from the matching `.AST` are not in it;
//! `SPCH_PLY.ABK` streams everything and has no `BNKl` at all.

use street_assets::{Error, Result};

use crate::{
    Clip, adpcm,
    patch::{Codec, Patch},
};

pub struct Bank {
    data: Vec<u8>,
    /// Offset of the `BNKl` tag in `data`.
    base: usize,
    /// One entry per slot; `None` for an empty slot.
    pub sounds: Vec<Option<Patch>>,
}

impl Bank {
    /// Parses a bare `BNKl` bank or an `.ABK` file.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let base = if data.starts_with(b"BNKl") {
            0
        } else if data.starts_with(b"AB") {
            let at = data
                .get(0x1c..0x20)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
                .filter(|&o| {
                    o.checked_add(4)
                        .is_some_and(|end| data.get(o..end) == Some(b"BNKl"))
                });
            match at.or_else(|| find(&data, b"BNKl")) {
                Some(o) => o,
                // Every sound streams from the matching .AST (the player
                // speech bank, `SPCH_PLY.ABK`): an empty bank.
                None => {
                    return Ok(Bank {
                        data,
                        base: 0,
                        sounds: Vec::new(),
                    });
                }
            }
        } else {
            return Err(Error::Format("not a BNKl or ABK sound bank".into()));
        };
        let header_end = base
            .checked_add(8)
            .ok_or_else(|| Error::Format("BNKl header overflow".into()))?;
        let count = data
            .get(base + 6..header_end)
            .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
            .ok_or_else(|| Error::Format("BNKl header cut short".into()))?;
        let table_start = base
            .checked_add(0x14)
            .ok_or_else(|| Error::Format("BNKl offset table overflow".into()))?;
        let table_end = count
            .checked_mul(4)
            .and_then(|n| table_start.checked_add(n))
            .ok_or_else(|| Error::Format("BNKl offset table overflow".into()))?;
        if table_end > data.len() {
            return Err(Error::Format("BNKl offset table cut short".into()));
        }
        let mut sounds = Vec::with_capacity(count);
        for i in 0..count {
            let at = table_start + 4 * i;
            let rel = data
                .get(at..at + 4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
                .ok_or_else(|| Error::Format("BNKl offset table cut short".into()))?;
            sounds.push(if rel == 0 {
                None
            } else {
                let pt = at
                    .checked_add(rel)
                    .ok_or_else(|| Error::Format("BNKl sound offset overflow".into()))?;
                if pt >= data.len() {
                    return Err(Error::Format("BNKl sound offset past the end".into()));
                }
                Some(Patch::parse(&data[pt..])?.0)
            });
        }
        Ok(Bank { data, base, sounds })
    }

    pub fn len(&self) -> usize {
        self.sounds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sounds.is_empty()
    }

    /// Decodes sound `i`, interleaving its channels.
    pub fn clip(&self, i: usize) -> Result<Clip> {
        let p = self
            .sounds
            .get(i)
            .and_then(|s| s.as_ref())
            .ok_or_else(|| Error::NotFound(format!("bank sound {i}")))?;
        if p.channels == 0 || p.channels > 8 {
            return Err(Error::Format(format!(
                "bank sound {i} has invalid channel count {}",
                p.channels
            )));
        }
        let n = p.samples as usize;
        let frame_bytes = match p.codec {
            Codec::EaXa => adpcm::EA_XA_FRAME,
            Codec::Vag => adpcm::VAG_FRAME,
        };
        let total = n
            .checked_mul(usize::from(p.channels))
            .ok_or_else(|| Error::Format(format!("bank sound {i} sample buffer overflow")))?;
        if p.channels > 1 {
            let max_bank_samples = self
                .data
                .len()
                .saturating_sub(self.base)
                .saturating_div(frame_bytes)
                .saturating_add(2 * usize::from(p.channels))
                .saturating_mul(adpcm::FRAME_SAMPLES);
            if total > max_bank_samples {
                return Err(Error::Format(format!(
                    "bank sound {i} cumulative sample count {total} exceeds bank buffer"
                )));
            }
        }
        let mut chans = Vec::with_capacity(p.channels as usize);
        for c in 0..p.channels {
            let off = p.data_offset(c).ok_or_else(|| {
                Error::Format(format!("bank sound {i} has no data for channel {c}"))
            })?;
            let start = self
                .base
                .checked_add(off as usize)
                .ok_or_else(|| Error::Format(format!("bank sound {i} data offset overflow")))?;
            let data = self
                .data
                .get(start..)
                .ok_or_else(|| Error::Format(format!("bank sound {i} data past the end")))?;
            let max_samples = (data.len() / frame_bytes)
                .saturating_add(2)
                .saturating_mul(adpcm::FRAME_SAMPLES);
            if n > max_samples {
                return Err(Error::Format(format!(
                    "bank sound {i} sample count {n} exceeds buffer"
                )));
            }
            let mut s = match p.codec {
                Codec::EaXa => adpcm::ea_xa_bank(data, n),
                Codec::Vag => adpcm::vag(data, n),
            };
            // The last frame can run past the end of the file; pad it.
            s.resize(n, 0);
            chans.push(s);
        }
        let total = n
            .checked_mul(chans.len())
            .ok_or_else(|| Error::Format(format!("bank sound {i} sample buffer overflow")))?;
        let mut samples = Vec::with_capacity(total);
        for i in 0..n {
            for c in &chans {
                samples.push(c[i]);
            }
        }
        Ok(Clip {
            rate: p.rate,
            channels: p.channels,
            samples,
            looping: p.looping,
        })
    }
}

fn find(data: &[u8], tag: &[u8]) -> Option<usize> {
    data.windows(tag.len()).position(|w| w == tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rejects_offset_overflow_and_truncated_table() {
        let mut abk = vec![0u8; 0x20];
        abk[..2].copy_from_slice(b"AB");
        abk[0x1c..0x20].copy_from_slice(&u32::MAX.to_le_bytes());
        // No BNKl tag anywhere: treated as empty AST-only bank, without panic.
        assert!(Bank::parse(abk).unwrap().is_empty());

        let mut bnkl = vec![0u8; 0x18];
        bnkl[..4].copy_from_slice(b"BNKl");
        bnkl[6..8].copy_from_slice(&1u16.to_le_bytes());
        bnkl[0x14..0x18].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Bank::parse(bnkl).is_err());

        let mut huge_count = vec![0u8; 0x14];
        huge_count[..4].copy_from_slice(b"BNKl");
        huge_count[6..8].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Bank::parse(huge_count).is_err());
    }

    #[test]
    fn clip_rejects_huge_sample_count_and_invalid_channels() {
        let mut tags = std::collections::BTreeMap::new();
        tags.insert(0x88, 0);
        let patch = Patch {
            channels: 1,
            rate: 22050,
            samples: u32::MAX,
            codec: Codec::Vag,
            looping: None,
            tags,
        };
        let bank = Bank {
            data: vec![0u8; 32],
            base: 0,
            sounds: vec![Some(patch.clone())],
        };
        assert!(bank.clip(0).is_err());

        let mut bad_ch = patch;
        bad_ch.channels = 0;
        bad_ch.samples = 1;
        let bank = Bank {
            data: vec![0u8; 32],
            base: 0,
            sounds: vec![Some(bad_ch)],
        };
        assert!(bank.clip(0).is_err());
    }

    #[test]
    fn clip_rejects_aliased_multichannel_amplification() {
        let mut tags = std::collections::BTreeMap::new();
        for c in 0..8u8 {
            tags.insert(0x88 + c, 0);
        }
        // 160-byte bank fits 10 VAG frames (~336 samples with padding) once, not 8x.
        let patch = Patch {
            channels: 8,
            rate: 22050,
            samples: 336,
            codec: Codec::Vag,
            looping: None,
            tags,
        };
        let bank = Bank {
            data: vec![0u8; 160],
            base: 0,
            sounds: vec![Some(patch)],
        };
        assert!(bank.clip(0).is_err());
    }
}
