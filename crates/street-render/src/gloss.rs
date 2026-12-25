//! The players' gloss: the second pass the PS2's player microprograms draw.
//!
//! `Texture_ToonShade_Skin` (skin) and `Texture_ToonShade2_Skin` (clothes),
//! in `/XF/XF000007`, light nothing: every model's light block holds three
//! black lights and a white ambient, and its material (VU `0x79..0x7b`) a
//! diffuse of 0, an ambient of 128 and no emission, so the first pass is the
//! texture at vertex colour 0x80, as the GS dump of a played match shows on
//! every player strip. Each batch then draws again with the court's specular
//! map (`SpecularMap1` for skin, `SpecularMap2` for clothes;
//! [`street_assets::court::specular_maps`]) at vertex colour 0x7f:
//!
//! - the coordinate is a sphere map: the normal through the blended bone's
//!   model-view-projection rows, divided by the projection's diagonal (the
//!   view-space normal), `v = (0.49 x, -0.49 y, z)`, then `0.49 + 0.49 v / |v|`
//!   for s and t (instructions `0x0398..0x0498` set the constants, the
//!   vertex loop at `0x06f0` applies them);
//! - the blend (`GpState1`/`GpState2`, ALPHA_1 `A=Cd B=0 C=As D=Cs`) is
//!   `Cd * As / 128 + Cs` on the frame's 8-bit values, the texel modulated by
//!   0x7f, so a map's alpha above 0x80 brightens what is under it and its
//!   colour adds.
//!
//! [`GlossMaterial`] does both passes in one fragment: the unlit texture,
//! then that blend in display space. The coordinate is taken per fragment
//! from the interpolated normal, where the original interpolates the
//! vertices' coordinates (the rewrite's own, on triangles a few pixels wide).

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::{HashMap, HashSet},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};
use street_assets::court::SpecularMap;

/// The second pass's map, beside the first pass's [`StandardMaterial`].
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Gloss {
    #[texture(100)]
    #[sampler(101)]
    pub map: Handle<Image>,
    /// x: 1 for the ball's rigid program (`Texture_ToonShade3`), whose
    /// coordinate is the view normal's own `0.49 + 0.49 (x, -y)`, unnormalised.
    #[uniform(102)]
    pub rigid: Vec4,
}

impl MaterialExtension for Gloss {
    fn fragment_shader() -> ShaderRef {
        "embedded://street_render/gloss.wesl".into()
    }
}

pub type GlossMaterial = ExtendedMaterial<StandardMaterial, Gloss>;

/// The gloss materials made so far, by first-pass material and map.
type Made = HashMap<(AssetId<StandardMaterial>, u8), Handle<GlossMaterial>>;

/// The court's `SpecularMap1`, `2` and `3`, as images. Players and the ball
/// get their gloss while this resource exists.
#[derive(Resource, Clone, Debug)]
pub struct SpecularMaps(pub [Handle<Image>; 3]);

impl SpecularMaps {
    pub fn new(maps: &[SpecularMap; 3], images: &mut Assets<Image>) -> Self {
        Self(maps.each_ref().map(|m| images.add(image(m))))
    }
}

/// Which specular map a mesh's second pass samples (1 to 3,
/// `eagl::Mesh::specular`).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlossKind(pub u8);

/// A specular map as the GS samples it: the stored texels, unconverted (the
/// shader reads alpha past 0x80 and blends in display space).
pub fn image(map: &SpecularMap) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: map.width,
            height: map.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        map.texels.clone(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "gloss.wesl");
    app.add_plugins(MaterialPlugin::<GlossMaterial>::default())
        .add_systems(
            PostUpdate,
            (follow_maps, apply)
                .chain()
                .run_if(resource_exists::<SpecularMaps>),
        );
}

/// Gives each marked mesh its gloss material: its first pass's material and
/// the map of its kind, one material per pair.
fn apply(
    mut commands: Commands,
    maps: Res<SpecularMaps>,
    meshes: Query<(Entity, &GlossKind, &MeshMaterial3d<StandardMaterial>)>,
    active: Query<&MeshMaterial3d<GlossMaterial>>,
    standard: Res<Assets<StandardMaterial>>,
    mut glossy: ResMut<Assets<GlossMaterial>>,
    mut made: Local<Made>,
) {
    if maps.is_changed() {
        made.clear();
    } else {
        let in_use: HashSet<AssetId<GlossMaterial>> = active.iter().map(|m| m.0.id()).collect();
        let pending_bases: HashSet<AssetId<StandardMaterial>> =
            meshes.iter().map(|(_, _, m)| m.0.id()).collect();
        made.retain(|&(base_id, _), handle| {
            in_use.contains(&handle.id()) || pending_bases.contains(&base_id)
        });
    }
    for (entity, &GlossKind(kind), material) in &meshes {
        let Some(map) = kind.checked_sub(1).and_then(|k| maps.0.get(usize::from(k))) else {
            continue;
        };
        let Some(base) = standard.get(&material.0) else {
            continue;
        };
        let handle = made
            .entry((material.0.id(), kind))
            .or_insert_with(|| {
                glossy.add(GlossMaterial {
                    base: base.clone(),
                    extension: Gloss {
                        map: map.clone(),
                        rigid: Vec4::new(f32::from(u8::from(kind == 3)), 0.0, 0.0, 0.0),
                    },
                })
            })
            .clone();
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert(MeshMaterial3d(handle));
    }
}

/// A new court's maps replace the old ones in every gloss material.
fn follow_maps(
    maps: Res<SpecularMaps>,
    meshes: Query<(&GlossKind, &MeshMaterial3d<GlossMaterial>)>,
    mut glossy: ResMut<Assets<GlossMaterial>>,
) {
    if !maps.is_changed() {
        return;
    }
    for (&GlossKind(kind), material) in &meshes {
        let Some(map) = kind.checked_sub(1).and_then(|k| maps.0.get(usize::from(k))) else {
            continue;
        };
        if let Some(mut m) = glossy.get_mut(&material.0)
            && m.extension.map != *map
        {
            m.extension.map = map.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_specular_maps_invalidates_cached_gloss_materials() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<GlossMaterial>>()
            .add_systems(Update, (follow_maps, apply).chain());

        let (map_a, map_b, base) = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            let a = images.add(Image::default());
            let b = images.add(Image::default());
            let mut std_mats = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
            let base = std_mats.add(StandardMaterial::default());
            (a, b, base)
        };
        app.insert_resource(SpecularMaps([map_a.clone(), map_a.clone(), map_a.clone()]));
        let e1 = app
            .world_mut()
            .spawn((GlossKind(1), MeshMaterial3d(base.clone())))
            .id();
        app.update();
        let h1 = app
            .world()
            .get::<MeshMaterial3d<GlossMaterial>>(e1)
            .unwrap()
            .0
            .clone();
        assert_eq!(
            app.world()
                .resource::<Assets<GlossMaterial>>()
                .get(&h1)
                .unwrap()
                .extension
                .map,
            map_a
        );

        // New court installs new SpecularMaps and spawns a new entity using the same base material.
        app.insert_resource(SpecularMaps([map_b.clone(), map_b.clone(), map_b.clone()]));
        let e2 = app
            .world_mut()
            .spawn((GlossKind(1), MeshMaterial3d(base)))
            .id();
        app.update();
        let h2 = app
            .world()
            .get::<MeshMaterial3d<GlossMaterial>>(e2)
            .unwrap()
            .0
            .clone();
        assert_ne!(h1, h2);
        assert_eq!(
            app.world()
                .resource::<Assets<GlossMaterial>>()
                .get(&h2)
                .unwrap()
                .extension
                .map,
            map_b
        );
    }

    #[test]
    fn despawned_gloss_entities_evict_cached_materials() {
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<GlossMaterial>()
            .add_systems(Update, (follow_maps, apply).chain());

        let (map, base) = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            let map = images.add(Image::default());
            let mut std_mats = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
            let base = std_mats.add(StandardMaterial::default());
            (map, base)
        };
        app.insert_resource(SpecularMaps([map.clone(), map.clone(), map]));
        let entity = app
            .world_mut()
            .spawn((GlossKind(1), MeshMaterial3d(base)))
            .id();
        app.update();
        assert_eq!(app.world().resource::<Assets<GlossMaterial>>().len(), 1);

        app.world_mut().despawn(entity);
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Assets<GlossMaterial>>().len(), 0);
    }
}
