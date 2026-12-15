//! Little Kingdom: a gentle island toy for very young children.
//!
//! Everything is a single tap or click. There is no text, no score to lose and no way to fail.
//! Now and then a unicorn makes a wish (a coloured shape in a thought bubble) and the child
//! finds the matching gem; five granted wishes light five stars and bring out the rainbow.

mod art;
mod audio;

use art::*;
use audio::{Audio, Sfx};
use bevy::app::AppExit;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::{MonitorSelection, WindowMode};
use std::f32::consts::{PI, TAU};
use std::path::PathBuf;

// ---------------------------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------------------------

#[derive(Resource)]
struct Rng(u64);

impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.f() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

/// A random spot on the meadow that is not inside the castle.
fn meadow_point(rng: &mut Rng) -> Vec3 {
    loop {
        let a = rng.f() * TAU;
        let r = rng.f().sqrt() * 9.2;
        let p = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        if !(p.z < -3.4 && p.x.abs() < 4.9) {
            return p;
        }
    }
}

fn data_dir() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("little-kingdom")
}

fn load_progress() -> u32 {
    std::fs::read_to_string(data_dir().join("wishes-granted"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn save_progress(done: u32) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("wishes-granted"), done.to_string());
}

fn assets_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("LITTLE_KINGDOM_ASSETS") {
        return PathBuf::from(dir);
    }
    let beside_exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("assets")));
    if let Some(dir) = beside_exe.filter(|d| d.exists()) {
        return dir;
    }
    let cwd = std::env::current_dir().unwrap_or_default().join("assets");
    if cwd.exists() {
        return cwd;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// Sizes chosen so a small child can see and hit everything easily.
const UNICORN_SIZE: f32 = 1.5;
const FLOWER_SIZE: f32 = 1.9;
const GEM_SIZE: f32 = 1.3;

// ---------------------------------------------------------------------------------------------
// Components and resources
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TapKind {
    Ground,
    Unicorn,
    Princess,
    Flower,
    Tree,
    Castle,
    Sun,
    Moon,
    Cloud,
    Gem,
}

/// Something a tap can land on: a generous ball of `radius` centred `lift` above the entity.
#[derive(Component)]
struct Tappable {
    kind: TapKind,
    radius: f32,
    lift: f32,
}

struct Tap {
    kind: TapKind,
    entity: Option<Entity>,
    point: Vec3,
}

/// Taps resolved this frame; every reacting system reads it, the last system clears it.
#[derive(Resource, Default)]
struct Taps(Vec<Tap>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum UMode {
    Graze,
    Walk,
    Dance,
    Eat,
    Wish,
    Sleep,
}

#[derive(Component)]
struct Unicorn {
    mode: UMode,
    timer: f32,
    target: Vec3,
    speed: f32,
    facing: f32,
    phase: f32,
    apple: Option<Entity>,
    wishing: bool,
    sleep_spot: Vec3,
}

#[derive(Component)]
struct Princess {
    target: Option<Vec3>,
    twirl: f32,
    facing: f32,
}

#[derive(Component)]
struct Flower {
    color: usize,
    squish: f32,
}

#[derive(Component)]
struct AppleTree {
    cooldown: f32,
}

#[derive(Component)]
struct Apple {
    fall_speed: f32,
    landed: bool,
    claimed: bool,
    age: f32,
}

#[derive(Component)]
struct Cloud {
    rain: f32,
    drip: f32,
    speed: f32,
}

#[derive(Component)]
struct Gem {
    correct: bool,
    home: Vec3,
    phase: f32,
    wobble: f32,
    hint: bool,
    leaving: f32,
}

/// The thought bubble that floats over the unicorn making a wish.
#[derive(Component)]
struct Bubble {
    owner: Entity,
}

#[derive(Component)]
struct Particle {
    vel: Vec3,
    life: f32,
    max: f32,
    spin: f32,
    gravity: f32,
    size: f32,
}

#[derive(Component)]
struct CounterStar(u32);

#[derive(Component)]
struct NightStar(f32);

#[derive(Component)]
struct Trophy;

#[derive(Resource)]
struct Scene {
    night: bool,
    /// 0 by day, 1 at night, easing between the two
    night_k: f32,
    rainbow_time: f32,
    rainbow: Entity,
    sun: Entity,
    moon: Entity,
    castle_at: Vec3,
    frame: u32,
    esc_held: f32,
    shots: Option<PathBuf>,
}

struct ActiveWish {
    unicorn: Entity,
    age: f32,
}

#[derive(Resource)]
struct Wishes {
    timer: f32,
    /// Wishes granted over all play sessions
    done: u32,
    /// Stars lit towards the next rainbow party (0..=5)
    lit: u32,
    party: f32,
    firework: f32,
    active: Option<ActiveWish>,
}

#[derive(Clone, Copy)]
enum Burst {
    Hearts,
    Stars,
    Sparkle(usize),
    Drops,
}

fn burst(commands: &mut Commands, kit: &Kit, rng: &mut Rng, at: Vec3, count: usize, style: Burst) {
    for _ in 0..count {
        let (mesh, mat, size, up, gravity) = match style {
            Burst::Hearts => (kit.shapes[HEART].clone(), kit.m("heart"), rng.range(0.16, 0.26), rng.range(1.6, 2.8), -0.4),
            Burst::Stars => (kit.shapes[STAR].clone(), kit.m("star_lit"), rng.range(0.14, 0.26), rng.range(3.0, 6.0), 6.0),
            Burst::Sparkle(c) => (kit.sphere.clone(), kit.glow[c % 5].clone(), rng.range(0.10, 0.20), rng.range(1.5, 3.5), 4.0),
            Burst::Drops => (kit.sphere.clone(), kit.m("drop"), rng.range(0.08, 0.13), -6.0, 9.0),
        };
        let spread = if matches!(style, Burst::Drops) { 0.2 } else { 1.6 };
        let life = if matches!(style, Burst::Drops) { 1.3 } else { rng.range(0.8, 1.5) };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(at + Vec3::new(rng.range(-0.3, 0.3), 0.0, rng.range(-0.3, 0.3)))
                .with_scale(Vec3::splat(size)),
            NotShadowCaster,
            Particle {
                vel: Vec3::new(rng.range(-spread, spread), up, rng.range(-spread, spread)),
                life,
                max: life,
                spin: rng.range(-5.0, 5.0),
                gravity,
                size,
            },
        ));
    }
}

// ---------------------------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------------------------

fn main() {
    let shots = std::env::var_os("LITTLE_KINGDOM_SHOTS").map(PathBuf::from);
    let windowed = shots.is_some() || std::env::var_os("LITTLE_KINGDOM_WINDOWED").is_some();
    let assets = assets_dir();
    let audio = Audio::start(&assets.join("sounds"));

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Little Kingdom".into(),
                        resolution: (1440, 900).into(),
                        mode: if windowed {
                            WindowMode::Windowed
                        } else {
                            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                        },
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: assets.to_string_lossy().into_owned(),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.98, 0.86, 0.93)))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(1.0, 0.96, 0.98),
            brightness: 420.0,
            ..default()
        })
        .insert_resource(Rng(0x5EED_CAFE_F00D_1234))
        .insert_resource(Taps::default())
        .insert_resource(audio)
        .insert_resource(ShotsDir(shots))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                gather_taps,
                react_princess,
                react_unicorns,
                react_flowers_and_trees,
                react_sky_and_castle,
                react_gems,
                move_princess,
                move_unicorns,
                animate_flowers,
                fall_apples,
                drift_clouds,
                run_wishes,
                animate_gems,
                animate_particles,
                day_night,
                counter_stars,
                housekeeping,
            )
                .chain(),
        )
        .run();
}

#[derive(Resource)]
struct ShotsDir(Option<PathBuf>);

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut rng: ResMut<Rng>,
    shots: Res<ShotsDir>,
) {
    let kit = Kit::build(&mut meshes, &mut materials);

    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 11.5, 24.5).looking_at(Vec3::new(0.0, 3.2, -2.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.95, 0.86),
            illuminance: 13_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 0.6, -0.9, 0.0)),
    ));

    spawn_island(&mut commands, &kit, &mut meshes);

    let castle_at = Vec3::new(0.0, 0.0, -6.8);
    let castle = spawn_castle(&mut commands, &kit, castle_at);
    commands.entity(castle).insert(Tappable { kind: TapKind::Castle, radius: 3.6, lift: 2.6 });

    // Flowers in all five colours, away from the spot where wishes are made
    let mut placed = 0;
    while placed < 16 {
        let p = meadow_point(&mut rng);
        if p.z < -2.0 || (p.x.abs() < 4.6 && p.z > 1.2 && p.z < 8.0) {
            continue;
        }
        let color = placed % 5;
        let e = spawn_flower(&mut commands, &kit, p, color);
        commands.entity(e).insert((
            Transform::from_translation(p).with_scale(Vec3::splat(FLOWER_SIZE)),
            Flower { color, squish: 0.0 },
            Tappable { kind: TapKind::Flower, radius: 1.15, lift: 1.0 },
        ));
        placed += 1;
    }

    for at in [Vec3::new(-8.2, 0.0, -2.6), Vec3::new(8.4, 0.0, -2.0)] {
        let e = spawn_apple_tree(&mut commands, &kit, at);
        commands.entity(e).insert((
            AppleTree { cooldown: 0.0 },
            Tappable { kind: TapKind::Tree, radius: 1.9, lift: 2.2 },
        ));
    }

    for (k, at) in [Vec3::new(-8.0, 12.6, -7.0), Vec3::new(5.0, 13.5, -9.0), Vec3::new(12.5, 12.4, -6.0)]
        .into_iter()
        .enumerate()
    {
        let e = spawn_cloud(&mut commands, &kit, at);
        commands.entity(e).insert((
            Cloud { rain: 0.0, drip: 0.0, speed: 0.25 + k as f32 * 0.08 },
            Tappable { kind: TapKind::Cloud, radius: 2.4, lift: 0.0 },
        ));
    }

    let sun = spawn_sun(&mut commands, &kit, Vec3::new(-14.0, 13.0, -17.0));
    commands.entity(sun).insert(Tappable { kind: TapKind::Sun, radius: 2.8, lift: 0.0 });
    let moon = spawn_moon(&mut commands, &kit, Vec3::new(14.0, -12.0, -17.0));
    commands.entity(moon).insert(Tappable { kind: TapKind::Moon, radius: 2.8, lift: 0.0 });

    for _ in 0..40 {
        let at = Vec3::new(rng.range(-30.0, 30.0), rng.range(12.2, 15.4), -21.0);
        commands.spawn((
            Mesh3d(kit.sphere.clone()),
            MeshMaterial3d(kit.m("star_lit")),
            Transform::from_translation(at).with_scale(Vec3::ZERO),
            NotShadowCaster,
            NightStar(rng.range(0.14, 0.30)),
        ));
    }

    // Five counting stars above the castle
    for i in 0..5u32 {
        commands.spawn((
            Mesh3d(kit.shapes[STAR].clone()),
            MeshMaterial3d(kit.m("star_dim")),
            // In front of the clouds, so a passing cloud never hides the count
            Transform::from_xyz(-4.2 + i as f32 * 2.1, 12.7, -4.5).with_scale(Vec3::splat(0.8)),
            NotShadowCaster,
            CounterStar(i),
        ));
    }

    let rainbow = spawn_rainbow(&mut commands, &kit, &mut meshes, Vec3::new(0.0, -0.6, -12.0));

    for (k, coat) in ["white", "blush", "lilac", "mint"].into_iter().enumerate() {
        let at = meadow_point(&mut rng);
        let e = spawn_unicorn(&mut commands, &kit, at, coat);
        commands.entity(e).insert((
            Unicorn {
                mode: UMode::Graze,
                timer: 1.0 + k as f32,
                target: at,
                speed: 1.8,
                facing: rng.range(0.0, TAU),
                phase: k as f32 * 1.7,
                apple: None,
                wishing: false,
                sleep_spot: Vec3::new(-6.6 + k as f32 * 1.5, 0.0, -4.6 + (k % 2) as f32 * 1.3),
            },
            Tappable { kind: TapKind::Unicorn, radius: 2.1, lift: 1.9 },
        ));
    }

    let p_at = Vec3::new(2.6, 0.0, 0.6);
    let princess = spawn_princess(&mut commands, &kit, p_at);
    commands.entity(princess).insert((
        Transform::from_translation(p_at).with_scale(Vec3::splat(1.5)),
        Princess { target: None, twirl: 0.0, facing: 0.0 },
        Tappable { kind: TapKind::Princess, radius: 1.6, lift: 1.7 },
    ));

    let done = load_progress();
    for i in 0..(done / 5).min(14) {
        spawn_trophy(&mut commands, &kit, castle_at, i);
    }

    commands.insert_resource(Wishes {
        timer: 9.0,
        done,
        lit: done % 5,
        party: 0.0,
        firework: 0.0,
        active: None,
    });
    commands.insert_resource(Scene {
        night: false,
        night_k: 0.0,
        rainbow_time: 0.0,
        rainbow,
        sun,
        moon,
        castle_at,
        frame: 0,
        esc_held: 0.0,
        shots: shots.0.clone(),
    });
    commands.insert_resource(kit);
}

/// A heart on the castle wall for every rainbow party earned.
fn spawn_trophy(commands: &mut Commands, kit: &Kit, castle_at: Vec3, index: u32) {
    let col = (index % 7) as f32;
    let row = (index / 7) as f32;
    commands.spawn((
        Mesh3d(kit.shapes[HEART].clone()),
        MeshMaterial3d(kit.glow[index as usize % 5].clone()),
        Transform::from_translation(castle_at + Vec3::new(-2.25 + col * 0.75, 0.55 + row * 0.6, 1.5))
            .with_scale(Vec3::splat(0.24)),
        Trophy,
    ));
}

// ---------------------------------------------------------------------------------------------
// Input: every press of the mouse or a finger becomes one tap on the nearest friendly thing
// ---------------------------------------------------------------------------------------------

fn gather_taps(
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    targets: Query<(Entity, &Transform, &Tappable)>,
    mut taps: ResMut<Taps>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    let mut presses: Vec<Vec2> = Vec::new();
    if mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right) {
        if let Some(pos) = windows.single().ok().and_then(|w| w.cursor_position()) {
            presses.push(pos);
        }
    }
    for touch in touches.iter_just_pressed() {
        presses.push(touch.position());
    }
    let Ok((camera, cam_gt)) = cam_q.single() else {
        return;
    };

    for pos in presses {
        let Ok(ray) = camera.viewport_to_world(cam_gt, pos) else {
            continue;
        };
        let dir: Vec3 = *ray.direction;
        let mut best: Option<(f32, Entity, TapKind, Vec3)> = None;
        for (entity, tf, tappable) in &targets {
            let centre = tf.translation + Vec3::Y * tappable.lift;
            let along = (centre - ray.origin).dot(dir);
            if along < 0.0 {
                continue;
            }
            let miss = (ray.origin + dir * along - centre).length();
            // Gems win over anything behind them, so a wish is never blocked by scenery.
            let rank = if tappable.kind == TapKind::Gem { along - 100.0 } else { along };
            if miss <= tappable.radius && best.map_or(true, |(b, ..)| rank < b) {
                best = Some((rank, entity, tappable.kind, centre));
            }
        }
        let tap = match best {
            Some((_, entity, kind, centre)) => Tap { kind, entity: Some(entity), point: centre },
            None => {
                if dir.y.abs() < 0.001 {
                    continue;
                }
                let t = -ray.origin.y / dir.y;
                let point = ray.origin + dir * t;
                if t <= 0.0 || point.length() > MEADOW_RADIUS + 0.6 {
                    continue;
                }
                Tap { kind: TapKind::Ground, entity: None, point }
            }
        };
        // Every tap answers at once with a little sparkle and a tick.
        audio.play_gain(Sfx::Tap, 0.6);
        let sparkle = rng.pick(5);
        burst(&mut commands, &kit, &mut rng, tap.point + Vec3::Y * 0.3, 3, Burst::Sparkle(sparkle));
        taps.0.push(tap);
    }
}

fn react_princess(
    taps: Res<Taps>,
    mut princess: Query<(Entity, &Transform, &mut Princess)>,
    scene: Res<Scene>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    let Ok((entity, tf, mut p)) = princess.single_mut() else {
        return;
    };
    for tap in &taps.0 {
        match tap.kind {
            TapKind::Ground if !scene.night => {
                let mut goal = Vec3::new(tap.point.x, 0.0, tap.point.z);
                if goal.length() > 10.4 {
                    goal = goal.normalize() * 10.4;
                }
                if goal.z < -3.6 && goal.x.abs() < 4.6 {
                    goal.z = -3.6;
                }
                p.target = Some(goal);
            }
            TapKind::Princess if tap.entity == Some(entity) => {
                p.twirl = 1.0;
                audio.play(Sfx::Sparkle);
                burst(&mut commands, &kit, &mut rng, tf.translation + Vec3::Y * 3.3, 6, Burst::Hearts);
            }
            _ => {}
        }
    }
}

fn react_unicorns(
    taps: Res<Taps>,
    mut unicorns: Query<(&Transform, &mut Unicorn)>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    for tap in &taps.0 {
        if tap.kind != TapKind::Unicorn {
            continue;
        }
        let Some((tf, mut u)) = tap.entity.and_then(|e| unicorns.get_mut(e).ok()) else {
            continue;
        };
        audio.play(Sfx::Whinny);
        burst(&mut commands, &kit, &mut rng, tf.translation + Vec3::Y * 3.8, 5, Burst::Hearts);
        if u.mode == UMode::Sleep {
            continue; // a sleepy unicorn just sighs happily
        }
        if u.mode != UMode::Wish && !u.wishing {
            u.mode = UMode::Dance;
            u.timer = 1.4;
        }
    }
}

fn react_flowers_and_trees(
    taps: Res<Taps>,
    mut flowers: Query<(&Transform, &mut Flower)>,
    mut trees: Query<(&Transform, &mut AppleTree)>,
    apples: Query<&Apple>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    for tap in &taps.0 {
        let Some(entity) = tap.entity else {
            continue;
        };
        if tap.kind == TapKind::Flower {
            if let Ok((tf, mut flower)) = flowers.get_mut(entity) {
                flower.squish = 1.0;
                audio.play(Sfx::Note(flower.color as u8));
                burst(&mut commands, &kit, &mut rng, tf.translation + Vec3::Y * 1.5, 6, Burst::Sparkle(flower.color));
            }
        } else if tap.kind == TapKind::Tree {
            if let Ok((tf, mut tree)) = trees.get_mut(entity) {
                if tree.cooldown > 0.0 || apples.iter().count() >= 6 {
                    audio.play_gain(Sfx::Boop, 0.5);
                    continue;
                }
                tree.cooldown = 0.6;
                audio.play(Sfx::Pop);
                let at = tf.translation + Vec3::new(rng.range(-1.0, 1.0), 2.4, rng.range(0.9, 1.6));
                commands.spawn((
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.m("red")),
                    Transform::from_translation(at).with_scale(Vec3::splat(0.42)),
                    Apple { fall_speed: 0.0, landed: false, claimed: false, age: 0.0 },
                ));
            }
        }
    }
}

fn react_sky_and_castle(
    taps: Res<Taps>,
    mut scene: ResMut<Scene>,
    mut clouds: Query<&mut Cloud>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    for tap in &taps.0 {
        match tap.kind {
            TapKind::Sun | TapKind::Moon => {
                scene.night = !scene.night;
                audio.set_night(scene.night);
                audio.play(if scene.night { Sfx::Twinkle } else { Sfx::Fanfare });
            }
            TapKind::Cloud => {
                if let Some(mut cloud) = tap.entity.and_then(|e| clouds.get_mut(e).ok()) {
                    if cloud.rain <= 0.0 {
                        cloud.rain = 3.2;
                        audio.play(Sfx::Splash);
                    }
                }
            }
            TapKind::Castle => {
                audio.play(Sfx::Bell);
                for dx in [-3.0, 0.0, 3.0] {
                    burst(&mut commands, &kit, &mut rng, scene.castle_at + Vec3::new(dx, 6.4, 0.4), 7, Burst::Stars);
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Characters
// ---------------------------------------------------------------------------------------------

fn turn_towards(current: f32, wanted: f32, amount: f32) -> f32 {
    let mut diff = (wanted - current) % TAU;
    if diff > PI {
        diff -= TAU;
    } else if diff < -PI {
        diff += TAU;
    }
    current + diff * amount.min(1.0)
}

fn move_princess(time: Res<Time>, scene: Res<Scene>, mut q: Query<(&mut Transform, &mut Princess)>) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let Ok((mut tf, mut p)) = q.single_mut() else {
        return;
    };
    if scene.night {
        p.target = Some(scene.castle_at + Vec3::new(0.0, 0.0, 2.3));
    }
    let mut walking = false;
    if let Some(goal) = p.target {
        let flat = Vec3::new(goal.x - tf.translation.x, 0.0, goal.z - tf.translation.z);
        let dist = flat.length();
        if dist < 0.15 {
            p.target = None;
        } else {
            walking = true;
            let step = (3.4 * dt).min(dist);
            tf.translation += flat / dist * step;
            p.facing = turn_towards(p.facing, flat.x.atan2(flat.z), dt * 9.0);
        }
    } else {
        // Standing still, she turns to face the child.
        p.facing = turn_towards(p.facing, 0.0, dt * 3.0);
    }
    p.twirl = (p.twirl - dt * 0.9).max(0.0);
    let spin = p.twirl * TAU * 2.0;
    tf.translation.y = if walking { (now * 9.0).sin().abs() * 0.10 } else { 0.0 } + (p.twirl * PI).sin() * 0.5;
    tf.rotation = Quat::from_rotation_y(p.facing + spin);
}

fn move_unicorns(
    time: Res<Time>,
    scene: Res<Scene>,
    mut unicorns: Query<(&mut Transform, &mut Unicorn), Without<Apple>>,
    apples: Query<&Transform, With<Apple>>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    for (mut tf, mut u) in &mut unicorns {
        // Bedtime overrides everything except a wish in progress being cleared elsewhere.
        if scene.night {
            let flat = Vec3::new(u.sleep_spot.x - tf.translation.x, 0.0, u.sleep_spot.z - tf.translation.z);
            if flat.length() > 0.3 {
                u.mode = UMode::Walk;
                u.target = u.sleep_spot;
                u.speed = 3.0;
                u.apple = None;
            } else if u.mode != UMode::Sleep {
                u.mode = UMode::Sleep;
            }
        } else if u.mode == UMode::Sleep {
            u.mode = UMode::Graze;
            u.timer = rng.range(0.3, 1.5);
        }

        let mut hop = 0.0;
        let mut lie = 0.0;
        match u.mode {
            UMode::Graze => {
                u.timer -= dt;
                if u.timer <= 0.0 {
                    u.target = meadow_point(&mut rng);
                    u.speed = 1.8;
                    u.mode = UMode::Walk;
                }
            }
            UMode::Walk => {
                // An apple that has vanished is no longer worth the trip.
                if let Some(apple) = u.apple {
                    match apples.get(apple) {
                        Ok(at) => u.target = Vec3::new(at.translation.x, 0.0, at.translation.z - 1.4),
                        Err(_) => u.apple = None,
                    }
                }
                let flat = Vec3::new(u.target.x - tf.translation.x, 0.0, u.target.z - tf.translation.z);
                let dist = flat.length();
                if dist < 0.25 {
                    if let Some(apple) = u.apple.take() {
                        commands.entity(apple).try_despawn();
                        audio.play(Sfx::Munch);
                        burst(&mut commands, &kit, &mut rng, tf.translation + Vec3::Y * 3.8, 4, Burst::Hearts);
                        u.mode = UMode::Eat;
                        u.timer = 1.3;
                    } else if u.wishing {
                        u.mode = UMode::Wish;
                    } else {
                        u.mode = UMode::Graze;
                        u.timer = rng.range(1.5, 5.0);
                    }
                } else {
                    let step = (u.speed * dt).min(dist);
                    tf.translation += flat / dist * step;
                    u.facing = turn_towards(u.facing, flat.x.atan2(flat.z), dt * 7.0);
                    hop = (now * u.speed * 3.2 + u.phase).sin().abs() * 0.16;
                }
            }
            UMode::Dance => {
                u.timer -= dt;
                u.facing += dt * TAU * 1.4;
                hop = (u.timer * 9.0).sin().abs() * 0.55;
                if u.timer <= 0.0 {
                    u.mode = if u.wishing { UMode::Wish } else { UMode::Graze };
                    u.timer = rng.range(1.0, 3.0);
                }
            }
            UMode::Eat => {
                u.timer -= dt;
                hop = (u.timer * 12.0).sin().abs() * 0.08;
                if u.timer <= 0.0 {
                    u.mode = UMode::Graze;
                    u.timer = rng.range(1.0, 3.0);
                }
            }
            UMode::Wish => {
                u.facing = turn_towards(u.facing, 0.0, dt * 5.0);
                hop = (now * 2.4 + u.phase).sin().abs() * 0.10;
            }
            UMode::Sleep => {
                u.facing = turn_towards(u.facing, 0.6, dt * 2.0);
                lie = 1.0;
            }
        }
        tf.translation.y = hop - lie * 0.45;
        tf.rotation = Quat::from_rotation_y(u.facing) * Quat::from_rotation_z(lie * 0.16);
        let breathe = 1.0 + lie * (now * 1.4 + u.phase).sin() * 0.025;
        tf.scale = Vec3::new(UNICORN_SIZE, UNICORN_SIZE * breathe, UNICORN_SIZE);
    }
}

fn animate_flowers(time: Res<Time>, mut flowers: Query<(&mut Transform, &mut Flower)>) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    for (mut tf, mut f) in &mut flowers {
        f.squish = (f.squish - dt * 1.6).max(0.0);
        let bounce = (f.squish * PI * 3.0).sin() * f.squish * 0.45;
        let sway = (now * 1.3 + tf.translation.x).sin() * 0.06;
        tf.scale = Vec3::new(FLOWER_SIZE - bounce * 0.3, FLOWER_SIZE + bounce, FLOWER_SIZE - bounce * 0.3);
        tf.rotation = Quat::from_rotation_z(sway);
    }
}

fn fall_apples(
    time: Res<Time>,
    scene: Res<Scene>,
    mut apples: Query<(Entity, &mut Transform, &mut Apple), Without<Unicorn>>,
    mut unicorns: Query<(&Transform, &mut Unicorn)>,
    mut trees: Query<&mut AppleTree>,
    mut commands: Commands,
    audio: Res<Audio>,
) {
    let dt = time.delta_secs().min(0.05);
    for mut tree in &mut trees {
        tree.cooldown = (tree.cooldown - dt).max(0.0);
    }
    for (entity, mut tf, mut apple) in &mut apples {
        apple.age += dt;
        if !apple.landed {
            apple.fall_speed += 14.0 * dt;
            tf.translation.y -= apple.fall_speed * dt;
            if tf.translation.y <= 0.22 {
                tf.translation.y = 0.22;
                apple.landed = true;
                audio.play_gain(Sfx::Boop, 0.45);
            }
            continue;
        }
        if apple.age > 45.0 {
            commands.entity(entity).despawn();
            continue;
        }
        // Call the nearest unicorn that has nothing better to do.
        let still_wanted = unicorns.iter().any(|(_, u)| u.apple == Some(entity));
        if apple.claimed && still_wanted {
            continue;
        }
        apple.claimed = false;
        if scene.night {
            continue;
        }
        let nearest = unicorns
            .iter_mut()
            .filter(|(_, u)| {
                u.apple.is_none() && !u.wishing && matches!(u.mode, UMode::Graze | UMode::Walk)
            })
            .min_by(|a, b| {
                let da = a.0.translation.distance_squared(tf.translation);
                let db = b.0.translation.distance_squared(tf.translation);
                da.partial_cmp(&db).unwrap()
            });
        if let Some((_, mut u)) = nearest {
            u.apple = Some(entity);
            u.mode = UMode::Walk;
            u.speed = 4.2;
            apple.claimed = true;
        }
    }
}

fn drift_clouds(
    time: Res<Time>,
    mut clouds: Query<(&mut Transform, &mut Cloud), Without<Flower>>,
    mut flowers: Query<&mut Flower>,
    mut scene: ResMut<Scene>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    let dt = time.delta_secs().min(0.05);
    for (mut tf, mut cloud) in &mut clouds {
        tf.translation.x += cloud.speed * dt;
        if tf.translation.x > 19.0 {
            tf.translation.x = -19.0;
        }
        if cloud.rain > 0.0 {
            cloud.rain -= dt;
            cloud.drip -= dt;
            if cloud.drip <= 0.0 {
                cloud.drip = 0.06;
                let under = tf.translation + Vec3::new(rng.range(-1.8, 1.8), -0.8, rng.range(-0.6, 0.6));
                burst(&mut commands, &kit, &mut rng, under, 1, Burst::Drops);
            }
            if cloud.rain <= 0.0 {
                // After the shower every flower perks up and the rainbow comes out.
                for mut f in &mut flowers {
                    f.squish = 1.0;
                }
                scene.rainbow_time = scene.rainbow_time.max(9.0);
                audio.play(Sfx::Sparkle);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Wishes: match a colour or a shape, count to five
// ---------------------------------------------------------------------------------------------

/// Picks what the unicorn wishes for and what else is on offer. Early wishes differ only in
/// colour, later ones only in shape, and after that in both.
fn wish_choices(done: u32, rng: &mut Rng) -> Vec<(usize, usize)> {
    let count = if done < 2 { 2 } else { 3 };
    let shape = rng.pick(SHAPE_COUNT);
    let color = rng.pick(5);
    let mut out = vec![(shape, color)];
    let mut guard = 0;
    while out.len() < count && guard < 200 {
        guard += 1;
        let candidate = if done < 4 {
            (shape, rng.pick(5))
        } else if done < 8 {
            (rng.pick(SHAPE_COUNT), color)
        } else {
            (rng.pick(SHAPE_COUNT), rng.pick(5))
        };
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    }
    out
}

fn clear_wish(
    commands: &mut Commands,
    unicorns: &mut Query<(Entity, &mut Unicorn)>,
    gems: &mut Query<(Entity, &Transform, &mut Gem)>,
    bubbles: &Query<Entity, With<Bubble>>,
    wish: &ActiveWish,
) {
    if let Ok((_, mut u)) = unicorns.get_mut(wish.unicorn) {
        u.wishing = false;
        if u.mode == UMode::Wish {
            u.mode = UMode::Graze;
            u.timer = 0.5;
        }
    }
    for (_, _, mut gem) in gems.iter_mut() {
        if gem.leaving <= 0.0 {
            gem.leaving = 0.5;
        }
    }
    for bubble in bubbles.iter() {
        commands.entity(bubble).despawn();
    }
}

fn react_gems(
    taps: Res<Taps>,
    mut wishes: ResMut<Wishes>,
    mut scene: ResMut<Scene>,
    mut unicorns: Query<(Entity, &mut Unicorn)>,
    unicorn_at: Query<&Transform, With<Unicorn>>,
    mut gems: Query<(Entity, &Transform, &mut Gem)>,
    bubbles: Query<Entity, With<Bubble>>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    for tap in &taps.0 {
        if tap.kind != TapKind::Gem {
            continue;
        }
        let Some(entity) = tap.entity else {
            continue;
        };
        let Ok((_, gem_tf, mut gem)) = gems.get_mut(entity) else {
            continue;
        };
        if gem.leaving > 0.0 {
            continue;
        }
        let gem_at = gem_tf.translation;
        if !gem.correct {
            // Never a failure: the wrong gem giggles and the right one starts to glow bigger.
            gem.wobble = 1.0;
            audio.play(Sfx::Boop);
            for (_, _, mut other) in gems.iter_mut() {
                if other.correct {
                    other.hint = true;
                }
            }
            continue;
        }
        let Some(wish) = wishes.active.take() else {
            continue;
        };
        gem.leaving = 0.9;
        burst(&mut commands, &kit, &mut rng, gem_at, 14, Burst::Stars);
        if let Ok(at) = unicorn_at.get(wish.unicorn) {
            burst(&mut commands, &kit, &mut rng, at.translation + Vec3::Y * 3.8, 8, Burst::Hearts);
        }
        clear_wish(&mut commands, &mut unicorns, &mut gems, &bubbles, &wish);
        if let Ok((_, mut u)) = unicorns.get_mut(wish.unicorn) {
            u.mode = UMode::Dance;
            u.timer = 2.0;
        }

        wishes.done += 1;
        wishes.lit += 1;
        save_progress(wishes.done);
        audio.play(Sfx::Note(wishes.lit as u8 + 1));
        if wishes.lit >= 5 {
            // Five stars: a rainbow party, and a new heart for the castle wall.
            wishes.party = 7.0;
            wishes.timer = 16.0;
            scene.rainbow_time = 12.0;
            audio.play(Sfx::Fanfare);
            audio.play(Sfx::Bell);
            let earned = wishes.done / 5;
            if earned >= 1 && earned <= 14 {
                spawn_trophy(&mut commands, &kit, scene.castle_at, earned - 1);
            }
        } else {
            wishes.timer = 11.0;
            audio.play_gain(Sfx::Fanfare, 0.7);
        }
    }
}

fn run_wishes(
    time: Res<Time>,
    mut wishes: ResMut<Wishes>,
    scene: Res<Scene>,
    mut unicorns: Query<(Entity, &mut Unicorn)>,
    mut gems: Query<(Entity, &Transform, &mut Gem)>,
    bubbles: Query<Entity, With<Bubble>>,
    mut commands: Commands,
    kit: Res<Kit>,
    audio: Res<Audio>,
    mut rng: ResMut<Rng>,
) {
    let dt = time.delta_secs().min(0.05);

    if wishes.party > 0.0 {
        wishes.party -= dt;
        wishes.firework -= dt;
        if wishes.firework <= 0.0 {
            wishes.firework = 0.35;
            let at = Vec3::new(rng.range(-9.0, 9.0), rng.range(5.0, 9.0), rng.range(-6.0, 2.0));
            burst(&mut commands, &kit, &mut rng, at, 10, Burst::Stars);
            let c = rng.pick(5);
            burst(&mut commands, &kit, &mut rng, at, 8, Burst::Sparkle(c));
            audio.play_gain(Sfx::Note(rng.pick(8) as u8), 0.6);
        }
        if wishes.party <= 0.0 {
            wishes.lit = 0;
        }
        return;
    }

    if let Some(mut wish) = wishes.active.take() {
        wish.age += dt;
        if scene.night || wish.age > 55.0 {
            // Bedtime, or the child is busy elsewhere: the wish quietly goes away.
            clear_wish(&mut commands, &mut unicorns, &mut gems, &bubbles, &wish);
            wishes.timer = 14.0;
        } else {
            wishes.active = Some(wish);
        }
        return;
    }
    if scene.night {
        return;
    }
    wishes.timer -= dt;
    if wishes.timer > 0.0 {
        return;
    }

    // Start a new wish with a unicorn that is free.
    let free: Vec<Entity> = unicorns
        .iter()
        .filter(|(_, u)| u.apple.is_none() && matches!(u.mode, UMode::Graze | UMode::Walk))
        .map(|(e, _)| e)
        .collect();
    if free.is_empty() {
        wishes.timer = 2.0;
        return;
    }
    let chosen = free[rng.pick(free.len())];
    if let Ok((_, mut u)) = unicorns.get_mut(chosen) {
        u.wishing = true;
        u.mode = UMode::Walk;
        u.target = Vec3::new(0.0, 0.0, 2.4);
        u.speed = 3.2;
    }

    let choices = wish_choices(wishes.done, &mut rng);
    let (want_shape, want_color) = choices[0];
    // Shuffle which place the right answer sits in.
    let mut order: Vec<usize> = (0..choices.len()).collect();
    for i in (1..order.len()).rev() {
        order.swap(i, rng.pick(i + 1));
    }
    let spacing = if choices.len() == 2 { 4.6 } else { 3.6 };
    for (slot, &which) in order.iter().enumerate() {
        let (shape, color) = choices[which];
        let x = (slot as f32 - (choices.len() as f32 - 1.0) * 0.5) * spacing;
        let home = Vec3::new(x, 2.0, 6.6);
        commands.spawn((
            Mesh3d(kit.shapes[shape].clone()),
            MeshMaterial3d(kit.glow[color].clone()),
            Transform::from_translation(home).with_scale(Vec3::ZERO),
            NotShadowCaster,
            Gem {
                correct: which == 0,
                home,
                phase: slot as f32 * 1.3,
                wobble: 0.0,
                hint: false,
                leaving: 0.0,
            },
            Tappable { kind: TapKind::Gem, radius: 1.8, lift: 0.0 },
        ));
    }

    commands
        .spawn((Transform::from_xyz(0.0, -50.0, 0.0), Visibility::default(), Bubble { owner: chosen }))
        .with_children(|p| {
            for (x, y, s) in [(0.0, 0.0, 1.9), (-0.75, -0.25, 1.1), (0.75, -0.2, 1.2), (0.1, 0.45, 1.3)] {
                p.spawn((
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.m("bubble")),
                    Transform::from_xyz(x, y, -0.2).with_scale(Vec3::new(s, s * 0.85, 0.5)),
                    NotShadowCaster,
                ));
            }
            for (x, y, s) in [(-0.5, -1.05, 0.34), (-0.75, -1.5, 0.22)] {
                p.spawn((
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.m("bubble")),
                    Transform::from_xyz(x, y, -0.2).with_scale(Vec3::splat(s)),
                    NotShadowCaster,
                ));
            }
            p.spawn((
                Mesh3d(kit.shapes[want_shape].clone()),
                MeshMaterial3d(kit.glow[want_color].clone()),
                Transform::from_xyz(0.0, 0.05, 0.25).with_scale(Vec3::splat(0.62)),
                NotShadowCaster,
            ));
        });

    wishes.active = Some(ActiveWish { unicorn: chosen, age: 0.0 });
    audio.play(Sfx::Twinkle);
}

fn animate_gems(
    time: Res<Time>,
    mut gems: Query<(Entity, &mut Transform, &mut Gem), Without<Bubble>>,
    mut bubbles: Query<(Entity, &mut Transform, &Bubble), Without<Gem>>,
    owners: Query<&Transform, (With<Unicorn>, Without<Gem>, Without<Bubble>)>,
    mut commands: Commands,
) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    for (entity, mut tf, mut gem) in &mut gems {
        gem.wobble = (gem.wobble - dt * 1.8).max(0.0);
        let mut size = GEM_SIZE * (1.0 + (now * 2.0 + gem.phase).sin() * 0.05);
        if gem.hint {
            size *= 1.18 + (now * 6.0).sin() * 0.14;
        }
        if gem.leaving > 0.0 {
            gem.leaving -= dt;
            size *= (gem.leaving / 0.5).clamp(0.0, 1.0);
            if gem.correct {
                tf.translation.y += dt * 4.0;
            }
            if gem.leaving <= 0.0 {
                commands.entity(entity).despawn();
                continue;
            }
        } else {
            // Grow in when the wish appears
            let grown = (tf.scale.x / GEM_SIZE + dt * 2.5).min(1.0);
            size *= grown.max(0.05);
            tf.translation = gem.home
                + Vec3::new((gem.wobble * 26.0).sin() * gem.wobble * 0.35, (now * 1.6 + gem.phase).sin() * 0.16, 0.0);
        }
        tf.scale = Vec3::splat(size.max(0.001));
        tf.rotation = Quat::from_rotation_y((now * 0.9 + gem.phase).sin() * 0.5);
    }
    for (entity, mut tf, bubble) in &mut bubbles {
        match owners.get(bubble.owner) {
            Ok(owner) => {
                tf.translation = owner.translation + Vec3::new(2.3, 6.1 + (now * 1.8).sin() * 0.1, 0.4);
            }
            Err(_) => commands.entity(entity).despawn(),
        }
    }
}

fn animate_particles(
    time: Res<Time>,
    mut particles: Query<(Entity, &mut Transform, &mut Particle)>,
    mut commands: Commands,
) {
    let dt = time.delta_secs().min(0.05);
    for (entity, mut tf, mut p) in &mut particles {
        p.life -= dt;
        if p.life <= 0.0 || tf.translation.y < -0.5 {
            commands.entity(entity).despawn();
            continue;
        }
        p.vel.y -= p.gravity * dt;
        tf.translation += p.vel * dt;
        tf.rotate_y(p.spin * dt);
        let k = (p.life / p.max).clamp(0.0, 1.0);
        tf.scale = Vec3::splat(p.size * (0.25 + 0.75 * k.sqrt()));
    }
}

// ---------------------------------------------------------------------------------------------
// Sky, counting stars, and the grown-up controls
// ---------------------------------------------------------------------------------------------

fn day_night(
    time: Res<Time>,
    mut scene: ResMut<Scene>,
    mut sky: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut sunlight: Query<&mut DirectionalLight>,
    mut movers: Query<&mut Transform, Without<NightStar>>,
    mut stars: Query<(&mut Transform, &NightStar)>,
) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let goal = if scene.night { 1.0 } else { 0.0 };
    scene.night_k += (goal - scene.night_k) * (dt * 1.6).min(1.0);
    let k = scene.night_k;
    let mix = |a: f32, b: f32| a + (b - a) * k;

    sky.0 = Color::srgb(mix(0.98, 0.13), mix(0.86, 0.12), mix(0.93, 0.32));
    ambient.brightness = mix(420.0, 150.0);
    ambient.color = Color::srgb(mix(1.0, 0.70), mix(0.96, 0.76), mix(0.98, 1.0));
    for mut light in &mut sunlight {
        light.illuminance = mix(13_000.0, 2_200.0);
        light.color = Color::srgb(mix(1.0, 0.72), mix(0.95, 0.80), mix(0.86, 1.0));
    }
    if let Ok(mut tf) = movers.get_mut(scene.sun) {
        tf.translation.y = mix(13.0, -12.0);
        tf.rotation = Quat::from_rotation_z(now * 0.15);
    }
    if let Ok(mut tf) = movers.get_mut(scene.moon) {
        tf.translation.y = mix(-12.0, 13.0);
    }
    for (mut tf, star) in &mut stars {
        let twinkle = 0.8 + (now * 2.0 + tf.translation.x).sin() * 0.2;
        tf.scale = Vec3::splat(star.0 * k * twinkle);
    }

    // The rainbow grows out of the ground and sinks back again.
    scene.rainbow_time = (scene.rainbow_time - dt).max(0.0);
    if let Ok(mut tf) = movers.get_mut(scene.rainbow) {
        let want = if scene.rainbow_time > 0.0 { 1.0 } else { 0.001 };
        let s = tf.scale.x + (want - tf.scale.x) * (dt * 2.2).min(1.0);
        tf.scale = Vec3::splat(s);
    }
}

fn counter_stars(
    time: Res<Time>,
    wishes: Res<Wishes>,
    kit: Res<Kit>,
    mut stars: Query<(&CounterStar, &mut MeshMaterial3d<StandardMaterial>, &mut Transform)>,
) {
    let now = time.elapsed_secs();
    let lit_mat = kit.m("star_lit");
    let dim_mat = kit.m("star_dim");
    for (star, mut mat, mut tf) in &mut stars {
        let lit = star.0 < wishes.lit;
        let want = if lit { &lit_mat } else { &dim_mat };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
        let pulse = if lit { 0.95 + (now * 3.0 + star.0 as f32).sin() * 0.09 } else { 0.76 };
        tf.scale = Vec3::splat(pulse);
        tf.rotation = Quat::from_rotation_z((now * 0.8 + star.0 as f32).sin() * 0.15);
    }
}

fn housekeeping(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut taps: ResMut<Taps>,
    mut scene: ResMut<Scene>,
    mut wishes: ResMut<Wishes>,
    audio: Res<Audio>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    targets: Query<(Entity, &Transform, &Tappable)>,
    gems: Query<(Entity, &Gem)>,
) {
    taps.0.clear();

    // Grown-ups leave by holding Escape for a moment; a stray key press does nothing.
    if keys.pressed(KeyCode::Escape) {
        scene.esc_held += time.delta_secs();
        if scene.esc_held > 1.5 {
            exit.write(AppExit::Success);
        }
    } else {
        scene.esc_held = 0.0;
    }

    // Capture mode for checking the look without opening a window on the desktop.
    scene.frame += 1;
    let Some(dir) = scene.shots.clone() else {
        return;
    };
    // A pretend child: taps one of each kind of thing, then answers the wish wrongly and rightly.
    let pretend_tap = |kind: TapKind, taps: &mut Taps| {
        if let Some((entity, tf, t)) = targets.iter().find(|(_, _, t)| t.kind == kind) {
            taps.0.push(Tap { kind, entity: Some(entity), point: tf.translation + Vec3::Y * t.lift });
        }
    };
    match scene.frame {
        4 => wishes.timer = 0.0,
        20 => pretend_tap(TapKind::Tree, &mut taps),
        26 => pretend_tap(TapKind::Flower, &mut taps),
        30 => pretend_tap(TapKind::Cloud, &mut taps),
        34 => pretend_tap(TapKind::Unicorn, &mut taps),
        38 => pretend_tap(TapKind::Princess, &mut taps),
        42 => pretend_tap(TapKind::Castle, &mut taps),
        46 => taps.0.push(Tap { kind: TapKind::Ground, entity: None, point: Vec3::new(-5.0, 0.0, 4.0) }),
        96 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(dir.join("day_wish.png")));
        }
        100 | 112 => {
            let want_correct = scene.frame == 112;
            if let Some((entity, _)) = gems.iter().find(|(_, g)| g.correct == want_correct) {
                taps.0.push(Tap { kind: TapKind::Gem, entity: Some(entity), point: Vec3::new(0.0, 2.0, 6.6) });
            }
        }
        128 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(dir.join("wish_granted.png")));
        }
        140 => {
            scene.night = true;
            audio.set_night(true);
        }
        260 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(dir.join("night.png")));
        }
        270 => {
            scene.night = false;
            scene.rainbow_time = 20.0;
            wishes.lit = 3;
        }
        350 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(dir.join("rainbow.png")));
        }
        362 => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wishes_start_with_colours_then_shapes_then_both() {
        let mut rng = Rng(42);
        for done in 0..40 {
            let choices = wish_choices(done, &mut rng);
            assert_eq!(choices.len(), if done < 2 { 2 } else { 3 });
            // No two gems on offer are ever the same, so there is exactly one right answer.
            for (i, a) in choices.iter().enumerate() {
                for b in &choices[i + 1..] {
                    assert_ne!(a, b);
                }
            }
            let (shape, color) = choices[0];
            if done < 4 {
                assert!(choices.iter().all(|c| c.0 == shape), "early wishes differ only in colour");
            } else if done < 8 {
                assert!(choices.iter().all(|c| c.1 == color), "next wishes differ only in shape");
            }
        }
    }

    #[test]
    fn meadow_points_stay_on_the_grass_and_out_of_the_castle() {
        let mut rng = Rng(7);
        for _ in 0..500 {
            let p = meadow_point(&mut rng);
            assert!(p.length() <= 9.3);
            assert!(!(p.z < -3.4 && p.x.abs() < 4.9));
        }
    }

    #[test]
    fn turning_takes_the_short_way_round() {
        let a = turn_towards(0.1, TAU - 0.1, 1.0);
        assert!((a - (-0.1)).abs() < 1e-4);
        let b = turn_towards(3.0, -3.0, 0.5);
        assert!(b > 3.0, "from 3.0 the short way to -3.0 is onwards through pi");
    }
}
