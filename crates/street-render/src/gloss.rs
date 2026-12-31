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
//! [`GlossMaterial`] does both passes in one draw: the vertex shader
//! computes the sphere-map coordinate per vertex and lets the rasteriser
//! interpolate it across each triangle (matching the PS2 vertex loop), and
//! the fragment shader blends the unlit texture with the specular map in
//! display space.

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

const SHADER_PATH: &str = "embedded://street_render/gloss.wesl";

/// Sphere-map texture coordinate (`s`, `t`) from a view-space normal,
/// matching the PS2 vertex microprograms (`Texture_ToonShade_Skin` /
/// `Texture_ToonShade2_Skin` when `rigid` is `false`, `Texture_ToonShade3`
/// when `rigid` is `true`).
pub fn sphere_map_st(view_normal: Vec3, rigid: bool) -> Vec2 {
    if !view_normal.is_finite() {
        return Vec2::splat(0.49);
    }
    let v = Vec3::new(0.49 * view_normal.x, -0.49 * view_normal.y, view_normal.z);
    if rigid {
        Vec2::splat(0.49) + v.truncate()
    } else {
        let len_sq = v.dot(v);
        if !len_sq.is_finite() {
            return Vec2::splat(0.49);
        }
        Vec2::splat(0.49) + 0.49 * v.truncate() * len_sq.max(1e-12).sqrt().recip()
    }
}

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
    fn vertex_shader() -> ShaderRef {
        SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER_PATH.into()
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

    #[test]
    fn sphere_map_st_matches_skinned_and_rigid_formulas() {
        let approx = |a: Vec2, b: Vec2| (a - b).length() < 1e-6;

        // Forward-facing view normal maps to the centre (0.49, 0.49) for both modes.
        assert!(approx(sphere_map_st(Vec3::Z, false), Vec2::new(0.49, 0.49)));
        assert!(approx(sphere_map_st(Vec3::Z, true), Vec2::new(0.49, 0.49)));

        // Axis-aligned unit normals (+X -> (0.98, 0.49), +Y -> (0.49, 0.0) since t flips y).
        assert!(approx(sphere_map_st(Vec3::X, false), Vec2::new(0.98, 0.49)));
        assert!(approx(sphere_map_st(Vec3::X, true), Vec2::new(0.98, 0.49)));
        assert!(approx(sphere_map_st(Vec3::Y, false), Vec2::new(0.49, 0.0)));
        assert!(approx(sphere_map_st(Vec3::Y, true), Vec2::new(0.49, 0.0)));

        // Unnormalised (2, 0, 0): skinned normalises v to 0.98, rigid stays unnormalised at 1.47.
        assert!(approx(
            sphere_map_st(Vec3::new(2.0, 0.0, 0.0), false),
            Vec2::new(0.98, 0.49)
        ));
        assert!(approx(
            sphere_map_st(Vec3::new(2.0, 0.0, 0.0), true),
            Vec2::new(1.47, 0.49)
        ));

        // Oblique unit normal diverges between skinned (normalises scaled v) and rigid.
        let oblique = Vec3::new(0.6, 0.0, 0.8);
        let expected_rigid = Vec2::new(0.49 + 0.49 * 0.6, 0.49);
        let v = Vec3::new(0.49 * 0.6, 0.0, 0.8);
        let expected_skinned = Vec2::new(0.49 + 0.49 * v.x / v.length(), 0.49);
        assert!(approx(sphere_map_st(oblique, true), expected_rigid));
        assert!(approx(sphere_map_st(oblique, false), expected_skinned));
        assert!((expected_rigid.x - expected_skinned.x).abs() > 0.1);
    }

    #[test]
    fn sphere_map_st_handles_zero_and_non_finite_normals() {
        let center = Vec2::splat(0.49);
        assert_eq!(sphere_map_st(Vec3::ZERO, false), center);
        assert_eq!(sphere_map_st(Vec3::ZERO, true), center);

        for bad in [
            Vec3::NAN,
            Vec3::new(f32::NAN, 0.0, 1.0),
            Vec3::new(f32::INFINITY, 0.0, 0.0),
            Vec3::new(0.0, f32::NEG_INFINITY, 1.0),
        ] {
            assert_eq!(sphere_map_st(bad, false), center);
            assert_eq!(sphere_map_st(bad, true), center);
        }
    }

    #[test]
    fn gloss_vertex_and_fragment_shaders_share_embedded_asset() {
        let vert = Gloss::vertex_shader();
        let frag = Gloss::fragment_shader();
        assert!(matches!(
            (&vert, &frag),
            (ShaderRef::Path(vp), ShaderRef::Path(fp))
                if vp == fp && vp.to_string() == SHADER_PATH
        ));

        let mat_vert = <GlossMaterial as Material>::vertex_shader();
        let mat_frag = <GlossMaterial as Material>::fragment_shader();
        assert!(matches!(
            (&mat_vert, &mat_frag),
            (ShaderRef::Path(vp), ShaderRef::Path(fp))
                if vp == fp && vp.to_string() == SHADER_PATH
        ));
    }

    #[test]
    fn gloss_wesl_compiles_for_rigid_and_skinned_variants() {
        use bevy::{
            render::{RenderPlugin, settings::WgpuSettings},
            shader::{Shader, ShaderCache, ShaderCacheError, ShaderCacheSource, ShaderDefVal},
            window::ExitCondition,
        };

        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            bevy::time::TimePlugin,
            TransformPlugin,
            AssetPlugin::default(),
            WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            },
            RenderPlugin {
                render_creation: WgpuSettings {
                    backends: None,
                    ..default()
                }
                .into(),
                ..default()
            },
            ImagePlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::camera::CameraPlugin,
            bevy::gizmos::GizmoPlugin,
            bevy::light::LightPlugin,
            bevy::core_pipeline::CorePipelinePlugin,
            bevy::pbr::PbrPlugin {
                gltf_enable_standard_materials: false,
                ..default()
            },
        ));
        plugin(&mut app);
        app.finish();
        app.cleanup();

        let gloss_handle: Handle<Shader> = app.world().resource::<AssetServer>().load(SHADER_PATH);
        let base_defs = || {
            vec![
                ShaderDefVal::from("MESH_PIPELINE"),
                ShaderDefVal::from("VERTEX_OUTPUT_INSTANCE_INDEX"),
                ShaderDefVal::from("VERTEX_POSITIONS"),
                ShaderDefVal::from("VERTEX_NORMALS"),
                ShaderDefVal::from("VERTEX_UVS"),
                ShaderDefVal::from("VERTEX_UVS_A"),
                ShaderDefVal::from("VERTEX_COLORS"),
                ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 3),
                ShaderDefVal::Int("SCREEN_SPACE_SPECULAR_TRANSMISSION_BLUR_TAPS".into(), 8),
                ShaderDefVal::UInt("AVAILABLE_STORAGE_BUFFER_BINDINGS".into(), 8),
                ShaderDefVal::Bool("AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3".into(), true),
                ShaderDefVal::Bool("AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_6".into(), true),
            ]
        };

        let mut cache = ShaderCache::new((), |_, source, _| match source {
            ShaderCacheSource::Wgsl(wgsl) => Ok(wgsl),
            ShaderCacheSource::SpirV(_) => panic!("expected WGSL output"),
        });

        let mut rigid_wgsl = None;
        let mut last_err = None;
        for _ in 0..100 {
            app.update();
            let shaders = app.world().resource::<Assets<Shader>>();
            for (id, shader) in shaders.iter() {
                cache.set_shader(id, shader.clone());
            }
            if shaders.contains(&gloss_handle) {
                match cache.get(0, gloss_handle.id(), &base_defs()) {
                    Ok(wgsl) => {
                        rigid_wgsl = Some(wgsl);
                        break;
                    }
                    Err(ShaderCacheError::ShaderImportNotYetAvailable) => {
                        last_err = Some("ShaderImportNotYetAvailable".to_string());
                    }
                    Err(err) => panic!("rigid gloss.wesl failed to compile: {err}"),
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        // Rigid (e.g. ball)
        let rigid_wgsl = rigid_wgsl.unwrap_or_else(|| {
            panic!(
                "embedded gloss.wesl and Bevy shader imports should load (last_err={last_err:?})"
            )
        });
        assert!(rigid_wgsl.contains("@vertex"));
        assert!(rigid_wgsl.contains("@fragment"));
        assert!(rigid_wgsl.contains("gloss_st"));

        // Skinned (e.g. players, storage buffer skins)
        let mut skinned_defs = base_defs();
        skinned_defs.push(ShaderDefVal::from("SKINNED"));
        let skinned_wgsl = cache
            .get(1, gloss_handle.id(), &skinned_defs)
            .expect("skinned gloss.wesl should compile");
        assert!(skinned_wgsl.contains("@vertex"));
        assert!(skinned_wgsl.contains("@fragment"));

        // Skinned with uniform buffer skins + morph targets + visibility range dither
        // + alpha-mask discard + secondary UVs + tangents + compressed vertex attributes
        let mut full_defs = base_defs();
        full_defs.push(ShaderDefVal::from("SKINNED"));
        full_defs.push(ShaderDefVal::from("SKINS_USE_UNIFORM_BUFFERS"));
        full_defs.push(ShaderDefVal::from("MORPH_TARGETS"));
        full_defs.push(ShaderDefVal::from("VISIBILITY_RANGE_DITHER"));
        full_defs.push(ShaderDefVal::from("MAY_DISCARD"));
        full_defs.push(ShaderDefVal::from("VERTEX_UVS_B"));
        full_defs.push(ShaderDefVal::from("VERTEX_TANGENTS"));
        full_defs.push(ShaderDefVal::from("VERTEX_POSITIONS_COMPRESSED"));
        full_defs.push(ShaderDefVal::from("VERTEX_NORMALS_COMPRESSED"));
        let _full_wgsl = cache
            .get(2, gloss_handle.id(), &full_defs)
            .expect("skinned+morph+dither+compressed gloss.wesl should compile");

        // Mesh without VERTEX_NORMALS
        let no_normals_defs: Vec<_> = base_defs()
            .into_iter()
            .filter(|d| !matches!(d, ShaderDefVal::Bool(k, _) if k == "VERTEX_NORMALS"))
            .collect();
        let _no_normals_wgsl = cache
            .get(3, gloss_handle.id(), &no_normals_defs)
            .expect("no-normals gloss.wesl should compile");
    }
}
