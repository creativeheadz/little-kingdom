//! Everything you can see is built here from a handful of simple shapes: no downloaded models.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// The five colours the game teaches: pink, purple, yellow, blue, green.
pub const COLORS: [[f32; 3]; 5] = [
    [0.98, 0.45, 0.70],
    [0.62, 0.45, 0.92],
    [0.99, 0.82, 0.18],
    [0.33, 0.62, 0.98],
    [0.35, 0.82, 0.48],
];
/// Rainbow bands, outside to inside.
pub const RAINBOW: [[f32; 3]; 6] = [
    [0.96, 0.36, 0.42],
    [0.99, 0.62, 0.28],
    [0.99, 0.86, 0.30],
    [0.45, 0.84, 0.52],
    [0.38, 0.66, 0.98],
    [0.66, 0.48, 0.92],
];
/// Token shapes the game teaches: heart, star, circle, square.
pub const SHAPE_COUNT: usize = 4;
pub const HEART: usize = 0;
pub const STAR: usize = 1;

#[derive(Resource)]
pub struct Kit {
    pub cube: Handle<Mesh>,
    pub sphere: Handle<Mesh>,
    pub cylinder: Handle<Mesh>,
    pub cone: Handle<Mesh>,
    pub shapes: [Handle<Mesh>; SHAPE_COUNT],
    /// Matte versions of the five game colours
    pub colors: [Handle<StandardMaterial>; 5],
    /// Softly glowing versions, for gems and sparkles
    pub glow: [Handle<StandardMaterial>; 5],
    pub rainbow: [Handle<StandardMaterial>; 6],
    mats: HashMap<&'static str, Handle<StandardMaterial>>,
}

impl Kit {
    pub fn m(&self, name: &str) -> Handle<StandardMaterial> {
        self.mats
            .get(name)
            .unwrap_or_else(|| panic!("no material named {name}"))
            .clone()
    }

    pub fn build(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let mut matte = |c: [f32; 3]| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(c[0], c[1], c[2]),
                perceptual_roughness: 0.85,
                ..default()
            })
        };
        let colors = COLORS.map(&mut matte);
        let rainbow_matte = RAINBOW.map(&mut matte);
        let mut mats: HashMap<&'static str, Handle<StandardMaterial>> = HashMap::new();
        for (name, c) in [
            ("white", [0.98, 0.97, 0.99]),
            ("cream", [0.99, 0.94, 0.86]),
            ("blush", [0.99, 0.80, 0.86]),
            ("pink", [0.98, 0.60, 0.78]),
            ("rose", [0.93, 0.36, 0.60]),
            ("lilac", [0.80, 0.70, 0.96]),
            ("purple", [0.56, 0.40, 0.84]),
            ("mint", [0.72, 0.93, 0.84]),
            ("leaf", [0.42, 0.74, 0.44]),
            ("stem", [0.36, 0.66, 0.38]),
            ("trunk", [0.62, 0.44, 0.32]),
            ("door", [0.55, 0.36, 0.30]),
            ("red", [0.92, 0.26, 0.30]),
            ("black", [0.12, 0.10, 0.14]),
            ("skin", [0.99, 0.84, 0.74]),
            ("hair", [0.99, 0.80, 0.36]),
            ("stone", [0.90, 0.88, 0.92]),
            ("star_dim", [0.78, 0.80, 0.90]),
        ] {
            mats.insert(name, matte(c));
        }
        let mut shiny = |c: [f32; 3], e: f32| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(c[0], c[1], c[2]),
                emissive: LinearRgba::new(c[0] * e, c[1] * e, c[2] * e, 1.0),
                perceptual_roughness: 0.4,
                ..default()
            })
        };
        let glow = COLORS.map(|c| shiny(c, 0.9));
        mats.insert("gold", shiny([1.0, 0.82, 0.30], 0.55));
        mats.insert("star_lit", shiny([1.0, 0.88, 0.30], 2.2));
        mats.insert("sun", shiny([1.0, 0.86, 0.32], 2.6));
        mats.insert("moon", shiny([0.96, 0.95, 0.82], 1.8));
        mats.insert("window", shiny([1.0, 0.86, 0.52], 1.6));
        mats.insert("heart", shiny([0.98, 0.38, 0.58], 1.0));
        mats.insert("drop", shiny([0.55, 0.78, 1.0], 0.6));
        mats.insert(
            "cloud",
            materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 1.0, 1.0),
                emissive: LinearRgba::new(0.35, 0.35, 0.38, 1.0),
                perceptual_roughness: 1.0,
                ..default()
            }),
        );
        mats.insert(
            "bubble",
            materials.add(StandardMaterial {
                base_color: Color::srgba(1.0, 1.0, 1.0, 0.82),
                emissive: LinearRgba::new(0.4, 0.4, 0.42, 1.0),
                alpha_mode: AlphaMode::Blend,
                ..default()
            }),
        );
        mats.insert(
            "water",
            materials.add(StandardMaterial {
                base_color: Color::srgba(0.36, 0.76, 0.90, 0.90),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 0.25,
                ..default()
            }),
        );
        mats.insert(
            "ground",
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.95,
                ..default()
            }),
        );
        let rainbow = RAINBOW.map(|c| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(c[0], c[1], c[2]),
                emissive: LinearRgba::new(c[0] * 0.5, c[1] * 0.5, c[2] * 0.5, 1.0),
                double_sided: true,
                cull_mode: None,
                unlit: true,
                ..default()
            })
        });
        // Mane and tail reuse the matte rainbow colours by name
        for (i, name) in ["rb0", "rb1", "rb2", "rb3", "rb4", "rb5"].into_iter().enumerate() {
            mats.insert(name, rainbow_matte[i].clone());
        }

        Self {
            cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
            sphere: meshes.add(Sphere::new(0.5)),
            cylinder: meshes.add(Cylinder::new(0.5, 1.0)),
            cone: meshes.add(Cone::new(0.5, 1.0)),
            shapes: [
                meshes.add(token_mesh(&heart_outline(), 0.28)),
                meshes.add(token_mesh(&star_outline(), 0.28)),
                meshes.add(token_mesh(&circle_outline(), 0.28)),
                meshes.add(token_mesh(&square_outline(), 0.28)),
            ],
            colors,
            glow,
            rainbow,
            mats,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Meshes
// ---------------------------------------------------------------------------------------------

fn heart_outline() -> Vec<Vec2> {
    (0..44)
        .map(|i| {
            let t = i as f32 / 44.0 * TAU;
            let x = 16.0 * t.sin().powi(3);
            let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            // The curve runs clockwise; flip x so the outline is counter-clockwise.
            Vec2::new(-x / 17.0, (y + 2.5) / 17.0)
        })
        .collect()
}

fn star_outline() -> Vec<Vec2> {
    (0..10)
        .map(|i| {
            let a = PI / 2.0 + i as f32 / 10.0 * TAU;
            let r = if i % 2 == 0 { 1.0 } else { 0.46 };
            Vec2::new(a.cos() * r, a.sin() * r)
        })
        .collect()
}

fn circle_outline() -> Vec<Vec2> {
    (0..28)
        .map(|i| {
            let a = i as f32 / 28.0 * TAU;
            Vec2::new(a.cos() * 0.86, a.sin() * 0.86)
        })
        .collect()
}

fn square_outline() -> Vec<Vec2> {
    vec![
        Vec2::new(-0.78, -0.78),
        Vec2::new(0.78, -0.78),
        Vec2::new(0.78, 0.78),
        Vec2::new(-0.78, 0.78),
    ]
}

/// A chunky flat token (like a biscuit) cut to a counter-clockwise outline around the origin.
fn token_mesh(outline: &[Vec2], depth: f32) -> Mesh {
    let half = depth * 0.5;
    let n = outline.len();
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nrm: Vec<[f32; 3]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();

    for (z, normal_z) in [(half, 1.0_f32), (-half, -1.0)] {
        let base = pos.len() as u32;
        pos.push([0.0, 0.0, z]);
        nrm.push([0.0, 0.0, normal_z]);
        for p in outline {
            pos.push([p.x, p.y, z]);
            nrm.push([0.0, 0.0, normal_z]);
        }
        for i in 0..n as u32 {
            let a = base + 1 + i;
            let b = base + 1 + (i + 1) % n as u32;
            if normal_z > 0.0 {
                idx.extend_from_slice(&[base, a, b]);
            } else {
                idx.extend_from_slice(&[base, b, a]);
            }
        }
    }
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        let edge = b - a;
        let out = Vec2::new(edge.y, -edge.x).normalize_or_zero();
        let base = pos.len() as u32;
        for (p, z) in [(a, half), (b, half), (b, -half), (a, -half)] {
            pos.push([p.x, p.y, z]);
            nrm.push([out.x, out.y, 0.0]);
        }
        idx.extend_from_slice(&[base, base + 3, base + 2, base, base + 2, base + 1]);
    }

    let uvs: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] * 0.5 + 0.5, p[1] * 0.5 + 0.5]).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

pub const MEADOW_RADIUS: f32 = 11.0;

fn island_height(r: f32) -> f32 {
    if r < 11.6 {
        0.0
    } else if r < 14.0 {
        -0.22 * ((r - 11.6) / 2.4)
    } else {
        -0.22 - 1.2 * ((r - 14.0) / 2.0)
    }
}

/// A round island: flat pastel meadow, a ring of pale sand, then a slope under the water.
fn island_mesh() -> Mesh {
    const RINGS: usize = 32;
    const SECTORS: usize = 72;
    let mut pos = vec![[0.0, 0.0, 0.0]];
    let mut col = vec![[0.56, 0.86, 0.56, 1.0]];
    for ring in 1..=RINGS {
        let r = ring as f32 / RINGS as f32 * 16.0;
        for s in 0..SECTORS {
            let a = s as f32 / SECTORS as f32 * TAU;
            pos.push([a.cos() * r, island_height(r), a.sin() * r]);
            let patch = ((a * 5.0).sin() * (r * 0.9).cos()) * 0.035;
            let grass = [0.56 + patch, 0.86 + patch * 0.6, 0.56 - patch];
            let sand = [0.99, 0.92, 0.76];
            let k = ((r - 11.2) / 1.2).clamp(0.0, 1.0);
            col.push([
                grass[0] + (sand[0] - grass[0]) * k,
                grass[1] + (sand[1] - grass[1]) * k,
                grass[2] + (sand[2] - grass[2]) * k,
                1.0,
            ]);
        }
    }
    let mut idx: Vec<u32> = Vec::new();
    for s in 0..SECTORS as u32 {
        let next = (s + 1) % SECTORS as u32;
        idx.extend_from_slice(&[0, 1 + next, 1 + s]);
    }
    for ring in 0..(RINGS as u32 - 1) {
        for s in 0..SECTORS as u32 {
            let next = (s + 1) % SECTORS as u32;
            let a = 1 + ring * SECTORS as u32 + s;
            let b = 1 + ring * SECTORS as u32 + next;
            let c = 1 + (ring + 1) * SECTORS as u32 + s;
            let d = 1 + (ring + 1) * SECTORS as u32 + next;
            idx.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    let nrm = vec![[0.0, 1.0, 0.0]; pos.len()];
    let uvs: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] * 0.1, p[2] * 0.1]).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// One band of a rainbow: half a ring standing upright in the XY plane.
fn arc_mesh(inner: f32, outer: f32) -> Mesh {
    const SEG: usize = 48;
    let mut pos = Vec::new();
    for i in 0..=SEG {
        let a = i as f32 / SEG as f32 * PI;
        pos.push([a.cos() * inner, a.sin() * inner, 0.0]);
        pos.push([a.cos() * outer, a.sin() * outer, 0.0]);
    }
    let mut idx: Vec<u32> = Vec::new();
    for i in 0..SEG as u32 {
        let a = i * 2;
        idx.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
    let nrm = vec![[0.0, 0.0, 1.0]; pos.len()];
    let uvs = vec![[0.0, 0.0]; pos.len()];
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

// ---------------------------------------------------------------------------------------------
// Spawners. Each returns the root entity; parts are children in the root's local space.
// ---------------------------------------------------------------------------------------------

fn part(
    p: &mut ChildSpawnerCommands,
    mesh: &Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    at: [f32; 3],
    size: [f32; 3],
) {
    p.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat),
        Transform::from_xyz(at[0], at[1], at[2]).with_scale(Vec3::from_array(size)),
    ));
}

fn tilted(
    p: &mut ChildSpawnerCommands,
    mesh: &Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    at: [f32; 3],
    rot: Quat,
    size: [f32; 3],
) {
    p.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat),
        Transform::from_xyz(at[0], at[1], at[2])
            .with_rotation(rot)
            .with_scale(Vec3::from_array(size)),
    ));
}

pub fn spawn_island(commands: &mut Commands, kit: &Kit, meshes: &mut Assets<Mesh>) {
    commands.spawn((
        Mesh3d(meshes.add(island_mesh())),
        MeshMaterial3d(kit.m("ground")),
        Transform::IDENTITY,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(1.0, 1.0))),
        MeshMaterial3d(kit.m("water")),
        Transform::from_xyz(0.0, -0.30, 0.0).with_scale(Vec3::new(900.0, 1.0, 900.0)),
        NotShadowCaster,
    ));
    // Stepping stones from the castle gate into the meadow
    for (k, (x, z)) in [(0.0, -3.3), (0.35, -2.2), (-0.3, -1.1), (0.25, 0.0), (-0.2, 1.1)]
        .into_iter()
        .enumerate()
    {
        commands.spawn((
            Mesh3d(kit.sphere.clone()),
            MeshMaterial3d(kit.m(if k % 2 == 0 { "stone" } else { "blush" })),
            Transform::from_xyz(x, 0.02, z).with_scale(Vec3::new(0.9, 0.10, 0.75)),
        ));
    }
}

/// A unicorn facing +Z. `coat` names the body colour; the mane and tail are rainbow.
pub fn spawn_unicorn(commands: &mut Commands, kit: &Kit, at: Vec3, coat: &str) -> Entity {
    let body = kit.m(coat);
    commands
        .spawn((Transform::from_translation(at), Visibility::default()))
        .with_children(|p| {
            part(p, &kit.sphere, body.clone(), [0.0, 0.98, 0.0], [0.78, 0.74, 1.30]);
            for (lx, lz) in [(-0.2, -0.38), (0.2, -0.38), (-0.2, 0.36), (0.2, 0.36)] {
                part(p, &kit.cylinder, body.clone(), [lx, 0.38, lz], [0.19, 0.70, 0.19]);
                part(p, &kit.cylinder, kit.m("gold"), [lx, 0.06, lz], [0.22, 0.12, 0.22]);
            }
            tilted(
                p,
                &kit.sphere,
                body.clone(),
                [0.0, 1.48, 0.46],
                Quat::from_rotation_x(0.55),
                [0.42, 0.82, 0.44],
            );
            part(p, &kit.sphere, body.clone(), [0.0, 1.92, 0.70], [0.50, 0.50, 0.62]);
            part(p, &kit.sphere, kit.m("blush"), [0.0, 1.82, 1.00], [0.34, 0.30, 0.34]);
            for ex in [-0.19, 0.19] {
                part(p, &kit.sphere, kit.m("black"), [ex, 1.99, 0.90], [0.09, 0.11, 0.09]);
                part(p, &kit.cone, body.clone(), [ex * 0.9, 2.22, 0.56], [0.14, 0.24, 0.14]);
            }
            tilted(
                p,
                &kit.cone,
                kit.m("gold"),
                [0.0, 2.42, 0.76],
                Quat::from_rotation_x(0.28),
                [0.15, 0.62, 0.15],
            );
            for k in 0..5 {
                let f = k as f32;
                part(
                    p,
                    &kit.sphere,
                    kit.m(["rb0", "rb1", "rb2", "rb3", "rb4"][k]),
                    [0.0, 2.14 - f * 0.20, 0.44 - f * 0.11],
                    [0.24, 0.30, 0.30],
                );
            }
            for k in 0..4 {
                let f = k as f32;
                part(
                    p,
                    &kit.sphere,
                    kit.m(["rb5", "rb4", "rb2", "rb0"][k]),
                    [0.0, 1.16 - f * 0.17, -0.66 - f * 0.12],
                    [0.24, 0.28, 0.30],
                );
            }
        })
        .id()
}

/// The princess, facing +Z: pink gown, golden hair, a crown and a star wand.
pub fn spawn_princess(commands: &mut Commands, kit: &Kit, at: Vec3) -> Entity {
    commands
        .spawn((Transform::from_translation(at), Visibility::default()))
        .with_children(|p| {
            part(p, &kit.cone, kit.m("pink"), [0.0, 0.62, 0.0], [1.15, 1.24, 1.15]);
            part(p, &kit.cylinder, kit.m("rose"), [0.0, 0.06, 0.0], [1.20, 0.10, 1.20]);
            part(p, &kit.sphere, kit.m("rose"), [0.0, 1.22, 0.0], [0.52, 0.56, 0.44]);
            for ax in [-0.32, 0.32] {
                tilted(
                    p,
                    &kit.cylinder,
                    kit.m("skin"),
                    [ax, 1.16, 0.06],
                    Quat::from_rotation_z(ax.signum() * 0.55),
                    [0.12, 0.50, 0.12],
                );
            }
            part(p, &kit.sphere, kit.m("skin"), [0.0, 1.70, 0.0], [0.60, 0.60, 0.58]);
            part(p, &kit.sphere, kit.m("hair"), [0.0, 1.76, -0.10], [0.68, 0.64, 0.60]);
            part(p, &kit.sphere, kit.m("hair"), [0.0, 1.30, -0.26], [0.52, 0.90, 0.30]);
            for ex in [-0.13, 0.13] {
                part(p, &kit.sphere, kit.m("black"), [ex, 1.72, 0.27], [0.07, 0.09, 0.05]);
                part(p, &kit.sphere, kit.m("blush"), [ex * 1.55, 1.62, 0.25], [0.11, 0.07, 0.05]);
            }
            part(p, &kit.cylinder, kit.m("gold"), [0.0, 2.04, 0.0], [0.36, 0.12, 0.36]);
            for k in 0..5 {
                let a = k as f32 / 5.0 * TAU;
                part(
                    p,
                    &kit.cone,
                    kit.m("gold"),
                    [a.cos() * 0.15, 2.16, a.sin() * 0.15],
                    [0.09, 0.16, 0.09],
                );
            }
            // Star wand in the right hand
            tilted(
                p,
                &kit.cylinder,
                kit.m("white"),
                [0.52, 1.36, 0.16],
                Quat::from_rotation_z(-0.5),
                [0.05, 0.70, 0.05],
            );
            p.spawn((
                Mesh3d(kit.shapes[STAR].clone()),
                MeshMaterial3d(kit.m("star_lit")),
                Transform::from_xyz(0.70, 1.72, 0.16).with_scale(Vec3::splat(0.20)),
            ));
        })
        .id()
}

/// The castle sits at the back of the meadow, gate facing +Z.
pub fn spawn_castle(commands: &mut Commands, kit: &Kit, at: Vec3) -> Entity {
    commands
        .spawn((Transform::from_translation(at), Visibility::default()))
        .with_children(|p| {
            part(p, &kit.cube, kit.m("blush"), [0.0, 1.30, 0.0], [5.4, 2.6, 2.8]);
            for k in 0..7 {
                let x = -2.4 + k as f32 * 0.8;
                part(p, &kit.cube, kit.m("cream"), [x, 2.78, 1.25], [0.42, 0.36, 0.30]);
            }
            // Gate with a heart above it
            part(p, &kit.cube, kit.m("door"), [0.0, 0.70, 1.42], [1.10, 1.40, 0.10]);
            part(p, &kit.cylinder, kit.m("door"), [0.0, 1.40, 1.42], [1.10, 0.10, 1.10]);
            p.spawn((
                Mesh3d(kit.shapes[HEART].clone()),
                MeshMaterial3d(kit.m("heart")),
                Transform::from_xyz(0.0, 2.20, 1.46).with_scale(Vec3::splat(0.38)),
            ));
            for wx in [-1.7, 1.7] {
                part(p, &kit.cube, kit.m("window"), [wx, 1.50, 1.42], [0.50, 0.66, 0.08]);
            }
            // Three towers with pointed purple roofs and flags
            for (tx, tz, h, r) in [(0.0, -0.4, 5.0, 1.9), (-3.0, 0.9, 3.9, 1.6), (3.0, 0.9, 3.9, 1.6)] {
                part(p, &kit.cylinder, kit.m("cream"), [tx, h * 0.5, tz], [r, h, r]);
                part(p, &kit.cone, kit.m("purple"), [tx, h + 0.75, tz], [r * 1.28, 1.6, r * 1.28]);
                part(p, &kit.cube, kit.m("window"), [tx, h - 0.9, tz + r * 0.5], [0.34, 0.50, 0.08]);
                part(p, &kit.cylinder, kit.m("white"), [tx, h + 1.95, tz], [0.05, 0.9, 0.05]);
                part(p, &kit.cube, kit.m("rose"), [tx + 0.28, h + 2.22, tz], [0.52, 0.30, 0.03]);
            }
        })
        .id()
}

pub fn spawn_flower(commands: &mut Commands, kit: &Kit, at: Vec3, color: usize) -> Entity {
    commands
        .spawn((Transform::from_translation(at), Visibility::default()))
        .with_children(|p| {
            part(p, &kit.cylinder, kit.m("stem"), [0.0, 0.32, 0.0], [0.09, 0.64, 0.09]);
            part(p, &kit.sphere, kit.m("leaf"), [0.16, 0.20, 0.0], [0.30, 0.10, 0.18]);
            part(p, &kit.sphere, kit.m("gold"), [0.0, 0.72, 0.0], [0.26, 0.20, 0.26]);
            for k in 0..6 {
                let a = k as f32 / 6.0 * TAU;
                part(
                    p,
                    &kit.sphere,
                    kit.colors[color].clone(),
                    [a.cos() * 0.26, 0.70, a.sin() * 0.26],
                    [0.30, 0.14, 0.30],
                );
            }
        })
        .id()
}

pub fn spawn_apple_tree(commands: &mut Commands, kit: &Kit, at: Vec3) -> Entity {
    commands
        .spawn((Transform::from_translation(at), Visibility::default()))
        .with_children(|p| {
            part(p, &kit.cylinder, kit.m("trunk"), [0.0, 0.8, 0.0], [0.42, 1.6, 0.42]);
            for (x, y, z, s) in [(0.0, 2.5, 0.0, 2.3), (-0.8, 2.1, 0.2, 1.6), (0.8, 2.0, -0.1, 1.7), (0.1, 2.0, 0.8, 1.5)] {
                part(p, &kit.sphere, kit.m("leaf"), [x, y, z], [s, s * 0.9, s]);
            }
            for (x, y, z) in [(-0.7, 2.3, 0.9), (0.6, 2.7, 0.85), (0.0, 1.9, 1.1), (1.2, 2.0, 0.4), (-1.2, 2.0, 0.3)] {
                part(p, &kit.sphere, kit.m("red"), [x, y, z], [0.30, 0.30, 0.30]);
            }
        })
        .id()
}

pub fn spawn_cloud(commands: &mut Commands, kit: &Kit, at: Vec3) -> Entity {
    commands
        .spawn((Transform::from_translation(at), Visibility::default()))
        .with_children(|p| {
            for (x, y, s) in [(-1.3, 0.0, 1.6), (0.0, 0.35, 2.1), (1.3, 0.05, 1.7), (0.3, -0.2, 1.8)] {
                p.spawn((
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.m("cloud")),
                    Transform::from_xyz(x, y, 0.0).with_scale(Vec3::new(s, s * 0.72, s * 0.8)),
                    NotShadowCaster,
                ));
            }
        })
        .id()
}

pub fn spawn_sun(commands: &mut Commands, kit: &Kit, at: Vec3) -> Entity {
    commands
        .spawn((Transform::from_translation(at), Visibility::default()))
        .with_children(|p| {
            p.spawn((
                Mesh3d(kit.sphere.clone()),
                MeshMaterial3d(kit.m("sun")),
                Transform::from_scale(Vec3::splat(2.6)),
                NotShadowCaster,
            ));
            for k in 0..10 {
                let a = k as f32 / 10.0 * TAU;
                p.spawn((
                    Mesh3d(kit.cone.clone()),
                    MeshMaterial3d(kit.m("sun")),
                    Transform::from_xyz(a.cos() * 1.85, a.sin() * 1.85, 0.0)
                        .with_rotation(Quat::from_rotation_z(a - PI / 2.0))
                        .with_scale(Vec3::new(0.5, 0.9, 0.3)),
                    NotShadowCaster,
                ));
            }
        })
        .id()
}

pub fn spawn_moon(commands: &mut Commands, kit: &Kit, at: Vec3) -> Entity {
    commands
        .spawn((
            Mesh3d(kit.sphere.clone()),
            MeshMaterial3d(kit.m("moon")),
            Transform::from_translation(at).with_scale(Vec3::splat(2.4)),
            NotShadowCaster,
        ))
        .id()
}

/// Six rainbow bands as children of one root, so the whole arch can be scaled in and out.
pub fn spawn_rainbow(commands: &mut Commands, kit: &Kit, meshes: &mut Assets<Mesh>, at: Vec3) -> Entity {
    commands
        .spawn((
            Transform::from_translation(at).with_scale(Vec3::splat(0.001)),
            Visibility::default(),
        ))
        .with_children(|p| {
            for (k, mat) in kit.rainbow.iter().enumerate() {
                let outer = 13.0 - k as f32 * 0.55;
                p.spawn((
                    Mesh3d(meshes.add(arc_mesh(outer - 0.55, outer))),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0.0, 0.0, k as f32 * 0.01),
                    NotShadowCaster,
                ));
            }
        })
        .id()
}
