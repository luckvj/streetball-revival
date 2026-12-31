//! Spawning a stand-alone model such as the ball.

use std::collections::{BTreeMap, HashMap};

use bevy::prelude::*;
use street_assets::{eagl, ssh};

use crate::convert;

/// Spawn every mesh of `model` under one entity at `transform`, textured from
/// `textures` by slot name. A mesh of the toon programs (the ball's) draws
/// its texture unlit and takes the court's gloss ([`crate::gloss`]); other
/// models with normals are lit, and the rest are unlit and rely on their
/// vertex colours, as the courts do.
pub fn spawn(
    commands: &mut Commands,
    model: &eagl::Model,
    textures: &BTreeMap<String, ssh::Texture>,
    transform: Transform,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Entity {
    let root = commands
        .spawn((
            Name::new(model.name.clone()),
            transform,
            Visibility::default(),
        ))
        .id();
    let mut image_for: HashMap<String, Handle<Image>> = HashMap::new();
    let mut material_for: HashMap<(Option<String>, bool), Handle<StandardMaterial>> =
        HashMap::new();
    for mesh in &model.meshes {
        let lit = mesh.specular == 0 && mesh.normals.len() == mesh.positions.len();
        let material = material_for
            .entry((mesh.texture.clone(), lit))
            .or_insert_with(|| {
                let base_color_texture = mesh.texture.as_ref().and_then(|name| {
                    let t = textures.get(name)?;
                    Some(
                        image_for
                            .entry(name.clone())
                            .or_insert_with(|| images.add(convert::display_image(t)))
                            .clone(),
                    )
                });
                materials.add(StandardMaterial {
                    base_color_texture,
                    unlit: !lit,
                    perceptual_roughness: 0.7,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                })
            })
            .clone();
        let mut child = commands.spawn((
            Mesh3d(meshes.add(convert::mesh(mesh, false))),
            MeshMaterial3d(material),
        ));
        if mesh.specular != 0 {
            child.insert(crate::gloss::GlossKind(mesh.specular));
        }
        let child = child.id();
        commands.entity(root).add_child(child);
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_separates_lit_and_unlit_materials_and_shares_image() {
        let spec_mesh = eagl::Mesh {
            group: None,
            texture: Some("t".into()),
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: vec![[0.0; 2]; 3],
            colors: vec![[128; 4]; 3],
            normals: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            sources: Vec::new(),
            indices: vec![0, 1, 2],
            specular: 1,
        };
        let lit_mesh = eagl::Mesh {
            normals: vec![[0.0, 0.0, 1.0]; 3],
            specular: 0,
            ..spec_mesh.clone()
        };
        let model = eagl::Model {
            name: "ball".into(),
            meshes: vec![spec_mesh, lit_mesh],
            ..Default::default()
        };
        let tex = ssh::Texture {
            name: "t".into(),
            width: 1,
            height: 1,
            rgba: vec![255, 255, 255, 255],
            indices: None,
        };
        let textures = BTreeMap::from([("t".into(), tex)]);
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<StandardMaterial>::default();
        let mut images = Assets::<Image>::default();
        let root = spawn(
            &mut world.commands(),
            &model,
            &textures,
            Transform::IDENTITY,
            &mut meshes,
            &mut materials,
            &mut images,
        );
        world.flush();
        let children = world.get::<Children>(root).unwrap();
        let m0 = world
            .get::<MeshMaterial3d<StandardMaterial>>(children[0])
            .unwrap()
            .0
            .clone();
        let m1 = world
            .get::<MeshMaterial3d<StandardMaterial>>(children[1])
            .unwrap()
            .0
            .clone();
        assert_ne!(m0, m1);
        assert!(materials.get(&m0).unwrap().unlit);
        assert!(!materials.get(&m1).unwrap().unlit);
        assert!(materials.get(&m0).unwrap().double_sided);
        assert!(materials.get(&m1).unwrap().double_sided);
        assert_eq!(images.len(), 1);
    }
}
