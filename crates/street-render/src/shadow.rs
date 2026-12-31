//! Players' shadows, the way the game draws them: the skinned body flattened
//! onto the floor along the court's sun (`SUN_DIRECTION` in `/COURTFX`) and
//! filled with the court's `SHADOW_COLOUR` (the game's `ArbitraryShadow`
//! microprogram does this projection on VU1).
//!
//! The body is skinned on the CPU each frame (a few thousand vertices a
//! player) and projected to the floor. Where the body overlaps itself in the
//! projection, a plain transparent mesh would darken twice; the PS2 avoids
//! that with its destination-alpha test. Here the shadow writes depth and
//! every triangle sits a hair lower than the one before it, so a later
//! triangle never draws over an earlier one: one coat of shadow per pixel.
//!
//! Insert a [`ShadowStyle`] resource to turn shadows on; players spawned by
//! [`crate::player::spawn`] carry a [`ShadowSource`] and get theirs on the
//! next frame.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
};

use crate::animation::Rig;
use crate::court::BoneMove;

/// `Transparent3d` CPU sort bands for floor-level overlays (drawn after court
/// ground layers at `-3500..` and before shadows at `-1000.0`).
pub const FLOOR_OVERLAY_DISC_BIAS: f32 = -2800.0;
pub const FLOOR_OVERLAY_STAR_BIAS: f32 = -2600.0;
pub const FLOOR_OVERLAY_RING_BIAS: f32 = -2400.0;
pub const FLOOR_OVERLAY_DOT_BIAS: f32 = -2200.0;
/// `Transparent3d` CPU sort band for shadows (after floor overlays, before
/// scene transparents at `0.0`).
pub const SHADOW_SORT_BIAS: f32 = -1000.0;

/// Floor-level overlay layer, determining its `Transparent3d` sort band.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloorOverlayBand {
    /// Team backing disc (`-2800.0`).
    Disc,
    /// Team star (`-2600.0`).
    Star,
    /// Player 4-quadrant ring (`-2400.0`).
    Ring,
    /// Shot-range center dot (`-2200.0`).
    Dot,
}

impl FloorOverlayBand {
    pub const fn depth_bias(self) -> f32 {
        match self {
            Self::Disc => FLOOR_OVERLAY_DISC_BIAS,
            Self::Star => FLOOR_OVERLAY_STAR_BIAS,
            Self::Ring => FLOOR_OVERLAY_RING_BIAS,
            Self::Dot => FLOOR_OVERLAY_DOT_BIAS,
        }
    }
}

/// Extension for floor-level transparent overlays (disc/star/ring/dot
/// indicators) that uses `StandardMaterial::depth_bias` purely as a
/// `Transparent3d` CPU sort band while resetting hardware
/// `depth_stencil.bias.constant = 0` after `StandardMaterial::specialize`.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct FloorOverlay {}

fn apply_floor_overlay_depth(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(depth) = descriptor.depth_stencil.as_mut() {
        depth.bias.constant = 0;
    }
}

impl MaterialExtension for FloorOverlay {
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        apply_floor_overlay_depth(descriptor);
        Ok(())
    }
}

pub type FloorOverlayMaterial = ExtendedMaterial<StandardMaterial, FloorOverlay>;

/// Builds a [`FloorOverlayMaterial`] in `band`'s `Transparent3d` sort band
/// (`-2800 / -2600 / -2400 / -2200`) with hardware `depth_stencil.bias.constant = 0`.
pub fn floor_overlay_material(
    mut base: StandardMaterial,
    band: FloorOverlayBand,
) -> FloorOverlayMaterial {
    base.depth_bias = band.depth_bias();
    FloorOverlayMaterial {
        base,
        extension: FloorOverlay {},
    }
}

/// Where shadows fall and their colour: from the court's effects script.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ShadowStyle {
    /// The light's direction (pointing down, towards the floor).
    pub direction: Vec3,
    /// RGBA as the PS2 takes it (gamma space, 0..1); alpha is the opacity.
    pub colour: [f32; 4],
    /// Height of the floor the shadows lie on.
    pub floor: f32,
}

impl ShadowStyle {
    /// The colour as the GS draws it, in its own values (for a
    /// [`crate::screen_fx::DisplaySpace`] camera): each channel's byte
    /// `c * 255`, and the alpha's byte halved (`a * 255 >> 1`, 0x80 opaque),
    /// so Forest's `0.10 0.10 0.15 0.75` is the GS dump's `0x19 0x19 0x26`
    /// at alpha 0x5f, blended `(Cs - Cd) * As >> 7 + Cd`.
    pub fn gs_colour(&self) -> Color {
        let [r, g, b, a] = self.colour.map(|c| c.clamp(0.0, 1.0));
        let byte = |c: f32| (c * 255.0).floor();
        Color::linear_rgba(
            byte(r) / 255.0,
            byte(g) / 255.0,
            byte(b) / 255.0,
            (byte(a) / 2.0).floor() / 128.0,
        )
    }
}

impl ShadowStyle {
    /// From a court's `SUN_DIRECTION` and `SHADOW_COLOUR`.
    pub fn from_court(fx: &street_assets::courtfx::CourtFx) -> Self {
        let mut direction = Vec3::from_array(fx.sun_direction).normalize_or(Vec3::NEG_Y);
        // A sun at or below the horizon would throw shadows to infinity.
        if direction.y > -0.2 {
            direction.y = -0.2;
            direction = direction.normalize();
        }
        Self {
            direction,
            colour: fx.shadow_colour,
            floor: 0.0,
        }
    }
}

/// 5-bone hoop deformation state for hoop shadow casters (`<court>d` side 0,
/// `<court>b` side 1), matching [`crate::court::HoopSkin`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoopShadow {
    pub side: usize,
    pub moves: [BoneMove; 5],
}

/// A skinned body to cast a shadow: every vertex of the shown meshes, one
/// copy per triangle corner (so each triangle can sit at its own height).
#[derive(Component, Clone)]
pub struct ShadowSource {
    pub positions: Vec<Vec3>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub inverse_bind: Vec<Mat4>,
    /// No skeleton: the vertices follow the entity's own transform (the ball).
    pub rigid: bool,
    /// Optional 5-bone hoop deformation (`<court>d`, `<court>b`).
    pub hoop: Option<HoopShadow>,
    /// The shadow mesh, once spawned.
    pub mesh: Option<Handle<Mesh>>,
}

impl ShadowSource {
    /// Gathers the triangles of `meshes` (skinned meshes only).
    pub fn new<'a>(
        meshes: impl IntoIterator<Item = &'a street_assets::eagl::Mesh>,
        inverse_bind: Vec<Mat4>,
    ) -> Self {
        let mut s = ShadowSource {
            positions: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            inverse_bind,
            rigid: false,
            hoop: None,
            mesh: None,
        };
        for m in meshes {
            if m.joints.len() != m.positions.len() || m.weights.len() != m.positions.len() {
                continue;
            }
            for &i in &m.indices {
                let i = i as usize;
                if i >= m.positions.len() {
                    continue;
                }
                s.positions.push(Vec3::from_array(m.positions[i]));
                s.joints.push(m.joints[i]);
                s.weights.push(m.weights[i]);
            }
        }
        s
    }

    /// Gathers the triangles of `meshes` as they are (the ball); the entity's
    /// transform places them.
    pub fn rigid<'a>(meshes: impl IntoIterator<Item = &'a street_assets::eagl::Mesh>) -> Self {
        let mut s = ShadowSource {
            positions: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            inverse_bind: Vec::new(),
            rigid: true,
            hoop: None,
            mesh: None,
        };
        for m in meshes {
            s.positions.extend(
                m.indices
                    .iter()
                    .filter_map(|&i| m.positions.get(i as usize).copied().map(Vec3::from_array)),
            );
        }
        s
    }

    /// Gathers the triangles of a hoop model (`<court>d` side 0, `<court>b`
    /// side 1) for 5-bone deformation via [`Self::pose_hoop`]. Unskinned sub-meshes
    /// ride bone 0 (the stationary root).
    pub fn hoop<'a>(
        side: usize,
        meshes: impl IntoIterator<Item = &'a street_assets::eagl::Mesh>,
    ) -> Self {
        let mut s = ShadowSource {
            positions: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            inverse_bind: Vec::new(),
            rigid: false,
            hoop: Some(HoopShadow {
                side,
                moves: [BoneMove::STILL; 5],
            }),
            mesh: None,
        };
        for m in meshes {
            let skinned =
                m.joints.len() == m.positions.len() && m.weights.len() == m.positions.len();
            for &i in &m.indices {
                let i = i as usize;
                let Some(&pos) = m.positions.get(i) else {
                    continue;
                };
                s.positions.push(Vec3::from_array(pos));
                if skinned {
                    s.joints.push(m.joints[i]);
                    s.weights.push(m.weights[i]);
                } else {
                    s.joints.push([0; 4]);
                    s.weights.push([1.0, 0.0, 0.0, 0.0]);
                }
            }
        }
        s
    }

    /// Hoop side (`0` for `-x`, `1` for `+x`) if this shadow caster deforms as a hoop.
    pub fn hoop_side(&self) -> Option<usize> {
        self.hoop.map(|h| h.side)
    }

    /// Updates the 5 bone moves for a hoop shadow caster (in the hoop model's space).
    pub fn pose_hoop(&mut self, moves: [BoneMove; 5]) {
        if let Some(hoop) = &mut self.hoop {
            hoop.moves = moves;
        }
    }
}

/// A transparent material that still writes depth (see the module docs) while
/// keeping hardware `depth_stencil.bias.constant = 0` so `base.depth_bias`
/// (`-1000.0`) acts solely as a `Transparent3d` CPU sort bucket.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct WritesDepth {}

fn apply_shadow_depth(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(depth) = descriptor.depth_stencil.as_mut() {
        depth.depth_write_enabled = Some(true);
        depth.bias.constant = 0;
    }
}

impl MaterialExtension for WritesDepth {
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        apply_shadow_depth(descriptor);
        Ok(())
    }
}

pub type ShadowMaterial = ExtendedMaterial<StandardMaterial, WritesDepth>;

/// Height step between consecutive shadow triangles (court units). It must
/// survive the depth buffer at the camera's distance (a 32-bit reversed depth
/// resolves about 1e-5 units there); 6,000 triangles stack 0.18 units high,
/// which nobody sees.
const LAYER: f32 = 3.0e-5;
/// The shadow floats this far above the floor.
const LIFT: f32 = 0.03;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<ShadowMaterial>::default(),
        MaterialPlugin::<FloorOverlayMaterial>::default(),
    ))
    .add_systems(
        PostUpdate,
        (attach, project)
            .chain()
            .after(TransformSystems::Propagate)
            .run_if(resource_exists::<ShadowStyle>),
    );
}

fn attach(
    mut commands: Commands,
    style: Res<ShadowStyle>,
    mut sources: Query<(Entity, &mut ShadowSource), Added<ShadowSource>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ShadowMaterial>>,
    mut cached: Local<Option<([u32; 4], Handle<ShadowMaterial>)>>,
) {
    if sources.is_empty() {
        return;
    }
    let key = style.colour.map(f32::to_bits);
    let material = match cached.as_ref() {
        Some((k, h)) if *k == key && materials.contains(h) => h.clone(),
        _ => {
            let h = materials.add(ShadowMaterial {
                base: StandardMaterial {
                    base_color: style.gs_colour(),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    double_sided: true,
                    depth_bias: SHADOW_SORT_BIAS,
                    ..default()
                },
                extension: WritesDepth {},
            });
            *cached = Some((key, h.clone()));
            h
        }
    };
    for (entity, mut source) in &mut sources {
        let mesh = meshes.add(
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_POSITION,
                vec![[0.0f32; 3]; source.positions.len()],
            )
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_NORMAL,
                vec![[0.0f32, 1.0, 0.0]; source.positions.len()],
            ),
        );
        source.mesh = Some(mesh.clone());
        let shadow = commands
            .spawn((
                Name::new("shadow"),
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                // Place the shadow's sort origin at `LIFT` (matching its lowest
                // projected vertex) so floor-level transparent overlays below
                // `LIFT` (such as under-foot player indicators) draw before the
                // shadow writes depth.
                Transform::from_xyz(0.0, LIFT, 0.0),
                NoFrustumCulling,
            ))
            .id();
        commands.entity(entity).add_child(shadow);
    }
}

/// Skins every shadow on the CPU and lays it on the floor.
fn project(
    style: Res<ShadowStyle>,
    sources: Query<(
        &ShadowSource,
        Option<&Rig>,
        &GlobalTransform,
        &InheritedVisibility,
    )>,
    joints: Query<&GlobalTransform>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let d = style.direction;
    if !d.is_finite() {
        return;
    }
    let denom = (-d.y).max(0.2);
    let base_y = style.floor + LIFT;
    for (source, rig, root, visible) in &sources {
        let Some(handle) = &source.mesh else { continue };
        if !visible.get() {
            continue;
        }
        let skin: Vec<Mat4> = match rig {
            Some(rig) if !source.rigid && source.hoop.is_none() => rig
                .joints
                .iter()
                .zip(&source.inverse_bind)
                .map(|(&j, inv)| {
                    joints
                        .get(j)
                        .map_or(Mat4::IDENTITY, |g| g.to_matrix() * *inv)
                })
                .collect(),
            _ => Vec::new(),
        };
        let root_matrix = root.to_matrix();
        // The shadow is the root's child offset by `(0, LIFT, 0)`: express
        // projected world vertices in the shadow child's local space.
        let to_local = (root_matrix * Mat4::from_translation(Vec3::Y * LIFT)).inverse();
        if !to_local.is_finite() {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(handle) else {
            continue;
        };
        let mut out = Vec::with_capacity(source.positions.len());
        let tris = source.positions.len() / 3;
        let none = [[0u16; 4]];
        let zero = [[0f32; 4]];
        let (joints_of, weights_of): (&[[u16; 4]], &[[f32; 4]]) = if source.rigid {
            (&none, &zero)
        } else {
            (&source.joints, &source.weights)
        };
        for (k, p) in source.positions.iter().enumerate() {
            let j = joints_of
                .get(k)
                .or_else(|| joints_of.last())
                .copied()
                .unwrap_or([0; 4]);
            let w = weights_of
                .get(k)
                .or_else(|| weights_of.last())
                .copied()
                .unwrap_or([0.0; 4]);
            let mut world = Vec3::ZERO;
            if source.rigid {
                world = root_matrix.transform_point3(*p);
            } else if let Some(hoop) = source.hoop {
                let mut local = Vec3::ZERO;
                let mut total_w = 0.0;
                for (b, weight) in j.iter().zip(w) {
                    if weight > 0.0 {
                        local += weight * hoop.moves[usize::from(*b).min(4)].apply(*p);
                        total_w += weight;
                    }
                }
                if total_w <= 0.0 {
                    local = *p;
                }
                world = root_matrix.transform_point3(local);
            } else {
                for n in 0..4 {
                    if w[n] > 0.0
                        && let Some(m) = skin.get(j[n] as usize)
                    {
                        world += m.transform_point3(*p) * w[n];
                    }
                }
            }
            // Along the light to the floor; earlier triangles a hair higher.
            let height = base_y + (tris - k / 3) as f32 * LAYER;
            let t = ((world.y - base_y) / denom).max(0.0);
            let flat = Vec3::new(world.x + d.x * t, height, world.z + d.z * t);
            out.push(to_local.transform_point3(flat).to_array());
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_takes_the_gs_dumps_bytes() {
        // Forest's SHADOW_COLOUR 0.10 0.10 0.15 0.75: the played match's GS
        // dump draws its shadows at 0x19 0x19 0x26, alpha 0x5f.
        let style = ShadowStyle {
            direction: Vec3::NEG_Y,
            colour: [0.10, 0.10, 0.15, 0.75],
            floor: 0.0,
        };
        let c = style.gs_colour().to_linear();
        let bytes = [
            c.red * 255.0,
            c.green * 255.0,
            c.blue * 255.0,
            c.alpha * 128.0,
        ];
        assert_eq!(bytes.map(f32::round), [25.0, 25.0, 38.0, 95.0]);
    }

    #[test]
    fn native_arbitrary_shadow_plane_projection_matches_formula() {
        let sun_dir = Vec3::new(0.0, -20.0, -12.0).normalize();
        let floor = 0.0;
        let p = Vec3::new(5.0, 10.0, -3.0);
        let t = (p.y - floor) / -sun_dir.y;
        let proj = Vec3::new(p.x + sun_dir.x * t, floor, p.z + sun_dir.z * t);
        assert!((proj.y - floor).abs() < 1e-6);
        assert!((proj.x - p.x).abs() < 1e-6);
        assert!(proj.z < p.z);
    }

    #[test]
    fn attach_requires_shadow_style_and_shadow_source() {
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<ShadowMaterial>()
            .add_systems(Update, attach.run_if(resource_exists::<ShadowStyle>));
        let source = || ShadowSource {
            positions: vec![Vec3::ZERO; 3],
            joints: vec![[0; 4]; 3],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
            inverse_bind: Vec::new(),
            rigid: true,
            hoop: None,
            mesh: None,
        };
        // Without ShadowStyle, no shadow child is attached.
        let unstyled = app.world_mut().spawn(source()).id();
        app.update();
        assert!(app.world().get::<Children>(unstyled).is_none());
        // With ShadowStyle, only entities retaining ShadowSource get a shadow child.
        app.insert_resource(ShadowStyle {
            direction: Vec3::NEG_Y,
            colour: [0.1, 0.1, 0.1, 0.5],
            floor: 0.0,
        });
        let kept = app.world_mut().spawn(source()).id();
        let stripped = app.world_mut().spawn(source()).id();
        app.world_mut()
            .entity_mut(stripped)
            .remove::<ShadowSource>();
        app.update();
        assert_eq!(app.world().get::<Children>(kept).map(|c| c.len()), Some(1));
        assert!(app.world().get::<Children>(stripped).is_none());
    }

    #[test]
    fn shadow_source_and_projection_handle_empty_weights_oob_and_flat_sun() {
        let bad_skinned = street_assets::eagl::Mesh {
            group: None,
            texture: None,
            positions: vec![[0.0; 3]],
            uvs: Vec::new(),
            colors: Vec::new(),
            normals: Vec::new(),
            joints: vec![[0; 4]],
            weights: Vec::new(),
            sources: Vec::new(),
            indices: vec![0, 99],
            specular: 0,
        };
        assert!(
            ShadowSource::new([&bad_skinned], Vec::new())
                .positions
                .is_empty()
        );
        assert_eq!(ShadowSource::rigid([&bad_skinned]).positions.len(), 1);

        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<ShadowMaterial>()
            .insert_resource(ShadowStyle {
                direction: Vec3::new(0.98, -0.2, 0.0).normalize(),
                colour: [0.1, 0.1, 0.1, 0.5],
                floor: 0.0,
            })
            .add_systems(Update, (attach, project).chain());
        let entity = app
            .world_mut()
            .spawn((
                ShadowSource {
                    positions: vec![Vec3::ZERO; 3],
                    joints: Vec::new(),
                    weights: Vec::new(),
                    inverse_bind: Vec::new(),
                    rigid: false,
                    hoop: None,
                    mesh: None,
                },
                GlobalTransform::IDENTITY,
                InheritedVisibility::VISIBLE,
            ))
            .id();
        app.update();
        let mesh_h = app
            .world()
            .get::<ShadowSource>(entity)
            .unwrap()
            .mesh
            .clone()
            .unwrap();
        let verts = app
            .world()
            .resource::<Assets<Mesh>>()
            .get(&mesh_h)
            .unwrap()
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(
            verts
                .iter()
                .all(|v| v[0] >= 0.0 && v.iter().all(|c| c.is_finite()))
        );

        // Zero vertical sun component stays finite instead of dividing by zero.
        app.insert_resource(ShadowStyle {
            direction: Vec3::new(1.0, 0.0, 0.0),
            colour: [0.1, 0.1, 0.1, 0.5],
            floor: 0.0,
        });
        app.update();
        let verts = app
            .world()
            .resource::<Assets<Mesh>>()
            .get(&mesh_h)
            .unwrap()
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(verts.iter().all(|v| v.iter().all(|c| c.is_finite())));

        // Singular zero-scale root leaves vertices finite, and a second source
        // spawned on a later frame reuses the cached ShadowMaterial.
        let second = app
            .world_mut()
            .spawn((
                ShadowSource {
                    positions: vec![Vec3::ZERO; 3],
                    joints: Vec::new(),
                    weights: Vec::new(),
                    inverse_bind: Vec::new(),
                    rigid: true,
                    hoop: None,
                    mesh: None,
                },
                GlobalTransform::from(Transform::from_scale(Vec3::ZERO)),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        app.update();
        let second_mesh = app
            .world()
            .get::<ShadowSource>(second)
            .unwrap()
            .mesh
            .clone()
            .unwrap();
        let verts = app
            .world()
            .resource::<Assets<Mesh>>()
            .get(&second_mesh)
            .unwrap()
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(verts.iter().all(|v| v.iter().all(|c| c.is_finite())));
        assert_eq!(app.world().resource::<Assets<ShadowMaterial>>().len(), 1);
    }

    #[test]
    fn floor_overlay_and_shadow_sort_bands_and_depth_bias_reset() {
        use bevy::render::render_resource::{
            CompareFunction, DepthBiasState, DepthStencilState, StencilState, TextureFormat,
        };
        let disc = floor_overlay_material(StandardMaterial::default(), FloorOverlayBand::Disc);
        let star = floor_overlay_material(StandardMaterial::default(), FloorOverlayBand::Star);
        let ring = floor_overlay_material(StandardMaterial::default(), FloorOverlayBand::Ring);
        let dot = floor_overlay_material(StandardMaterial::default(), FloorOverlayBand::Dot);
        assert_eq!(disc.base.depth_bias, -2800.0);
        assert_eq!(star.base.depth_bias, -2600.0);
        assert_eq!(ring.base.depth_bias, -2400.0);
        assert_eq!(dot.base.depth_bias, -2200.0);
        assert!(dot.base.depth_bias < SHADOW_SORT_BIAS);
        assert_eq!(SHADOW_SORT_BIAS, -1000.0);

        let mk_desc = |bias: i32| RenderPipelineDescriptor {
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: StencilState::default(),
                bias: DepthBiasState {
                    constant: bias,
                    ..default()
                },
            }),
            ..default()
        };

        let mut floor_desc = mk_desc(-2800);
        apply_floor_overlay_depth(&mut floor_desc);
        let ds = floor_desc.depth_stencil.unwrap();
        assert_eq!(ds.bias.constant, 0);
        assert_eq!(ds.depth_write_enabled, Some(false));

        let mut shadow_desc = mk_desc(-1000);
        apply_shadow_depth(&mut shadow_desc);
        let ds = shadow_desc.depth_stencil.unwrap();
        assert_eq!(ds.bias.constant, 0);
        assert_eq!(ds.depth_write_enabled, Some(true));
    }

    #[test]
    fn shadow_source_hoop_deforms_vertices_by_five_bones_and_sets_shadow_sort_bias() {
        let rim_mesh = street_assets::eagl::Mesh {
            group: None,
            texture: None,
            positions: vec![[0.0, 10.0, 0.0], [1.0, 10.0, 0.0], [0.0, 10.0, 1.0]],
            uvs: Vec::new(),
            colors: Vec::new(),
            normals: Vec::new(),
            joints: vec![[4, 0, 0, 0]; 3],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
            sources: Vec::new(),
            indices: vec![0, 1, 2],
            specular: 0,
        };
        let mut source = ShadowSource::hoop(1, [&rim_mesh]);
        assert_eq!(source.hoop_side(), Some(1));
        let mut moves = [BoneMove::STILL; 5];
        moves[4] = BoneMove {
            rot: Quat::IDENTITY,
            from: Vec3::new(0.0, 10.0, 0.0),
            to: Vec3::new(2.5, 9.0, -1.5),
        };
        source.pose_hoop(moves);

        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<ShadowMaterial>()
            .insert_resource(ShadowStyle {
                direction: Vec3::NEG_Y,
                colour: [0.1, 0.1, 0.1, 0.5],
                floor: 0.0,
            })
            .add_systems(Update, (attach, project).chain());
        let entity = app
            .world_mut()
            .spawn((
                source,
                GlobalTransform::IDENTITY,
                InheritedVisibility::VISIBLE,
            ))
            .id();
        app.update();

        // Attached ShadowMaterial uses the -1000.0 sort band.
        let mat = app
            .world()
            .resource::<Assets<ShadowMaterial>>()
            .iter()
            .next()
            .unwrap()
            .1;
        assert_eq!(mat.base.depth_bias, SHADOW_SORT_BIAS);

        // Projected vertex 0 reflects bone 4's (2.5, -1.5) horizontal shift directly under NEG_Y sun.
        let mesh_h = app
            .world()
            .get::<ShadowSource>(entity)
            .unwrap()
            .mesh
            .clone()
            .unwrap();
        let verts = app
            .world()
            .resource::<Assets<Mesh>>()
            .get(&mesh_h)
            .unwrap()
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!((verts[0][0] - 2.5).abs() < 1e-4, "{:?}", verts[0]);
        assert!((verts[0][2] - (-1.5)).abs() < 1e-4, "{:?}", verts[0]);
    }
}
