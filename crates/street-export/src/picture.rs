//! RGBA8 to PNG.

/// `rgba` (straight alpha, top row first) as a PNG file. Fully opaque
/// images are written as RGB.
pub fn encode(width: u32, height: u32, rgba: &[u8]) -> std::io::Result<Vec<u8>> {
    if width == 0 || height == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("invalid PNG dimensions {width}x{height}"),
        ));
    }
    let expected = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("PNG dimensions overflow {width}x{height}"),
            )
        })?;
    if rgba.len() != expected {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "PNG pixel buffer length {} does not match {width}x{height}x4 ({expected})",
                rgba.len()
            ),
        ));
    }
    let opaque = rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let data: Vec<u8> = if opaque {
        encoder.set_color(png::ColorType::Rgb);
        rgba.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect()
    } else {
        encoder.set_color(png::ColorType::Rgba);
        rgba.to_vec()
    };
    let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
    writer
        .write_image_data(&data)
        .map_err(std::io::Error::other)?;
    writer.finish().map_err(std::io::Error::other)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_a_png() {
        let png = super::encode(1, 1, &[1, 2, 3, 4]).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        assert!(super::encode(0, 1, &[]).is_err());
        assert!(super::encode(1, 0, &[]).is_err());
        assert!(super::encode(2, 2, &[0; 4]).is_err());
        assert!(super::encode(u32::MAX, u32::MAX, &[]).is_err());
    }
}
