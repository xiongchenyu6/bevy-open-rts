//! Dresses the battlefield: boulders fill the rock fields, trees the woods, and small plants the
//! open ground. Everything tall stands where the ground is impassable.

use bevy::{
    asset::RenderAssetUsages, light::NotShadowCaster, math::vec2,
    render::render_resource::AsBindGroup, render::storage::ShaderBuffer, shader::ShaderRef,
};

use super::*;

/// Meshes of `terrain/flora.glb` in file order (`tools/art/flora.py`).
const PLANTS: [&str; 23] = [
    "fir_a",
    "fir_b",
    "fir_c",
    "firsnow_a",
    "firsnow_b",
    "firsnow_c",
    "oak_a",
    "oak_b",
    "oak_c",
    "acacia_a",
    "acacia_b",
    "dead_a",
    "dead_b",
    "dead_c",
    "shrub_a",
    "shrub_dry",
    "shrub_b",
    "grass",
    "grass_dry",
    "grass_snow",
    "flowers",
    "reed",
    "fern",
];
/// Boulders in `terrain/rocks.glb` (`tools/art/rocks.py`), about 2 m wide each.
const ROCKS: usize = 10;
/// Pieces of rock wall in `terrain/cliffs.glb` (`tools/art/cliffs.py`), about 3 m wide each, for a
/// step of [`LEVEL_HEIGHT`].
const WALLS: usize = 8;
/// They reach so far down the slope from where it is half way up.
const WALL_REACH_M: f32 = 1.0;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct FloraMaterial {
    #[texture(0)]
    #[sampler(1)]
    cards: Handle<Image>,
    #[storage(20, read_only)]
    world: Handle<ShaderBuffer>,
    #[texture(21)]
    #[sampler(22)]
    fog: Handle<Image>,
}

impl Material for FloraMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/flora.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/flora.wgsl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "shaders/flora_prepass.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::AlphaToCoverage
    }

    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

struct Dress {
    trees: &'static [&'static str],
    under: &'static [&'static str],
    open: &'static [&'static str],
    shore: Option<&'static str>,
    /// Small plants per square metre of open ground.
    density: f32,
}

fn dress(biome: Biome) -> Dress {
    match biome {
        Biome::Desert => Dress {
            trees: &["acacia_a", "acacia_b", "acacia_a", "acacia_b", "dead_c"],
            under: &["shrub_b", "shrub_dry", "grass_dry"],
            open: &["shrub_dry", "shrub_dry", "shrub_b"],
            shore: Some("reed"),
            density: 0.10,
        },
        Biome::Highland => Dress {
            trees: &["fir_a", "fir_b", "fir_c", "oak_a", "oak_b", "fir_b"],
            under: &["fern", "shrub_a", "grass"],
            open: &["grass", "grass", "grass", "flowers"],
            shore: Some("reed"),
            density: 0.16,
        },
        Biome::Snow => Dress {
            trees: &["firsnow_a", "firsnow_b", "firsnow_c", "firsnow_b"],
            under: &["grass_snow", "firsnow_c"],
            open: &["grass_snow"],
            shore: None,
            density: 0.03,
        },
        Biome::Ash => Dress {
            trees: &["dead_a", "dead_b", "dead_c"],
            under: &["shrub_dry", "dead_c"],
            open: &["shrub_dry"],
            shore: None,
            density: 0.012,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    /// One of [`PLANTS`].
    Plant(&'static str),
    Boulder(usize),
    Wall(usize),
}

struct Item {
    what: What,
    at: Vec3,
    scale: Vec3,
    turn: f32,
}

/// A steep step of the ground.
struct Step {
    foot: Vec2,
    top: Vec2,
    low: f32,
    high: f32,
    down: Vec2,
}

impl Step {
    /// The step on whose slope a point lies.
    fn at(spec: &TerrainSpec, p: Vec2) -> Option<Self> {
        const REACH: f32 = 0.3;
        let height = |p: Vec2| spec.sample(p).height;
        let rise = vec2(
            height(p + Vec2::X * REACH) - height(p - Vec2::X * REACH),
            height(p + Vec2::Y * REACH) - height(p - Vec2::Y * REACH),
        ) / (2.0 * REACH);
        if rise.length() < 1.2 {
            return None;
        }
        let down = -rise.normalize();
        // Along the slope until it is level.
        let end = |way: Vec2| {
            let mut at = p;
            for _ in 0..14 {
                let next = at + way * 0.2;
                if (height(next) - height(at)) * way.dot(-down) < 0.07 {
                    break;
                }
                at = next;
            }
            at
        };
        let (foot, top) = (end(down), end(-down));
        let (low, high) = (height(foot), height(top));
        (high - low > 1.0).then_some(Self {
            foot,
            top,
            low,
            high,
            down,
        })
    }

    /// Where the slope is this high.
    fn place(&self, spec: &TerrainSpec, height: f32) -> Vec2 {
        let (mut below, mut above) = (self.foot, self.top);
        for _ in 0..7 {
            let middle = below.midpoint(above);
            if spec.sample(middle).height < height {
                below = middle;
            } else {
                above = middle;
            }
        }
        below
    }
}

/// What stands where, from the map alone.
fn arrange(field: &TerrainField) -> Vec<Item> {
    let spec = field.spec();
    let dress = dress(spec.biome);
    let seed = spec.seed ^ 0x51ab;
    let mut items = Vec::new();
    let mut boulders: Vec<(Vec2, f32)> = Vec::new();
    let reach = spec.half + 14.0;
    // Visits a jittered grid; the callback gets a point and a source of numbers that belong to it.
    let visit = |spacing: f32, salt: u32, each: &mut dyn FnMut(Vec2, &dyn Fn(u32) -> f32)| {
        let count = (reach * 2.0 / spacing).as_ivec2();
        for z in 0..count.y {
            for x in 0..count.x {
                let own = |k: u32| hash01(x, z, seed ^ salt.wrapping_mul(97).wrapping_add(k));
                let p = (vec2(x as f32, z as f32) + 0.5 + 0.8 * (vec2(own(1), own(2)) - 0.5))
                    * spacing
                    - reach;
                each(p, &own);
            }
        }
    };
    let on_ground = |p: Vec2| Vec3::new(p.x, spec.sample(p).height, p.y);
    let kind_at = |p: Vec2| field.ground_at(Vec3::new(p.x, 0.0, p.y));
    let pick = |list: &'static [&'static str], number: f32| {
        list[(number * list.len() as f32) as usize % list.len()]
    };

    // Rock walls dress every steep step, close enough to each other to hide the slope.
    let mut walls: Vec<Vec3> = Vec::new();
    visit(0.6, 31, &mut |p, own| {
        if kind_at(p) != Ground::Cliff && !(-1.0..3.8).contains(&spec.outside(p)) {
            return;
        }
        let Some(step) = Step::at(spec, p) else {
            return;
        };
        // High steps carry several rows.
        let rows = ((step.high - step.low) / (LEVEL_HEIGHT * 1.35)).ceil();
        let height = (step.high - step.low) / rows;
        for row in 0..rows as i32 {
            let foot = step.low + height * row as f32;
            let q = step.place(spec, foot + height * 0.5);
            let at = Vec3::new(q.x, foot, q.y);
            if walls.iter().any(|other| other.distance(at) < 1.4) {
                continue;
            }
            // Around a bulge a wide piece would stand out over open ground.
            let turn = step.down.x.atan2(step.down.y);
            let wanted = 0.92 + 0.2 * own(4 + row as u32);
            let fitting =
                [(1.0, 0.0), (0.85, 0.15), (0.72, 0.3), (0.6, 0.45)].map(|(part, back)| {
                    let at = at - Vec3::new(step.down.x, 0.0, step.down.y) * back;
                    (at, wanted * part)
                });
            let Some((at, width)) = fitting.into_iter().find(|(at, width)| {
                let front = (-4..=4).flat_map(|i| {
                    [0.0, 0.6, 0.85, 1.0].map(|out| vec2(i as f32 * 0.3, WALL_REACH_M * out))
                });
                front.into_iter().all(|part| {
                    let part = Quat::from_rotation_y(turn) * Vec3::new(part.x, 0.0, part.y);
                    !field.ground_at(*at + part * *width).is_passable()
                })
            }) else {
                continue;
            };
            walls.push(at);
            items.push(Item {
                what: What::Wall((own(8 + row as u32) * WALLS as f32) as usize % WALLS),
                at,
                scale: Vec3::new(width, height / LEVEL_HEIGHT * (0.97 + 0.08 * own(6)), width),
                turn,
            });
        }
    });

    // How far impassable ground reaches around a point, up to 1.6 m.
    let room = |p: Vec2| {
        let is_blocked = |reach: &f32| {
            (0..8).all(|i| {
                let way = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                !kind_at(p + way * reach).is_passable()
            })
        };
        [0.35, 0.6, 0.85, 1.1, 1.35, 1.6]
            .into_iter()
            .take_while(is_blocked)
            .last()
            .unwrap_or(0.0)
    };

    // Boulders, the large ones first; smaller ones fill the gaps.
    for (spacing, least, most) in [(2.3, 0.9, 2.1), (1.25, 0.45, 0.85), (0.75, 0.22, 0.42)] {
        visit(spacing, (spacing * 100.0) as u32, &mut |p, own| {
            let sample = spec.sample(p);
            let outside = spec.outside(p) > 0.3;
            let inside = if outside {
                if own(3) > 0.10 {
                    return;
                }
                1.6
            } else if sample.rock < 0.1 {
                0.5 - sample.rock
            } else if kind_at(p) == Ground::Water {
                // Stones line the shores here and there.
                let room = room(p);
                if own(3) > 0.4 || !(0.3..1.5).contains(&room) {
                    return;
                }
                room * 0.9
            } else if kind_at(p) == Ground::Cliff
                && walls.iter().all(|wall| wall.xz().distance(p) > 1.4)
            {
                // Steps that are too short for a wall, as beside the ways up.
                room(p) + 0.35
            } else if kind_at(p) == Ground::Cliff {
                // Some have fallen down and lie at the foot.
                let slope = [Vec2::X, Vec2::Y].map(|way| {
                    spec.sample(p + way * 0.3).height - spec.sample(p - way * 0.3).height
                });
                if own(3) > 0.3 || Vec2::from(slope).length() > 0.4 {
                    return;
                }
                0.5
            } else {
                return;
            };
            let mut radius = (inside * 0.75 + 0.1).clamp(0.2, most) * (0.8 + 0.4 * own(4));
            if !outside && kind_at(p).is_passable() {
                radius = radius.min(0.42);
            }
            if radius < least * 0.8
                || boulders
                    .iter()
                    .any(|(q, r)| q.distance(p) < (r + radius) * 0.62)
            {
                return;
            }
            boulders.push((p, radius));
            let foot = sample.height.max(WATER_LEVEL - radius * 0.3);
            items.push(Item {
                what: What::Boulder((own(5) * ROCKS as f32) as usize % ROCKS),
                at: Vec3::new(p.x, foot - radius * 0.12, p.y),
                scale: Vec3::new(1.0, 0.8 + 0.5 * own(6), 1.0) * radius,
                turn: own(7) * std::f32::consts::TAU,
            });
        });
    }

    // Loose stones lie in drifts, more of them near rock. Vehicles drive over them.
    visit(0.7, 11, &mut |p, own| {
        let sample = spec.sample(p);
        let drift = smoothstep(
            0.05,
            0.6,
            noise(p / 4.5, seed ^ 21) + 0.5 * smoothstep(6.0, 0.5, sample.rock),
        );
        if kind_at(p).is_passable()
            && sample.height > WATER_LEVEL + 0.05
            && own(3) < 0.30 * drift * (1.0 - 0.8 * sample.road)
        {
            let radius = 0.05 + 0.13 * own(4).powi(3);
            items.push(Item {
                what: What::Boulder((own(5) * ROCKS as f32) as usize % ROCKS),
                at: on_ground(p) - Vec3::Y * radius * 0.3,
                scale: Vec3::new(1.0, 0.7 + 0.4 * own(6), 1.0) * radius,
                turn: own(7) * std::f32::consts::TAU,
            });
        }
    });

    let mut plant = |name: &'static str, p: Vec2, scale: f32, own: &dyn Fn(u32) -> f32| {
        items.push(Item {
            what: What::Plant(name),
            at: on_ground(p) - Vec3::Y * 0.03,
            scale: Vec3::splat(scale),
            turn: own(9) * std::f32::consts::TAU,
        });
    };
    visit(1.7, 5, &mut |p, own| {
        let sample = spec.sample(p);
        let outside = spec.outside(p);
        let grows = if outside > 0.8 {
            // Beyond the border woods come and go.
            spec.biome != Biome::Desert && noise(p / 9.0, seed ^ 3) > 0.05 && own(3) < 0.75
        } else {
            sample.wood < -0.25 && kind_at(p) == Ground::Wood
        };
        if grows && sample.height > WATER_LEVEL + 0.1 {
            plant(pick(dress.trees, own(4)), p, 0.72 + 0.3 * own(5), own);
        }
    });
    visit(1.0, 6, &mut |p, own| {
        if kind_at(p) == Ground::Wood && own(3) < 0.55 {
            plant(pick(dress.under, own(4)), p, 0.7 + 0.5 * own(5), own);
        }
    });
    let spacing = 0.8f32;
    visit(spacing, 7, &mut |p, own| {
        let sample = spec.sample(p);
        let near_shore = sample.height > WATER_LEVEL - 0.45 && sample.height < WATER_LEVEL + 0.1;
        if let Some(reed) = dress.shore
            && near_shore
            && noise(p / 3.0, seed ^ 5) > 0.1
        {
            plant(reed, p, 0.6 + 0.5 * own(5), own);
            return;
        }
        // Tufts stand in drifts, not evenly.
        let drift = smoothstep(-0.1, 0.45, noise(p / 5.5, seed ^ 9));
        let bare = sample.road.max(sample.ramp);
        if kind_at(p) == Ground::Open
            && sample.height > WATER_LEVEL + 0.15
            && own(3) < dress.density * spacing * spacing * 3.0 * drift * (1.0 - bare)
        {
            plant(pick(dress.open, own(4)), p, 0.6 + 0.6 * own(5), own);
        }
    });
    items
}

#[derive(Resource)]
struct FloraCards(Handle<Image>);

/// Plants and small stones on open ground. They give way to buildings.
#[derive(Component)]
struct Loose;

/// Plants stand so far away from the wall of a building.
const CLEARED_M: f32 = 0.45;

fn clear_sites(
    mut commands: Commands,
    sites: Query<(Ref<Footprint>, &Transform), With<Structure>>,
    loose: Query<(Entity, &Transform), With<Loose>>,
    grown: Query<(), Added<Loose>>,
) {
    let is_new_ground = !grown.is_empty();
    for (body, place) in &sites {
        if !is_new_ground && !body.is_added() {
            continue;
        }
        let site = body.plot(place);
        for (entity, at) in &loose {
            if site.gap(at.translation) < CLEARED_M {
                commands.entity(entity).try_despawn();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn scatter(
    mut commands: Commands,
    field: Res<TerrainField>,
    shared: Res<WorldShared>,
    server: Res<AssetServer>,
    rocks: Option<Res<ground::RockMaterials>>,
    mut materials: ResMut<Assets<FloraMaterial>>,
    mut arrivals: ResMut<Arrivals>,
    mut shelf: ResMut<ModelShelf>,
) {
    let (false, Some(rocks)) = (field.is_empty(), rocks) else {
        return;
    };
    let cards = server.load("terrain/flora.png");
    arrivals.expect(&cards);
    let flora = materials.add(FloraMaterial {
        cards: cards.clone(),
        world: shared.world.clone(),
        fog: shared.fog.clone(),
    });
    commands.insert_resource(FloraCards(cards));
    for relic in &field.spec().relics {
        let at = Vec3::new(relic.at.x, 0.0, relic.at.y);
        let model = shelf.get(relic.model, &server);
        arrivals.expect(&model);
        commands.spawn((
            Name::new(relic.model),
            Figure::new(model, LinearRgba::rgb(0.32, 0.30, 0.26)),
            Transform::from_translation(at.with_y(field.height_at(at)))
                .with_rotation(rotation_towards(relic.ahead)),
            MatchScopedEntity,
        ));
    }
    let mut mesh = |file: &'static str, index: usize| {
        let part = GltfAssetLabel::Primitive {
            mesh: index,
            primitive: 0,
        };
        let mesh = server.load(part.from_asset(file));
        arrivals.expect(&mesh);
        mesh
    };
    for item in arrange(&field) {
        let place = Transform::from_translation(item.at)
            .with_rotation(Quat::from_rotation_y(item.turn))
            .with_scale(item.scale);
        match item.what {
            What::Boulder(index) => {
                let mut boulder = commands.spawn((
                    Name::new("Boulder"),
                    Mesh3d(mesh("terrain/rocks.glb", index)),
                    MeshMaterial3d(rocks.boulder.clone()),
                    place,
                    MatchScopedEntity,
                ));
                if field.ground_at(item.at).is_passable() {
                    boulder.insert(Loose);
                }
            }
            What::Wall(index) => {
                commands.spawn((
                    Name::new("Rock wall"),
                    Mesh3d(mesh("terrain/cliffs.glb", index)),
                    MeshMaterial3d(rocks.wall.clone()),
                    place,
                    MatchScopedEntity,
                ));
            }
            What::Plant(name) => {
                let index = PLANTS.iter().position(|plant| *plant == name).unwrap_or(0);
                let mut plant = commands.spawn((
                    Name::new("Plant"),
                    Mesh3d(mesh("terrain/flora.glb", index)),
                    MeshMaterial3d(flora.clone()),
                    place,
                    Loose,
                    MatchScopedEntity,
                ));
                if index >= 17 {
                    plant.insert(NotShadowCaster);
                }
            }
        }
    }
}

/// Gives the leaf picture smaller copies in which leaves keep their share of the area.
fn finish_cards(mut commands: Commands, cards: Res<FloraCards>, mut images: ResMut<Assets<Image>>) {
    let Some(mut image) = images.get_mut(&cards.0) else {
        return;
    };
    commands.remove_resource::<FloraCards>();
    if image.texture_descriptor.mip_level_count > 1 {
        return;
    }
    let side = image.width() as usize;
    let mut level = image.data.take().expect("the leaf picture stays readable");
    let share = |pixels: &[u8], gain: f32| {
        let solid = pixels
            .chunks_exact(4)
            .filter(|p| p[3] as f32 * gain > 115.0)
            .count();
        solid as f32 / (pixels.len() / 4) as f32
    };
    let wanted = share(&level, 1.0);
    let mut data = level.clone();
    let mut size = side;
    let mut mips = 1;
    while size > 4 {
        level = ground::halved(&level, size, true);
        size /= 2;
        mips += 1;
        let (mut low, mut high) = (0.5f32, 4.0f32);
        for _ in 0..8 {
            let middle = (low + high) / 2.0;
            if share(&level, middle) < wanted {
                low = middle;
            } else {
                high = middle;
            }
        }
        data.extend(
            level
                .chunks_exact(4)
                .flat_map(|p| [p[0], p[1], p[2], (p[3] as f32 * high).min(255.0) as u8]),
        );
    }
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = mips;
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
}

pub(crate) struct ScatterPlugin;

impl Plugin for ScatterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<FloraMaterial>::default())
            .add_systems(
                PreUpdate,
                scatter
                    .after(ground::lay_ground)
                    .run_if(resource_changed::<TerrainField>),
            )
            .add_systems(Update, finish_cards.run_if(resource_exists::<FloraCards>))
            .add_systems(Update, clear_sites.in_set(ViewPhase::Figures));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_tall_stands_on_impassable_ground() {
        for map in SKIRMISH_MAPS.iter() {
            let field = TerrainField::of(map);
            for item in arrange(&field) {
                let tall = match item.what {
                    What::Boulder(_) => item.scale.x > 0.45,
                    What::Wall(_) => true,
                    What::Plant(name) => ![
                        "grass",
                        "grass_dry",
                        "grass_snow",
                        "flowers",
                        "reed",
                        "fern",
                        "shrub_dry",
                        "shrub_b",
                    ]
                    .contains(&name),
                };
                let inside = field.spec().outside(item.at.xz()) < 0.0;
                assert!(
                    !tall || !inside || !field.ground_at(item.at).is_passable(),
                    "{}: {:?} at {}",
                    map.id,
                    item.what,
                    item.at
                );
            }
        }
    }

    #[test]
    fn nobody_can_walk_through_the_front_of_a_rock_wall() {
        for map in SKIRMISH_MAPS.iter() {
            let field = TerrainField::of(map);
            let mut walls = 0;
            for item in arrange(&field) {
                if !matches!(item.what, What::Wall(_)) {
                    continue;
                }
                walls += 1;
                let turn = Quat::from_rotation_y(item.turn);
                for along in [-0.9, 0.0, 0.9] {
                    let front =
                        item.at + turn * (Vec3::new(along, 0.0, WALL_REACH_M * 0.85) * item.scale);
                    let is_free = field.ground_at(front).is_passable()
                        && field.height_at(front) < item.at.y + item.scale.y;
                    assert!(
                        !is_free,
                        "{}: {:?} at {} reaches {front}",
                        map.id, item.what, item.at
                    );
                }
            }
            assert!(walls > 60, "{}: {walls} pieces", map.id);
        }
    }

    #[test]
    fn rock_fields_are_covered_with_boulders() {
        for map in SKIRMISH_MAPS.iter() {
            let field = TerrainField::of(map);
            let boulders = arrange(&field)
                .into_iter()
                .filter(|item| matches!(item.what, What::Boulder(_)))
                .map(|item| (item.at.xz(), item.scale.x))
                .collect::<Vec<_>>();
            let (width, depth) = (field.width, field.depth);
            for i in 0..width * depth {
                let (x, z) = (i % width, i / width);
                if field.ground(x, z) != Ground::Rock {
                    continue;
                }
                let p = field.cell_centre(x, z).xz();
                assert!(
                    boulders.iter().any(|(q, r)| q.distance(p) < r + 0.9),
                    "{}: bare rock cell at {p}",
                    map.id
                );
            }
        }
    }
}
