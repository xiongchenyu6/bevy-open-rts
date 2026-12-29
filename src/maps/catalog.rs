//! The eight battlefields. Everything is authored around the centre of the map (x east, y south,
//! metres) for one player and repeated by the map's symmetry.

use std::{f32::consts::TAU, sync::LazyLock};

use bevy::math::{Mat2, Vec2, vec2};

use super::*;

/// The authored share of one player.
struct Plan {
    id: &'static str,
    name: &'static str,
    /// Copies the shares of the other players.
    symmetry: Symmetry,
    starts: &'static [(f32, f32)],
    /// Resource arcs: centre, direction the arc opens away from (degrees), ore and crystal nodes.
    fields: &'static [((f32, f32), f32, usize, usize)],
    tech: &'static [(&'static str, (f32, f32))],
    /// Neutral buildings that stand on the axis and must not be repeated.
    centre_tech: &'static [(&'static str, (f32, f32))],
    crates: &'static [(SupplyCrateEffect, (f32, f32))],
    terrain: TerrainSpec,
}

impl Plan {
    fn build(self) -> SkirmishMapDef {
        let copies = self.symmetry.copies();
        let half = self.terrain.half;
        let local = |p: Vec2| (p.x + half.x, p.y + half.y);
        let repeat = |points: &[(f32, f32)]| -> Vec<(f32, f32)> {
            copies
                .iter()
                .flat_map(|m| points.iter().map(|&p| local(*m * Vec2::from(p))))
                .collect()
        };
        let resources = copies
            .iter()
            .flat_map(|m| self.fields.iter().map(move |f| (m, f)))
            .flat_map(|(m, &(centre, facing, ore, crystal))| {
                let at_start = self.starts.contains(&centre);
                resource_arc(centre.into(), facing, ore, crystal, at_start)
                    .into_iter()
                    .map(|(kind, p)| (kind, *m * p))
            })
            .map(|(kind, p)| ResourceSpec {
                kind,
                amount: kind.full_deposit(),
                position: local(p),
            })
            .collect::<Vec<_>>();
        let tech = |(id, p): (&'static str, Vec2)| NeutralTechSpec {
            id,
            position: local(p),
        };
        let neutral_tech = self
            .centre_tech
            .iter()
            .map(|&(id, p)| tech((id, p.into())))
            .chain(copies.iter().flat_map(|m: &Mat2| {
                self.tech
                    .iter()
                    .map(|&(id, p)| tech((id, *m * Vec2::from(p))))
                    .collect::<Vec<_>>()
            }))
            .collect::<Vec<_>>();
        let supply_crates = copies
            .iter()
            .flat_map(|m| {
                self.crates
                    .iter()
                    .map(move |&(effect, p)| (effect, *m * Vec2::from(p)))
            })
            .map(|(effect, p)| SupplyCrateSpec {
                effect,
                position: local(p),
            })
            .collect::<Vec<_>>();
        let spawn_points = repeat(self.starts);
        SkirmishMapDef {
            id: self.id,
            name: self.name,
            players: spawn_points.len(),
            size: (half.x * 2.0, half.y * 2.0),
            spawn_points: spawn_points.leak(),
            resources: resources.leak(),
            neutral_tech: neutral_tech.leak(),
            supply_crates: supply_crates.leak(),
            terrain: Box::leak(Box::new(self.terrain.repeated(self.symmetry))),
        }
    }
}

/// Nodes on an arc around `centre`, crystals at its end. A worker fits in front of each.
fn resource_arc(
    centre: Vec2,
    facing: f32,
    ore: usize,
    crystal: usize,
    at_start: bool,
) -> Vec<(ResourceKind, Vec2)> {
    // Most of the digging is done at the start. Two trucks pass each other in front of the
    // deposits there, and one drives through between two of them.
    let (inner, spacing) = if at_start { (11.0, 4.2) } else { (9.5, 3.0) };
    let count = ore + crystal;
    (0..count)
        .map(|i| {
            let along = (i as f32 - (count - 1) as f32 * 0.5) * spacing / inner;
            // A staggered second row keeps the field from looking like a string of beads.
            let radius = inner + if i % 2 == 0 { 0.0 } else { 0.8 };
            let angle = facing / 360.0 * TAU + along;
            let kind = if i < ore {
                ResourceKind::Ore
            } else {
                ResourceKind::Crystal
            };
            (kind, centre + Vec2::from_angle(angle) * radius)
        })
        .collect()
}

pub(crate) static SKIRMISH_MAPS: LazyLock<Vec<SkirmishMapDef>> = LazyLock::new(|| {
    [
        dust_basin(),
        four_corners(),
        tech_divide(),
        caldera(),
        canyon_pass(),
        crossfire(),
        ring_valley(),
        highland_bastion(),
    ]
    .map(Plan::build)
    .into()
});

/// Desert around four mesas; the lanes between them meet at the oil in the middle.
fn dust_basin() -> Plan {
    let mesa = || {
        poly(&[
            (-20.3, -15.5),
            (-15.5, -12.4),
            (-9.6, -12.8),
            (-7.4, -17.0),
            (-8.8, -22.2),
            (-15.0, -23.0),
            (-19.6, -21.2),
        ])
    };
    let summit = || {
        poly(&[
            (-17.6, -16.6),
            (-13.2, -14.9),
            (-10.4, -17.6),
            (-11.8, -20.6),
            (-16.4, -20.4),
        ])
    };
    Plan {
        id: "dust_basin",
        name: "Dust Basin",
        symmetry: Symmetry::QuarterTurns,
        starts: &[(-28.0, -28.0)],
        fields: &[((-28.0, -28.0), 225.0, 4, 2), ((-28.0, 0.4), 180.0, 3, 1)],
        tech: &[],
        centre_tech: &[("TechOilDerrick", (0.0, 0.0))],
        crates: &[(SupplyCrateEffect::Resources, (-14.0, -2.0))],
        terrain: TerrainSpec {
            biome: Biome::Desert,
            seed: 11,
            half: vec2(42.0, 42.0),
            high: vec![(1, mesa()), (2, summit())],
            rocks: vec![
                mesa(),
                disc(-41.0, -13.0, 4.0),
                disc(-12.0, -41.0, 4.5),
                disc(-8.6, 2.9, 1.5),
            ],
            woods: vec![
                disc(-38.4, -11.0, 2.6),
                disc(-22.5, -7.5, 1.9),
                disc(-6.6, -31.8, 1.8),
            ],
            roads: vec![
                path(
                    1.3,
                    &[(-28.0, -28.0), (-24.0, -14.0), (-12.0, -6.0), (0.0, 0.0)],
                ),
                path(
                    1.1,
                    &[
                        (-25.0, -24.0),
                        (-15.0, -27.2),
                        (-6.0, -27.2),
                        (14.0, -26.0),
                        (25.0, -25.0),
                    ],
                ),
            ],
            relics: vec![
                relic("ne_wreck", -8.0, -8.8, 40.0),
                relic("ne_barrier", -4.6, -7.6, 70.0),
                relic("ne_windmill", -39.0, -22.0, 20.0),
                relic("ne_ruin_1", -33.5, 10.5, -20.0),
                relic("ne_ruin_2", -33.2, 15.2, 10.0),
                relic("ne_truck", -30.4, 12.6, 120.0),
                relic("ne_skeleton", -19.5, 0.6, 60.0),
            ],
            ..Default::default()
        },
    }
}

/// Meadow country: a lake on every side, woods between the bases, a hill with the prizes.
fn four_corners() -> Plan {
    Plan {
        id: "four_corners",
        name: "Four Corners",
        symmetry: Symmetry::QuarterTurns,
        starts: &[(-37.0, -37.0)],
        fields: &[((-37.0, -37.0), 225.0, 4, 2), ((-34.6, -15.5), 180.0, 3, 2)],
        tech: &[
            ("TechOilDerrick", (-20.0, -8.0)),
            ("TechHospital", (-9.5, -31.0)),
        ],
        centre_tech: &[("TechAirport", (0.0, 0.0))],
        crates: &[
            (SupplyCrateEffect::Veterancy, (-7.0, -7.0)),
            (SupplyCrateEffect::Resources, (-26.0, 4.0)),
        ],
        terrain: TerrainSpec {
            biome: Biome::Highland,
            seed: 23,
            half: vec2(53.0, 53.0),
            high: vec![(1, disc(0.0, 0.0, 13.5))],
            ramps: vec![ramp((-18.5, 0.0), (-11.0, 0.0), 3.2, 0)],
            water: vec![poly(&[
                (-8.0, -60.0),
                (-9.0, -46.0),
                (-1.0, -40.0),
                (7.2, -45.0),
                (9.0, -60.0),
            ])],
            rocks: vec![disc(-22.0, -20.0, 3.0), disc(16.0, -34.0, 2.2)],
            woods: vec![
                poly(&[
                    (-24.0, -52.0),
                    (-16.0, -44.0),
                    (-17.0, -33.0),
                    (-22.0, -34.0),
                    (-26.0, -44.0),
                ]),
                disc(-17.0, -17.0, 4.0),
                disc(-50.0, -20.0, 4.5),
                disc(-33.0, -5.0, 2.6),
            ],
            roads: vec![
                path(
                    1.3,
                    &[
                        (-37.0, -37.0),
                        (-29.0, -20.0),
                        (-24.0, -5.0),
                        (-19.5, -0.6),
                        (-11.0, 0.0),
                        (0.0, 0.0),
                    ],
                ),
                path(
                    1.1,
                    &[(-35.0, -32.0), (-12.0, -26.0), (6.0, -27.0), (32.0, -34.0)],
                ),
            ],
            relics: vec![
                relic("ne_ruin_2", -13.5, -35.0, 30.0),
                relic("ne_truck", -16.2, -31.0, 75.0),
                relic("ne_tower", -15.6, -10.0, 20.0),
                relic("ne_container", -22.0, -11.8, 75.0),
                relic("ne_windmill", -47.0, -29.0, -15.0),
            ],
            ..Default::default()
        },
    }
}

/// Snow: a long ridge with neutral technology parts three bases from three others.
fn tech_divide() -> Plan {
    Plan {
        id: "tech_divide",
        name: "Tech Divide",
        symmetry: Symmetry::Mirrored,
        starts: &[(-46.0, -34.0), (-46.0, 0.0), (-46.0, 34.0)],
        fields: &[
            ((-46.0, -34.0), 205.0, 4, 2),
            ((-46.0, 0.0), 180.0, 4, 2),
            ((-46.0, 34.0), 155.0, 4, 2),
            ((-25.0, -17.0), 180.0, 3, 1),
            ((-25.0, 17.0), 180.0, 3, 1),
        ],
        tech: &[
            ("TechRepairDepot", (-22.0, -4.4)),
            ("TechBunker", (-14.0, -10.0)),
            ("TechBunker", (-14.0, 10.0)),
        ],
        centre_tech: &[
            ("TechOilDerrick", (0.0, -34.0)),
            ("TechAirport", (0.0, -13.0)),
            ("TechHospital", (0.0, 13.0)),
            ("TechOilDerrick", (0.0, 34.0)),
        ],
        crates: &[
            (SupplyCrateEffect::Resources, (-4.0, 0.0)),
            (SupplyCrateEffect::Repair, (-20.0, -38.0)),
            (SupplyCrateEffect::Veterancy, (-20.0, 38.0)),
        ],
        terrain: TerrainSpec {
            biome: Biome::Snow,
            seed: 37,
            half: vec2(62.0, 50.0),
            high: vec![(
                1,
                poly(&[
                    (-9.0, -60.0),
                    (-8.0, -24.0),
                    (-9.0, 0.0),
                    (-8.0, 24.0),
                    (-9.0, 60.0),
                    (9.0, 60.0),
                    (8.0, 24.0),
                    (9.0, 0.0),
                    (8.0, -24.0),
                    (9.0, -60.0),
                ]),
            )],
            ramps: vec![
                ramp((-15.0, -24.0), (-7.0, -24.0), 3.4, 0),
                ramp((-15.5, 0.0), (-7.5, 0.0), 3.4, 0),
                ramp((-15.0, 24.0), (-7.0, 24.0), 3.4, 0),
            ],
            rocks: vec![
                disc(-36.2, -8.0, 2.4),
                disc(-36.2, 8.0, 2.4),
                disc(-12.0, -38.0, 3.0),
                disc(-12.0, 38.0, 3.0),
            ],
            woods: vec![
                path(2.6, &[(-60.0, -17.0), (-45.0, -17.0), (-40.4, -16.4)]),
                path(2.6, &[(-60.0, 17.0), (-45.0, 17.0), (-40.4, 16.4)]),
                disc(-27.0, -47.0, 4.5),
                disc(-27.0, 47.0, 4.5),
            ],
            roads: vec![
                path(
                    1.3,
                    &[(-46.0, -34.0), (-28.0, -30.0), (-16.0, -24.0), (0.0, -24.0)],
                ),
                path(1.3, &[(-46.0, 0.0), (-28.0, 1.0), (-15.0, 0.0), (0.0, 0.0)]),
                path(
                    1.3,
                    &[(-46.0, 34.0), (-28.0, 30.0), (-16.0, 24.0), (0.0, 24.0)],
                ),
                path(
                    1.1,
                    &[
                        (-29.0, -30.0),
                        (-33.0, -14.0),
                        (-28.0, 1.0),
                        (-33.0, 14.0),
                        (-29.0, 30.0),
                    ],
                ),
            ],
            relics: vec![
                relic("ne_pylon", -36.0, -28.6, 20.0),
                relic("ne_pylon", -22.5, -22.0, 30.0),
                relic("ne_pylon", -36.0, 28.6, 160.0),
                relic("ne_pylon", -22.5, 22.0, 150.0),
                relic("ne_container", -18.6, -8.4, 20.0),
                relic("ne_container_open", -26.4, -8.6, 95.0),
                relic("ne_pipes", -25.2, 5.4, 90.0),
                relic("ne_pipes", -21.2, 5.4, 90.0),
                relic("ne_wreck", -4.0, -6.2, 30.0),
                relic("ne_barrier", -17.6, -15.5, 5.0),
            ],
            ..Default::default()
        },
    }
}

/// Eight bases on black ash around a crater of lava.
fn caldera() -> Plan {
    Plan {
        id: "caldera",
        name: "Caldera",
        symmetry: Symmetry::QuarterTurns,
        starts: &[(-52.0, -20.0), (-20.0, -52.0)],
        fields: &[
            ((-52.0, -20.0), 180.0, 4, 2),
            ((-20.0, -52.0), 270.0, 4, 2),
            ((-31.0, -31.0), 225.0, 4, 1),
        ],
        tech: &[
            ("TechOilDerrick", (-19.0, -19.0)),
            ("TechBunker", (-24.0, -8.0)),
            ("TechHospital", (-8.0, -24.0)),
        ],
        centre_tech: &[],
        crates: &[
            (SupplyCrateEffect::Resources, (-16.0, 0.0)),
            (SupplyCrateEffect::Veterancy, (-36.0, 0.0)),
        ],
        terrain: TerrainSpec {
            biome: Biome::Ash,
            seed: 41,
            half: vec2(66.0, 66.0),
            high: vec![(1, disc(-33.5, -33.5, 11.0))],
            ramps: vec![
                ramp((-36.0, -17.0), (-34.0, -25.0), 3.0, 0),
                ramp((-17.0, -36.0), (-25.0, -34.0), 3.0, 0),
            ],
            water: vec![
                disc(0.0, 0.0, 8.0),
                disc(-60.0, -60.0, 14.0),
                path(1.8, &[(-40.0, 0.0), (-48.0, 1.0), (-70.0, 0.0)]),
            ],
            rocks: vec![
                disc(-38.0, -48.0, 3.6),
                disc(-48.0, -38.0, 3.6),
                disc(-28.0, 1.0, 2.6),
                disc(-16.2, -13.4, 1.8),
            ],
            woods: vec![disc(-63.0, -36.0, 4.0), disc(-36.0, -63.0, 4.0)],
            roads: vec![
                path(
                    1.3,
                    &[
                        (-52.0, -20.0),
                        (-36.0, -14.0),
                        (-20.0, -10.0),
                        (-12.0, -6.0),
                    ],
                ),
                path(
                    1.3,
                    &[
                        (-20.0, -52.0),
                        (-14.0, -36.0),
                        (-10.0, -20.0),
                        (-6.0, -12.0),
                    ],
                ),
            ],
            relics: vec![
                relic("ne_barrels", -15.4, -21.0, 30.0),
                relic("ne_pipes", -22.6, -22.6, -45.0),
                relic("ne_wreck", -30.0, -8.4, 60.0),
                relic("ne_tower", -4.4, -29.0, 0.0),
                relic("ne_container", -28.0, -20.8, 10.0),
                relic("ne_skeleton", -44.0, -8.0, 100.0),
            ],
            ..Default::default()
        },
    }
}

/// Red canyons: two terraces, a narrow pass between mesas and a way around each side.
fn canyon_pass() -> Plan {
    Plan {
        id: "canyon_pass",
        name: "Canyon Pass",
        symmetry: Symmetry::HalfTurn,
        starts: &[(-39.0, 18.0)],
        fields: &[((-39.0, 18.0), 165.0, 5, 2), ((-41.0, -21.0), 195.0, 4, 2)],
        tech: &[("TechOilDerrick", (-2.0, 9.5))],
        centre_tech: &[],
        crates: &[
            (SupplyCrateEffect::Resources, (-29.0, -13.5)),
            (SupplyCrateEffect::Veterancy, (-9.0, 27.0)),
        ],
        terrain: TerrainSpec {
            biome: Biome::Desert,
            seed: 5,
            half: vec2(54.0, 37.0),
            high: vec![
                (
                    1,
                    poly(&[
                        (-70.0, 3.0),
                        (-31.0, 2.0),
                        (-24.0, 9.0),
                        (-23.0, 28.0),
                        (-29.0, 50.0),
                        (-70.0, 50.0),
                    ]),
                ),
                (
                    1,
                    poly(&[
                        (-24.0, -27.0),
                        (-10.0, -29.0),
                        (0.0, -24.0),
                        (-3.0, -11.0),
                        (-12.0, -5.0),
                        (-24.0, -9.0),
                    ]),
                ),
                (
                    2,
                    poly(&[
                        (-20.0, -23.0),
                        (-9.0, -25.0),
                        (-6.0, -16.0),
                        (-14.0, -11.0),
                        (-21.0, -13.0),
                    ]),
                ),
            ],
            ramps: vec![
                ramp((-16.0, 18.0), (-26.0, 18.0), 3.4, 0),
                ramp((-38.0, -5.5), (-38.0, 4.5), 3.2, 0),
            ],
            rocks: vec![
                poly(&[
                    (-24.0, -27.0),
                    (-10.0, -29.0),
                    (0.0, -24.0),
                    (-3.0, -11.0),
                    (-12.0, -5.0),
                    (-24.0, -9.0),
                ]),
                disc(-53.0, -4.0, 4.0),
                disc(-12.0, 35.0, 3.4),
            ],
            woods: vec![disc(-50.0, -34.0, 3.6), disc(-28.0, -34.0, 2.4)],
            roads: vec![
                path(
                    1.4,
                    &[
                        (-39.0, 18.0),
                        (-23.0, 18.0),
                        (-14.0, 17.0),
                        (-6.0, 7.0),
                        (0.0, 0.0),
                    ],
                ),
                path(
                    1.2,
                    &[
                        (-39.0, 14.0),
                        (-38.0, -4.0),
                        (-32.5, -18.0),
                        (-26.5, -28.5),
                        (-22.0, -32.0),
                        (-4.0, -33.0),
                        (12.0, -26.0),
                        (17.0, -18.0),
                    ],
                ),
            ],
            relics: vec![
                relic("ne_wreck", -10.8, 6.0, 50.0),
                relic("ne_container", -5.4, 13.2, 110.0),
                relic("ne_ruin_1", -31.0, -8.6, 30.0),
                relic("ne_ruin_2", -27.2, -7.4, -10.0),
                relic("ne_truck", -28.6, -17.5, 75.0),
                relic("ne_windmill", -47.5, -11.6, 20.0),
                relic("ne_skeleton", -43.0, -32.6, 45.0),
            ],
            ..Default::default()
        },
    }
}

/// Four mesas point at each other; the open cross between them is swept from every side.
fn crossfire() -> Plan {
    Plan {
        id: "crossfire",
        name: "Crossfire",
        symmetry: Symmetry::QuarterTurns,
        starts: &[(-33.0, -33.0)],
        fields: &[((-33.0, -33.0), 225.0, 4, 2), ((-34.0, -5.0), 180.0, 3, 1)],
        tech: &[("TechBunker", (-8.0, -8.0))],
        centre_tech: &[("TechOilDerrick", (0.0, 0.0))],
        crates: &[(SupplyCrateEffect::Repair, (-13.0, -34.0))],
        terrain: TerrainSpec {
            biome: Biome::Desert,
            seed: 67,
            half: vec2(48.0, 48.0),
            high: vec![
                (
                    1,
                    poly(&[
                        (-4.5, -35.0),
                        (4.0, -35.0),
                        (6.0, -26.0),
                        (3.5, -15.0),
                        (-3.5, -14.0),
                        (-6.0, -24.0),
                    ]),
                ),
                (
                    2,
                    poly(&[(-2.0, -32.0), (2.0, -31.0), (3.0, -24.0), (-2.0, -21.0)]),
                ),
            ],
            rocks: vec![
                poly(&[
                    (-4.5, -35.0),
                    (4.0, -35.0),
                    (6.0, -26.0),
                    (3.5, -15.0),
                    (-3.5, -14.0),
                    (-6.0, -24.0),
                ]),
                disc(-19.0, -18.0, 2.6),
            ],
            woods: vec![disc(-17.0, -46.0, 3.0), disc(-46.0, -16.0, 3.0)],
            roads: vec![
                path(
                    1.3,
                    &[(-33.0, -33.0), (-26.0, -16.0), (-12.5, -6.2), (0.0, 0.0)],
                ),
                path(
                    1.1,
                    &[(-31.0, -36.0), (-10.0, -40.0), (10.0, -40.0), (30.0, -36.0)],
                ),
            ],
            relics: vec![
                relic("ne_wreck", -10.2, -14.4, 75.0),
                relic("ne_barrier", -12.4, -11.2, 45.0),
                relic("ne_crates", -4.2, -10.2, 20.0),
                relic("ne_truck", -18.0, -34.4, 100.0),
                relic("ne_windmill", -43.0, -24.0, 10.0),
            ],
            ..Default::default()
        },
    }
}

/// A frozen tarn inside a ring of cliffs with four gates; the richest crystals lie at the shore.
fn ring_valley() -> Plan {
    Plan {
        id: "ring_valley",
        name: "Ring Valley",
        symmetry: Symmetry::QuarterTurns,
        starts: &[(-35.0, -35.0)],
        fields: &[((-35.0, -35.0), 225.0, 5, 1), ((-3.0, -3.0), 225.0, 0, 3)],
        tech: &[("TechRepairDepot", (-34.0, -6.0))],
        centre_tech: &[],
        crates: &[(SupplyCrateEffect::Veterancy, (-13.0, 0.0))],
        terrain: TerrainSpec {
            biome: Biome::Snow,
            seed: 83,
            half: vec2(50.0, 50.0),
            high: vec![(
                1,
                path(
                    3.2,
                    &[(-20.5, -7.5), (-18.5, -13.0), (-13.0, -18.5), (-7.5, -20.5)],
                ),
            )],
            water: vec![disc(0.0, 0.0, 6.0)],
            rocks: vec![path(
                3.2,
                &[(-20.5, -7.5), (-18.5, -13.0), (-13.0, -18.5), (-7.5, -20.5)],
            )],
            woods: vec![
                disc(-37.0, -20.0, 2.8),
                disc(-19.0, -25.6, 2.2),
                disc(-2.0, -46.0, 5.0),
            ],
            roads: vec![
                path(
                    1.3,
                    &[
                        (-35.0, -35.0),
                        (-30.0, -24.0),
                        (-27.0, -5.5),
                        (-23.0, 0.0),
                        (-9.0, 0.0),
                    ],
                ),
                path(
                    1.1,
                    &[
                        (-30.0, -32.0),
                        (-6.0, -29.0),
                        (0.0, -26.0),
                        (10.0, -30.0),
                        (32.0, -32.0),
                    ],
                ),
            ],
            relics: vec![
                relic("ne_container", -37.6, -9.4, 15.0),
                relic("ne_barrels", -37.2, -12.8, 0.0),
                relic("ne_pylon", -33.0, -14.0, 20.0),
                relic("ne_pylon", -29.4, -1.6, 15.0),
                relic("ne_wreck", -13.2, -3.6, 70.0),
                relic("ne_tower", -2.0, -33.6, 0.0),
            ],
            ..Default::default()
        },
    }
}

/// Two bastions above a river with three fords; the crystal hills guard the outer ones.
fn highland_bastion() -> Plan {
    Plan {
        id: "highland_bastion",
        name: "Highland Bastion",
        symmetry: Symmetry::HalfTurn,
        starts: &[(-34.0, 1.0)],
        fields: &[((-34.0, 1.0), 180.0, 5, 1), ((21.0, -34.0), 300.0, 2, 4)],
        tech: &[("TechOilDerrick", (-14.0, -36.0))],
        centre_tech: &[],
        crates: &[
            (SupplyCrateEffect::Repair, (-9.0, 0.0)),
            (SupplyCrateEffect::Resources, (-22.0, -34.0)),
        ],
        terrain: TerrainSpec {
            biome: Biome::Highland,
            seed: 97,
            half: vec2(50.0, 46.0),
            high: vec![
                (
                    1,
                    poly(&[
                        (-70.0, -20.0),
                        (-27.0, -19.0),
                        (-20.0, -10.0),
                        (-19.0, 9.0),
                        (-28.0, 19.5),
                        (-70.0, 21.0),
                    ]),
                ),
                (
                    1,
                    poly(&[
                        (12.0, -60.0),
                        (12.0, -36.0),
                        (16.0, -27.0),
                        (27.0, -26.0),
                        (33.0, -33.0),
                        (34.0, -60.0),
                    ]),
                ),
            ],
            ramps: vec![
                ramp((-12.0, 1.0), (-22.0, 1.0), 3.6, 0),
                ramp((-35.0, -27.0), (-35.0, -17.0), 3.2, 0),
                ramp((22.0, -19.0), (22.0, -29.0), 3.2, 0),
            ],
            water: vec![path(
                3.8,
                &[
                    (7.0, -60.0),
                    (6.0, -34.0),
                    (-3.0, -20.0),
                    (3.5, -9.0),
                    (0.0, 0.0),
                    (-3.5, 9.0),
                    (3.0, 20.0),
                    (-6.0, 34.0),
                    (-7.0, 60.0),
                ],
            )],
            fords: vec![
                path(3.7, &[(-8.0, -1.6), (8.0, 1.6)]),
                path(3.8, &[(-8.4, -26.4), (5.4, -17.6)]),
            ],
            rocks: vec![disc(-12.0, -14.0, 2.6), disc(8.0, 38.0, 2.4)],
            woods: vec![
                path(3.0, &[(-50.0, -33.0), (-46.0, -42.0), (-34.0, -45.0)]),
                disc(-12.5, 12.0, 2.4),
                disc(-7.0, -44.0, 3.4),
                disc(44.0, -30.0, 4.5),
            ],
            roads: vec![
                path(
                    1.4,
                    &[
                        (-34.0, 1.0),
                        (-20.0, 1.0),
                        (-12.0, 0.0),
                        (-8.0, -1.6),
                        (0.0, 0.0),
                    ],
                ),
                path(
                    1.2,
                    &[
                        (-34.0, -4.0),
                        (-35.0, -20.0),
                        (-32.0, -30.0),
                        (-14.0, -29.0),
                        (-1.5, -22.0),
                        (10.0, -17.0),
                        (22.0, -18.0),
                        (22.0, -30.0),
                    ],
                ),
            ],
            relics: vec![
                relic("ne_ruin_2", -14.9, -8.2, 20.0),
                relic("ne_truck", -11.4, -7.2, 60.0),
                relic("ne_tower", -27.5, -25.4, 10.0),
                relic("ne_windmill", -43.0, -26.0, 30.0),
                relic("ne_wreck", -18.2, -38.5, 40.0),
            ],
            ..Default::default()
        },
    }
}
