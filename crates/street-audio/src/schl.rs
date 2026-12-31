//! SCHl streams: the front-end songs (`.ASF`), the in-game music segments
//! (`.MUS`), the crowd beds and calls (`.AST`) and the commentary clips
//! (`SPCHDATS.BIG`).
//!
//! A stream is a run of little-endian blocks, each `tag`, u32 size (header
//! included), payload:
//!
//! - `SCHl`: `PT` patch header (see [`crate::patch`]);
//! - `SCCl`: u32 count of data blocks;
//! - `SCDl`: u32 sample count, u32 offset per channel (from the end of the
//!   offsets), then each channel's XA history and frames;
//! - `SCLl`: loop marker (skipped);
//! - `SCEl`: end of stream.
//!
//! Files hold several streams back to back, each padded to 0x80 bytes.

use std::sync::Arc;

use street_assets::{Error, Result};

use crate::{
    Clip,
    adpcm::{EaXa, FRAME_SAMPLES},
    patch::{Codec, Patch},
};

/// One stream inside a file.
#[derive(Clone, Debug)]
pub struct Stream {
    pub patch: Patch,
    /// Offset of the `SCHl` block.
    pub start: usize,
    /// Offset of the first block after `SCHl`.
    pub blocks: usize,
    /// Offset just past `SCEl` (or the end of the data).
    pub end: usize,
}

fn u32_at(data: &[u8], pos: usize) -> Option<u32> {
    let end = pos.checked_add(4)?;
    Some(u32::from_le_bytes(data.get(pos..end)?.try_into().ok()?))
}

impl Stream {
    /// The stream whose `SCHl` block is at `start`.
    pub fn at(data: &[u8], start: usize) -> Result<Self> {
        let tag_end = start
            .checked_add(4)
            .ok_or_else(|| Error::Format(format!("SCHl block at {start:#x} overflows")))?;
        if data.get(start..tag_end) != Some(b"SCHl") {
            return Err(Error::Format(format!("no SCHl block at {start:#x}")));
        }
        let size = u32_at(data, tag_end)
            .ok_or_else(|| Error::Format(format!("SCHl block at {start:#x} cut short")))?
            as usize;
        if size < 8 {
            return Err(Error::Format(format!(
                "SCHl block at {start:#x} has size {size}"
            )));
        }
        let blocks = start
            .checked_add(size)
            .filter(|&end| end <= data.len())
            .ok_or_else(|| Error::Format(format!("SCHl block at {start:#x} cut short")))?;
        let payload_start = start
            .checked_add(8)
            .ok_or_else(|| Error::Format(format!("SCHl block at {start:#x} overflows")))?;
        let payload = data
            .get(payload_start..blocks)
            .ok_or_else(|| Error::Format(format!("SCHl block at {start:#x} cut short")))?;
        let (patch, _) = Patch::parse(payload)?;
        if patch.codec != Codec::EaXa {
            return Err(Error::Format("SCHl stream is not XA".into()));
        }
        let mut pos = blocks;
        while let Some(tag_end) = pos.checked_add(4) {
            let (Some(tag), Some(len)) = (data.get(pos..tag_end), u32_at(data, tag_end)) else {
                break;
            };
            if len < 8 {
                break;
            }
            let Some(next) = pos.checked_add(len as usize) else {
                break;
            };
            pos = next;
            if tag == b"SCEl" {
                break;
            }
        }
        Ok(Stream {
            patch,
            start,
            blocks,
            end: pos.min(data.len()),
        })
    }

    /// Decodes the whole stream.
    pub fn decode(&self, data: &[u8]) -> Clip {
        let mut reader = Reader::new(
            Arc::from(&data[self.start..self.end]),
            self.clone_at(0),
            false,
        );
        let ch = usize::from(self.patch.channels);
        let max_samples = self
            .end
            .saturating_sub(self.blocks)
            .saturating_div(15)
            .saturating_add(1)
            .saturating_mul(FRAME_SAMPLES)
            .saturating_mul(ch.max(1));
        let declared = (self.patch.samples as usize).saturating_mul(ch);
        let mut samples = Vec::with_capacity(declared.min(max_samples));
        samples.extend(&mut reader);
        Clip {
            rate: self.patch.rate,
            channels: self.patch.channels,
            samples,
            looping: self.patch.looping,
        }
    }

    /// This stream described relative to a copy of its bytes that starts at
    /// `start` (for [`Reader`] over a slice of the file).
    pub fn clone_at(&self, start: usize) -> Stream {
        Stream {
            patch: self.patch.clone(),
            start,
            blocks: self.blocks - self.start + start,
            end: self.end - self.start + start,
        }
    }
}

/// Every stream in a file, in order.
pub fn streams(data: &[u8]) -> Result<Vec<Stream>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos.checked_add(8).is_some_and(|e| e <= data.len()) {
        if &data[pos..pos + 4] == b"SCHl" {
            let s = Stream::at(data, pos)?;
            pos = s.end.max(pos + 8);
            out.push(s);
        } else {
            // Streams start on 16-byte boundaries after their padding.
            pos = (pos + 16) & !15;
        }
    }
    Ok(out)
}

/// Decodes a stream block by block as samples are read: interleaved `i16`,
/// optionally starting over at the end (for crowd beds and music).
pub struct Reader {
    data: Arc<[u8]>,
    stream: Stream,
    pos: usize,
    block: Vec<i16>,
    next: usize,
    looping: bool,
}

impl Reader {
    /// `data` holds the stream; `stream` must be relative to it.
    pub fn new(data: Arc<[u8]>, stream: Stream, looping: bool) -> Self {
        Reader {
            pos: stream.blocks,
            data,
            stream,
            block: Vec::new(),
            next: 0,
            looping,
        }
    }

    pub fn channels(&self) -> u16 {
        self.stream.patch.channels
    }

    pub fn rate(&self) -> u32 {
        self.stream.patch.rate
    }

    /// Decodes the next data block into `self.block`. False at the end.
    fn fill(&mut self) -> bool {
        let ch = self.stream.patch.channels as usize;
        if ch == 0 || ch > 8 {
            return false;
        }
        let data = &self.data;
        while self
            .pos
            .checked_add(8)
            .is_some_and(|e| e <= self.stream.end)
        {
            let tag = &data[self.pos..self.pos + 4];
            let len = u32_at(data, self.pos + 4).unwrap_or(0) as usize;
            if len < 8 {
                self.pos = self.stream.end;
                self.looping = false;
                return false;
            }
            let here = self.pos;
            let Some(next_pos) = here.checked_add(len) else {
                self.pos = self.stream.end;
                self.looping = false;
                return false;
            };
            self.pos = next_pos;
            if tag == b"SCEl" {
                break;
            }
            if tag != b"SCDl" {
                continue;
            }
            let Some(n) = u32_at(data, here + 8) else {
                self.pos = self.stream.end;
                self.looping = false;
                return false;
            };
            let n = n as usize;
            if n == 0 {
                continue;
            }
            let Some(base) = here.checked_add(12 + 4 * ch) else {
                self.pos = self.stream.end;
                self.looping = false;
                return false;
            };
            let end = next_pos.min(data.len()).min(self.stream.end);
            if base >= end {
                continue;
            }
            // Each EA-XA frame is at least 15 bytes (1 header + 14 nibble bytes)
            // for FRAME_SAMPLES samples; cap declared n across all channels so
            // aliased offsets cannot amplify memory allocation.
            let max_n = end
                .saturating_sub(base)
                .saturating_div(15)
                .saturating_add(1)
                .saturating_mul(FRAME_SAMPLES)
                / ch;
            if n > max_n {
                self.pos = self.stream.end;
                self.looping = false;
                return false;
            }
            let Some(total) = n.checked_mul(ch) else {
                self.pos = self.stream.end;
                self.looping = false;
                return false;
            };
            self.block.clear();
            self.block.resize(total, 0);
            for c in 0..ch {
                let Some(off) = u32_at(data, here + 12 + 4 * c) else {
                    return false;
                };
                let Some(start) = base.checked_add(off as usize) else {
                    continue;
                };
                let Some(chunk) = data.get(start..end) else {
                    continue;
                };
                let Some(mut dec) = EaXa::with_history(chunk) else {
                    continue;
                };
                let mut p = 4;
                let mut buf = [0i16; FRAME_SAMPLES];
                let mut i = 0;
                while i < n {
                    let Some(used) = dec.frame(&chunk[p.min(chunk.len())..], &mut buf) else {
                        break;
                    };
                    p += used;
                    for &s in buf.iter().take(n - i) {
                        self.block[i * ch + c] = s;
                        i += 1;
                    }
                }
            }
            self.next = 0;
            return true;
        }
        if self.looping {
            self.pos = self.stream.blocks;
            // Guard against a stream with no data blocks at all.
            return self.fill_once();
        }
        false
    }

    fn fill_once(&mut self) -> bool {
        self.looping = false;
        let ok = self.fill();
        self.looping = ok;
        ok
    }
}

impl Iterator for Reader {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        while self.next >= self.block.len() {
            if !self.fill() {
                return None;
            }
        }
        let s = self.block[self.next];
        self.next += 1;
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_schl_header_returns_format_error() {
        assert!(Stream::at(b"SCHl", 0).is_err());
        assert!(Stream::at(b"SCHl\x08\x00\x00", 0).is_err());
    }

    #[test]
    fn zero_channels_and_huge_sample_counts_terminate_without_oom() {
        let mut scdl = b"SCDl".to_vec();
        scdl.extend(32u32.to_le_bytes());
        scdl.extend(28u32.to_le_bytes());
        scdl.resize(32, 0);
        let patch = Patch {
            channels: 0,
            rate: 44100,
            samples: u32::MAX,
            codec: Codec::EaXa,
            looping: None,
            tags: Default::default(),
        };
        let stream = Stream {
            patch: patch.clone(),
            start: 0,
            blocks: 0,
            end: scdl.len(),
        };
        let mut reader = Reader::new(Arc::from(scdl.clone()), stream.clone(), true);
        assert_eq!(reader.next(), None);
        assert!(stream.decode(&scdl).samples.is_empty());

        let mut huge = b"SCDl".to_vec();
        huge.extend(24u32.to_le_bytes());
        huge.extend(u32::MAX.to_le_bytes());
        huge.resize(24, 0);
        let huge_stream = Stream {
            patch: Patch {
                channels: 1,
                ..patch
            },
            start: 0,
            blocks: 0,
            end: huge.len(),
        };
        let mut reader = Reader::new(Arc::from(huge.clone()), huge_stream.clone(), false);
        assert_eq!(reader.next(), None);
        assert!(huge_stream.decode(&huge).samples.is_empty());
    }

    #[test]
    fn schl_rejects_size_past_eof_and_stays_ended_after_bad_scdl() {
        // Declared SCHl size runs past data.len(), with a PT payload sitting after it.
        let mut bad = b"SCHl".to_vec();
        bad.extend(128u32.to_le_bytes());
        bad.extend([b'P', b'T', 5, 0, 0x85, 1, 0x10, 0xa0, 1, 0x0a, 0xff]);
        assert!(Stream::at(&bad, 0).is_err());

        // Short SCHl size must not let Patch::parse scan past block end into following bytes.
        let mut short = b"SCHl".to_vec();
        short.extend(12u32.to_le_bytes());
        short.extend([b'P', b'T', 5, 0, 0x85, 1, 0x10, 0xa0, 1, 0x0a, 0xff]);
        assert!(Stream::at(&short, 0).is_err());

        // Bad SCDl followed by a valid SCDl must stay permanently ended (even when looping).
        let mut data = Vec::new();
        // First SCDl: 8 channels, declares n larger than total budget / 8.
        data.extend(b"SCDl");
        data.extend(80u32.to_le_bytes());
        data.extend(200u32.to_le_bytes());
        data.resize(80, 0);
        // Valid-looking second SCDl after it.
        let second = data.len();
        data.extend(b"SCDl");
        data.extend(64u32.to_le_bytes());
        data.extend(1u32.to_le_bytes());
        data.resize(second + 64, 0);
        let s = Stream {
            patch: Patch {
                channels: 8,
                rate: 22050,
                samples: 10,
                codec: Codec::EaXa,
                looping: None,
                tags: Default::default(),
            },
            start: 0,
            blocks: 0,
            end: data.len(),
        };
        let mut reader = Reader::new(Arc::from(data), s, true);
        assert_eq!(reader.next(), None);
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn header_only_looping_schl_disables_looping_on_eof() {
        let header = b"SCHl\x08\x00\x00\x00".to_vec();
        let stream = Stream {
            patch: Patch {
                channels: 1,
                rate: 22050,
                samples: 0,
                codec: Codec::EaXa,
                looping: Some((0, 0)),
                tags: Default::default(),
            },
            start: 0,
            blocks: header.len(),
            end: header.len(),
        };
        let mut reader = Reader::new(Arc::from(header), stream, true);
        assert_eq!(reader.next(), None);
        assert!(!reader.looping);
        assert_eq!(reader.next(), None);
    }
}
