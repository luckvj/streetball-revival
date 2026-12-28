//! Disc data to Bevy assets.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use street_assets::{eagl, ssh};

/// A decoded SSH image as a repeating, filtered sRGB texture (the HD
/// pack's image instead when one is set: [`crate::hires`]).
pub fn image(t: &ssh::Texture) -> Image {
    let t = crate::hires::swap(t);
    let mut image = Image::new(
        Extent3d {
            width: t.width,
            height: t.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        t.rgba.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// A texture for the 3D picture, read as the GS reads it: its stored values,
/// undecoded, which a [`crate::screen_fx::DisplaySpace`] camera works in.
/// Returns the alpha status of the image actually uploaded (after HD swap).
pub fn display_image_with_alpha(t: &ssh::Texture) -> (Image, bool) {
    let t = crate::hires::swap(t);
    let has_alpha = t.has_alpha();
    let mut image = Image::new(
        Extent3d {
            width: t.width,
            height: t.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        t.rgba.clone(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    (image, has_alpha)
}

/// A texture for the 3D picture, read as the GS reads it: its stored values,
/// undecoded, which a [`crate::screen_fx::DisplaySpace`] camera works in.
pub fn display_image(t: &ssh::Texture) -> Image {
    display_image_with_alpha(t).0
}

/// An EAGL mesh as a Bevy triangle list. `skinned` adds the joint attributes,
/// for meshes drawn with a [`SkinnedMesh`](bevy::mesh::skinning::SkinnedMesh).
pub fn mesh(m: &eagl::Mesh, skinned: bool) -> Mesh {
    // PS2 vertex colour 0x80 is 1.0; values above it brighten the texture.
    // The GS modulates the texel by it in its own (display) values,
    // `texel * colour >> 7`, which a DisplaySpace camera's pass does too.
    let colors: Vec<[f32; 4]> = m
        .colors
        .iter()
        .map(|c| {
            let k = |v: u8| f32::from(v) / 128.0;
            [k(c[0]), k(c[1]), k(c[2]), k(c[3]).min(1.0)]
        })
        .collect();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uvs.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(m.indices.clone()));
    if m.normals.len() == m.positions.len() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals.clone());
    }
    if skinned && m.joints.len() == m.positions.len() && m.weights.len() == m.positions.len() {
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(m.joints.clone()),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, m.weights.clone());
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_image_with_alpha_reports_texture_alpha() {
        let opaque = ssh::Texture {
            name: "opaque".into(),
            width: 1,
            height: 1,
            rgba: vec![10, 20, 30, 255],
            indices: None,
        };
        let alpha = ssh::Texture {
            name: "alpha".into(),
            width: 1,
            height: 1,
            rgba: vec![10, 20, 30, 0],
            indices: None,
        };
        let (img_o, has_o) = display_image_with_alpha(&opaque);
        let (img_a, has_a) = display_image_with_alpha(&alpha);
        assert_eq!(img_o.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert_eq!(img_a.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert!(!has_o);
        assert!(has_a);
    }
}
