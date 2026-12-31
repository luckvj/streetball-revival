//! Spawning a court.

use std::collections::{HashMap, HashSet};

use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
};
use street_assets::court;

use crate::convert;

/// Base `Transparent3d` CPU sort bias for court ground layers (`<court>f` floor
/// and `<court>l` lines/logo), below floor overlays (`-2800..-2200`) and shadows
/// (`-1000`).
pub const GROUND_SORT_BASE: i32 = -3500;
/// `Transparent3d` sort-band stride per court ground layer.
pub const GROUND_SORT_LAYER_STRIDE: i32 = 128;

/// `Transparent3d` CPU sort bias for ground layer `layer` (0 = floor,
/// 1 = lines/logo) and draw-order mesh index `k`: `-3500 + layer * 128 + k`.
pub fn ground_sort_bias(layer: u8, k: usize) -> f32 {
    let k = i32::try_from(k).unwrap_or(i32::MAX);
    GROUND_SORT_BASE
        .saturating_add(i32::from(layer).saturating_mul(GROUND_SORT_LAYER_STRIDE))
        .saturating_add(k) as f32
}

/// Extension for coplanar court ground meshes (`<court>f`, `<court>l`).
///
/// Decouples `StandardMaterial::depth_bias` (the negative `Transparent3d` CPU
/// sort bucket `-3500 + l * 128 + k`) from the pipeline's hardware depth bias
/// `depth_stencil.bias.constant` (positive towards the camera in Bevy's
/// reversed-Z depth buffer so lines/logo win over the floor without z-fighting).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(GroundOverlayKey)]
pub struct GroundOverlay {
    pub depth_bias_constant: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct GroundOverlayKey {
    pub depth_bias_constant: i32,
}

impl From<&GroundOverlay> for GroundOverlayKey {
    fn from(ext: &GroundOverlay) -> Self {
        Self {
            depth_bias_constant: ext.depth_bias_constant,
        }
    }
}

fn apply_ground_depth_bias(descriptor: &mut RenderPipelineDescriptor, bias_constant: i32) {
    if let Some(depth) = descriptor.depth_stencil.as_mut() {
        depth.bias.constant = bias_constant;
    }
}

impl MaterialExtension for GroundOverlay {
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        apply_ground_depth_bias(descriptor, key.bind_group_data.depth_bias_constant);
        Ok(())
    }
}

pub type GroundOverlayMaterial = ExtendedMaterial<StandardMaterial, GroundOverlay>;

/// Builds a [`GroundOverlayMaterial`] in the `-3500 + layer * 128 + k`
/// `Transparent3d` sort band with positive hardware `depth_stencil.bias.constant`.
pub fn ground_overlay_material(
    mut base: StandardMaterial,
    layer: u8,
    k: usize,
) -> GroundOverlayMaterial {
    base.depth_bias = ground_sort_bias(layer, k);
    GroundOverlayMaterial {
        base,
        extension: GroundOverlay {
            depth_bias_constant: ground_bias(Some(layer), k),
        },
    }
}

/// Marker on court ground meshes (`<court>f`, `<court>l`) upgraded to
/// [`GroundOverlayMaterial`] by [`plugin`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundOverlaySlot {
    pub layer: u8,
    pub order: usize,
}

type MadeGround = HashMap<(AssetId<StandardMaterial>, u8, usize), Handle<GroundOverlayMaterial>>;

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<GroundOverlayMaterial>::default())
        .add_systems(PostUpdate, apply_ground_overlays);
}

fn apply_ground_overlays(
    mut commands: Commands,
    pending: Query<(
        Entity,
        &GroundOverlaySlot,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    active: Query<&MeshMaterial3d<GroundOverlayMaterial>>,
    standard: Res<Assets<StandardMaterial>>,
    mut overlays: ResMut<Assets<GroundOverlayMaterial>>,
    mut made: Local<MadeGround>,
) {
    if !made.is_empty() {
        let in_use: HashSet<AssetId<GroundOverlayMaterial>> =
            active.iter().map(|m| m.0.id()).collect();
        let pending_bases: HashSet<AssetId<StandardMaterial>> =
            pending.iter().map(|(_, _, m)| m.0.id()).collect();
        made.retain(|&(base_id, _, _), handle| {
            in_use.contains(&handle.id()) || pending_bases.contains(&base_id)
        });
    }
    for (entity, &slot, material) in &pending {
        let Some(base) = standard.get(&material.0) else {
            continue;
        };
        let handle = made
            .entry((material.0.id(), slot.layer, slot.order))
            .or_insert_with(|| {
                overlays.add(ground_overlay_material(
                    base.clone(),
                    slot.layer,
                    slot.order,
                ))
            })
            .clone();
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert(MeshMaterial3d(handle));
    }
}

/// The draw group a court mesh belongs to (see `street_assets::eagl`), so a
/// program can show and hide groups the way the game does.
#[derive(Component, Debug, Clone)]
pub struct DrawGroup(pub String);

/// How a bone moved from its rest pose: a point that rode it goes to
/// `to + rot (p − from)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoneMove {
    pub rot: Quat,
    pub from: Vec3,
    pub to: Vec3,
}

impl BoneMove {
    pub const STILL: BoneMove = BoneMove {
        rot: Quat::IDENTITY,
        from: Vec3::ZERO,
        to: Vec3::ZERO,
    };

    pub fn apply(&self, p: Vec3) -> Vec3 {
        self.to + self.rot * (p - self.from)
    }
}

/// A hoop mesh whose vertices ride the hoop's bones (`<court>d` the -x
/// hoop, side 0, and `<court>b` the +x one, side 1), weighted as the
/// model's skin gives them, for the rims' give ([`HoopSkin::pose`]).
#[derive(Component, Debug, Clone)]
pub struct HoopSkin {
    pub side: usize,
    pub mesh: Handle<Mesh>,
    rest: Vec<[f32; 3]>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    shown: [BoneMove; 5],
}

impl HoopSkin {
    /// Bones 0..4's moves in the hoop model's space.
    pub fn pose(&mut self, moves: [BoneMove; 5], meshes: &mut Assets<Mesh>) {
        if moves == self.shown {
            return;
        }
        self.shown = moves;
        let positions: Vec<[f32; 3]> = self
            .rest
            .iter()
            .zip(self.joints.iter().zip(&self.weights))
            .map(|(p, (j, w))| {
                let p = Vec3::from_array(*p);
                let mut out = Vec3::ZERO;
                for (b, weight) in j.iter().zip(w) {
                    out += *weight * moves[usize::from(*b).min(4)].apply(p);
                }
                out.to_array()
            })
            .collect();
        if let Some(mut mesh) = meshes.get_mut(&self.mesh) {
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        }
    }
}

/// Spawn every model of `court` (except draw groups the game hides) at the
/// placement the game gives it. Returns the model entities.
pub fn spawn(
    commands: &mut Commands,
    court: &court::Court,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Vec<Entity> {
    let mut image_for: HashMap<String, (Handle<Image>, bool)> = HashMap::new();
    let mut material_for: HashMap<(Option<String>, i32), Handle<StandardMaterial>> = HashMap::new();
    let mut spawned = Vec::with_capacity(court.models.len());
    let id = court.id.to_ascii_lowercase();
    for model in &court.models {
        let layer = ground_layer(&id, &model.name);
        let transform = court
            .placements
            .get(&model.name)
            .map_or(Transform::default(), |p| Transform {
                translation: Vec3::from_array(p.translation),
                rotation: Quat::from_array(p.rotation),
                ..default()
            });
        let parent = commands
            .spawn((
                Name::new(model.name.clone()),
                transform,
                Visibility::default(),
            ))
            .id();
        for (k, mesh) in model
            .meshes
            .iter()
            .filter(|m| !m.group.as_deref().is_some_and(court::hidden_group))
            .enumerate()
        {
            let bias = ground_bias(layer, k);
            let material = material_for
                .entry((mesh.texture.clone(), bias))
                .or_insert_with(|| {
                    let texture = mesh.texture.as_ref().and_then(|name| {
                        let t = court.textures.get(name)?;
                        Some(
                            image_for
                                .entry(name.clone())
                                .or_insert_with(|| {
                                    let (img, alpha) = convert::display_image_with_alpha(t);
                                    (images.add(img), alpha)
                                })
                                .clone(),
                        )
                    });
                    let mut m = material(texture);
                    m.depth_bias = bias as f32;
                    materials.add(m)
                })
                .clone();
            let handle = meshes.add(convert::mesh(mesh, false));
            let mut child = commands.spawn((
                Name::new(format!(
                    "{}:{}",
                    model.name,
                    mesh.texture.as_deref().unwrap_or("-")
                )),
                Mesh3d(handle.clone()),
                MeshMaterial3d(material),
            ));
            if let Some(side) = hoop_side(&id, &model.name)
                && mesh.joints.len() == mesh.positions.len()
                && mesh.weights.len() == mesh.positions.len()
            {
                child.insert(HoopSkin {
                    side,
                    mesh: handle,
                    rest: mesh.positions.clone(),
                    joints: mesh.joints.clone(),
                    weights: mesh.weights.clone(),
                    shown: [BoneMove::STILL; 5],
                });
            }
            if let Some(l) = layer {
                child.insert(GroundOverlaySlot { layer: l, order: k });
            }
            if let Some(group) = &mesh.group {
                child.insert(DrawGroup(group.clone()));
            }
            let child = child.id();
            commands.entity(parent).add_child(child);
        }
        // The hoops (`<court>b`, `<court>d`) cast shadows, as their
        // `ArbitraryShadow` copies (`c`, `c2`) do in the game, deforming with
        // the 5 hoop bones once `show_rims` updates them.
        if let Some(side) = hoop_side(&id, &model.name) {
            commands
                .entity(parent)
                .insert(crate::shadow::ShadowSource::hoop(
                    side,
                    model
                        .meshes
                        .iter()
                        .filter(|m| !m.group.as_deref().is_some_and(court::hidden_group)),
                ));
        }
        spawned.push(parent);
    }
    spawned
}

/// The hoop a court model is: `<court>d` the -x hoop (0), `<court>b` the
/// +x one (1).
fn hoop_side(court: &str, model: &str) -> Option<usize> {
    match model.strip_prefix(court)? {
        "d" => Some(0),
        "b" => Some(1),
        _ => None,
    }
}

/// Where a model sits among the court's ground layers: every court has its
/// floor (`<court>f`) and over it, in the same plane, its lines and centre
/// logo (`<court>l`). The PS2 draws them in that order and the later one
/// wins on equal depth; on the PC the two fight (the stripes through
/// Rucker's centre logo, Vj 2026-10-21), so each gets a depth bias by its
/// place in that order.
fn ground_layer(court: &str, model: &str) -> Option<u8> {
    let rest = model.strip_prefix(court)?;
    match rest {
        "f" => Some(0),
        "l" => Some(1),
        _ => None,
    }
}

/// The depth bias (wgpu's constant units, towards the camera) of the `k`th
/// mesh of a ground layer, in draw order: the floor's meshes first, then
/// the lines and logo's, each above everything drawn before it.
pub fn ground_bias(layer: Option<u8>, k: usize) -> i32 {
    const STEP: i32 = 4;
    const LAYER: i32 = GROUND_SORT_LAYER_STRIDE;
    match layer {
        None => 0,
        Some(l) => i32::from(l)
            .saturating_mul(LAYER)
            .saturating_add(i32::try_from(k).unwrap_or(i32::MAX))
            .saturating_add(1)
            .saturating_mul(STEP),
    }
}

/// Unlit, double-sided: the PS2 courts carry baked lighting in their vertex colours.
fn material(texture: Option<(Handle<Image>, bool)>) -> StandardMaterial {
    // The shared court GS packet disables alpha testing (TEST_1=0x50003)
    // and uses source-alpha blending (ALPHA_1=0x44). Binary-alpha textures
    // also blend: filtering creates fractional coverage at their edges.
    let (base_color_texture, alpha_mode) = match texture {
        Some((handle, has_alpha)) => (
            Some(handle),
            if has_alpha {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
        ),
        None => (None, AlphaMode::Opaque),
    };
    StandardMaterial {
        base_color_texture,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        alpha_mode,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_and_logo_sit_over_the_floor_in_draw_order() {
        assert_eq!(ground_layer("rucker", "ruckerf"), Some(0));
        assert_eq!(ground_layer("rucker", "ruckerl"), Some(1));
        assert_eq!(ground_layer("rucker", "ruckerb"), None);
        assert_eq!(ground_bias(None, 3), 0);
        // Every floor mesh under every lines mesh, each mesh over the last —
        // including past k = 15 (no k.min(15) cap).
        let floor: Vec<i32> = (0..24).map(|k| ground_bias(Some(0), k)).collect();
        let lines: Vec<i32> = (0..24).map(|k| ground_bias(Some(1), k)).collect();
        assert!(floor.windows(2).all(|w| w[0] < w[1]));
        assert!(lines.windows(2).all(|w| w[0] < w[1]));
        assert!(floor.iter().max() < lines.iter().min());

        // Transparent3d sort band: -3500 + l * 128 + k, strictly below floor overlays (-2800).
        assert_eq!(ground_sort_bias(0, 0), -3500.0);
        assert_eq!(ground_sort_bias(0, 16), -3484.0);
        assert_eq!(ground_sort_bias(1, 0), -3372.0);
        assert_eq!(ground_sort_bias(1, 16), -3356.0);
        assert!(ground_sort_bias(1, 23) < crate::shadow::FLOOR_OVERLAY_DISC_BIAS);
    }

    #[test]
    fn ground_overlay_decouples_sort_bias_from_hardware_depth_bias() {
        use bevy::render::render_resource::{
            CompareFunction, DepthBiasState, DepthStencilState, StencilState, TextureFormat,
        };
        let mat = ground_overlay_material(StandardMaterial::default(), 1, 18);
        assert_eq!(mat.base.depth_bias, -3500.0 + 128.0 + 18.0);
        assert_eq!(mat.extension.depth_bias_constant, ground_bias(Some(1), 18));
        assert!(mat.extension.depth_bias_constant > 0);

        let key = GroundOverlayKey::from(&mat.extension);
        let mut desc = RenderPipelineDescriptor {
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: StencilState::default(),
                bias: DepthBiasState {
                    constant: -3354,
                    ..default()
                },
            }),
            ..default()
        };
        apply_ground_depth_bias(&mut desc, key.depth_bias_constant);
        assert_eq!(
            desc.depth_stencil.unwrap().bias.constant,
            ground_bias(Some(1), 18)
        );
    }

    #[test]
    fn apply_ground_overlays_upgrades_ground_meshes_and_evicts_unused() {
        use std::collections::BTreeMap;
        use street_assets::{eagl, ssh};
        let mesh = || eagl::Mesh {
            group: None,
            texture: Some("lines".into()),
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: vec![[0.0; 2]; 3],
            colors: vec![[128; 4]; 3],
            normals: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            sources: Vec::new(),
            indices: vec![0, 1, 2],
            specular: 0,
        };
        let tex = ssh::Texture {
            name: "lines".into(),
            width: 1,
            height: 1,
            rgba: vec![255, 255, 255, 128],
            indices: None,
        };
        let court = court::Court {
            id: "test".into(),
            models: vec![eagl::Model {
                name: "testl".into(),
                meshes: vec![mesh(), mesh()],
                ..Default::default()
            }],
            placements: BTreeMap::new(),
            skipped_models: Vec::new(),
            textures: BTreeMap::from([("lines".into(), tex)]),
            skipped_textures: Vec::new(),
            skeletons: BTreeMap::new(),
        };
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<GroundOverlayMaterial>()
            .add_systems(Update, apply_ground_overlays);

        let roots = {
            let world = app.world_mut();
            let mut meshes = world.remove_resource::<Assets<Mesh>>().unwrap();
            let mut materials = world.remove_resource::<Assets<StandardMaterial>>().unwrap();
            let mut images = world.remove_resource::<Assets<Image>>().unwrap();
            let roots = spawn(
                &mut world.commands(),
                &court,
                &mut meshes,
                &mut materials,
                &mut images,
            );
            world.insert_resource(meshes);
            world.insert_resource(materials);
            world.insert_resource(images);
            roots
        };
        app.update();

        let overlays = app.world().resource::<Assets<GroundOverlayMaterial>>();
        assert_eq!(overlays.len(), 2);
        let mut biases: Vec<(f32, i32)> = overlays
            .iter()
            .map(|(_, m)| (m.base.depth_bias, m.extension.depth_bias_constant))
            .collect();
        biases.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(
            biases,
            vec![
                (ground_sort_bias(1, 0), ground_bias(Some(1), 0)),
                (ground_sort_bias(1, 1), ground_bias(Some(1), 1)),
            ]
        );

        for r in roots {
            app.world_mut().despawn(r);
        }
        app.update();
        app.update();
        assert_eq!(
            app.world()
                .resource::<Assets<GroundOverlayMaterial>>()
                .len(),
            0
        );
    }

    #[test]
    fn spawn_shares_images_across_depth_bias_layers() {
        use std::collections::BTreeMap;
        use street_assets::{eagl, ssh};
        let mesh = || eagl::Mesh {
            group: None,
            texture: Some("flr".into()),
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: vec![[0.0; 2]; 3],
            colors: vec![[128; 4]; 3],
            normals: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            sources: Vec::new(),
            indices: vec![0, 1, 2],
            specular: 0,
        };
        let tex = ssh::Texture {
            name: "flr".into(),
            width: 1,
            height: 1,
            rgba: vec![255, 255, 255, 255],
            indices: None,
        };
        let court = court::Court {
            id: "test".into(),
            models: vec![eagl::Model {
                name: "testf".into(),
                meshes: vec![mesh(), mesh()],
                ..Default::default()
            }],
            placements: BTreeMap::new(),
            skipped_models: Vec::new(),
            textures: BTreeMap::from([("flr".into(), tex)]),
            skipped_textures: Vec::new(),
            skeletons: BTreeMap::new(),
        };
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<StandardMaterial>::default();
        let mut images = Assets::<Image>::default();
        spawn(
            &mut world.commands(),
            &court,
            &mut meshes,
            &mut materials,
            &mut images,
        );
        world.flush();
        assert_eq!(images.len(), 1);
        assert_eq!(materials.len(), 2);
    }

    #[test]
    fn hoop_skin_requires_matching_weights_length() {
        use std::collections::BTreeMap;
        use street_assets::{eagl, ssh};
        let mesh = eagl::Mesh {
            group: None,
            texture: Some("hoop".into()),
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: vec![[0.0; 2]; 3],
            colors: vec![[128; 4]; 3],
            normals: Vec::new(),
            joints: vec![[0, 0, 0, 0]; 3],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; 2],
            sources: Vec::new(),
            indices: vec![0, 1, 2],
            specular: 0,
        };
        let tex = ssh::Texture {
            name: "hoop".into(),
            width: 1,
            height: 1,
            rgba: vec![255; 4],
            indices: None,
        };
        let court = court::Court {
            id: "test".into(),
            models: vec![eagl::Model {
                name: "testb".into(),
                meshes: vec![mesh],
                ..Default::default()
            }],
            placements: BTreeMap::new(),
            skipped_models: Vec::new(),
            textures: BTreeMap::from([("hoop".into(), tex)]),
            skipped_textures: Vec::new(),
            skeletons: BTreeMap::new(),
        };
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<StandardMaterial>::default();
        let mut images = Assets::<Image>::default();
        spawn(
            &mut world.commands(),
            &court,
            &mut meshes,
            &mut materials,
            &mut images,
        );
        world.flush();
        assert_eq!(world.query::<&HoopSkin>().iter(&world).count(), 0);
    }
}
