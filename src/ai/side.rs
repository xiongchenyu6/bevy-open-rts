//! What a computer player knows about its own side and about the enemy.

use super::*;

/// What one of its units is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Task {
    Idle,
    Moves,
    Fights,
    /// On a march to this place, fighting on the way.
    Marches(Vec3),
    Digs(ResourceKind),
    Builds(Entity),
    /// Captures, repairs, boards a bunker.
    Busy,
}

#[derive(Clone, Debug)]
pub(super) struct OwnUnit {
    pub(super) entity: Entity,
    pub(super) def: &'static registry::EntityDef,
    pub(super) unit: Unit,
    pub(super) transform: Transform,
    pub(super) task: Task,
    pub(super) is_loaded: bool,
}

impl OwnUnit {
    pub(super) fn place(&self) -> Vec3 {
        self.transform.translation
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct OwnBuilding {
    pub(super) entity: Entity,
    pub(super) def: &'static registry::EntityDef,
    pub(super) place: Vec3,
    pub(super) health: f32,
    pub(super) is_site: bool,
    pub(super) is_in_repair: bool,
    pub(super) free_beds: usize,
}

/// An enemy as it was when it was last seen.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sighting {
    pub(super) entity: Entity,
    team: Team,
    pub(super) def: &'static registry::EntityDef,
    pub(super) place: Vec3,
    pub(super) is_building: bool,
}

impl Sighting {
    pub(super) fn of_building(building: EntityRef) -> Option<Self> {
        Some(Self {
            entity: building.id(),
            team: *building.get::<Team>()?,
            def: registry::entity(building.get::<Structure>()?.id)?,
            place: building.get::<Transform>()?.translation,
            is_building: true,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Deposit {
    pub(super) entity: Entity,
    pub(super) kind: ResourceKind,
    pub(super) place: Vec3,
    /// Own workers that dig there.
    pub(super) workers: usize,
}

/// The price of a thing in ore; crystal is worth three times as much.
pub(super) fn price(def: &registry::EntityDef) -> f32 {
    (def.cost.ore + def.cost.crystal * 3) as f32
}

/// Everything one computer player knows at one moment.
pub(super) struct Side {
    pub(super) team: Team,
    pub(super) faction: SkirmishFaction,
    /// Seconds since the match began.
    pub(super) clock: f32,
    /// The middle of the base.
    pub(super) home: Vec3,
    pub(super) units: Vec<OwnUnit>,
    pub(super) buildings: Vec<OwnBuilding>,
    /// Enemies in sight now.
    pub(super) seen: Vec<Sighting>,
    pub(super) deposits: Vec<Deposit>,
    /// Neutral buildings and crates in sight or marked on the map.
    pub(super) neutral: Vec<Sighting>,
    pub(super) crates: Vec<Vec3>,
    /// Where enemies start on this map, nearest first.
    pub(super) enemy_starts: Vec<Vec3>,
}

impl Side {
    pub(super) fn count(&self, id: &str) -> usize {
        self.buildings
            .iter()
            .filter(|building| building.def.id == id)
            .count()
    }

    pub(super) fn has(&self, id: &str) -> bool {
        self.buildings
            .iter()
            .any(|building| building.def.id == id && !building.is_site)
    }

    pub(super) fn can_have(&self, def: &registry::EntityDef) -> bool {
        def.requirements.iter().all(|needed| self.has(needed))
    }

    pub(super) fn workers(&self) -> impl Iterator<Item = &OwnUnit> {
        self.units
            .iter()
            .filter(|unit| unit.def.resource_capacity > 0)
    }

    /// The nearest armed enemy in sight of a place, if it is closer than `reach`.
    pub(super) fn danger(&self, place: Vec3, reach: f32) -> Option<Vec3> {
        let armed = self.seen.iter().filter(|enemy| {
            let weapon = enemy.def.weapon;
            weapon.is_some_and(|weapon| weapon.can_attack_ground)
        });
        armed
            .map(|enemy| enemy.place)
            .filter(|enemy| xz_distance(*enemy, place) < reach)
            .min_by(|a, b| xz_distance(*a, place).total_cmp(&xz_distance(*b, place)))
    }

    /// The direction in which the nearest enemy lives.
    pub(super) fn front(&self) -> Vec3 {
        let enemy = self.enemy_starts.first().copied().unwrap_or(Vec3::ZERO);
        (enemy - self.home).with_y(0.0).normalize_or(Vec3::Z)
    }
}

type BodyItem<'a> = (
    Entity,
    &'a Team,
    &'a Transform,
    &'a Health,
    (&'a VisionRadius, Option<&'a MovementDomain>),
    Option<&'a Unit>,
    Option<&'a Structure>,
    Option<&'a UnderConstruction>,
    Has<ManualStructureRepair>,
    Option<&'a Garrison>,
    Option<&'a ResourceCargo>,
);

type TaskItem<'a> = (
    Option<&'a HarvestOrder>,
    Option<&'a ConstructOrder>,
    Option<&'a AttackMoveOrder>,
    Has<AttackOrder>,
    Has<MoveOrder>,
    (Has<CaptureOrder>, Has<RepairOrder>, Has<GarrisonOrder>),
    Has<LeavingGate>,
);

/// What a computer player may look at.
#[derive(SystemParam)]
pub(crate) struct Senses<'w, 's> {
    clock: Res<'w, MatchState>,
    map: Res<'w, SelectedSkirmishMap>,
    setup: Res<'w, MatchSetupSettings>,
    mission: Option<Res<'w, ActiveMission>>,
    visible_player: Option<Res<'w, VisiblePlayer>>,
    active: Res<'w, ActiveTeams>,
    difficulties: Res<'w, AiDifficultySettings>,
    factions: Res<'w, PlayerFactions>,
    pub(super) bounds: Res<'w, MapBounds>,
    field: Res<'w, TerrainField>,
    pub(super) grid: Res<'w, NavGrid>,
    pub(super) relations: Res<'w, TeamRelations>,
    pub(super) economies: Res<'w, Economies>,
    pub(super) queue: Res<'w, BuildQueue>,
    pub(super) cooldowns: Res<'w, SupportCooldowns>,
    pub(super) sites: BuildingSites<'w, 's>,
    bodies: Query<'w, 's, BodyItem<'static>>,
    tasks: Query<'w, 's, TaskItem<'static>, With<Unit>>,
    powers: Query<'w, 's, PowerTargetItem<'static>>,
    deposits: Query<'w, 's, (Entity, &'static Transform, &'static ResourceNode)>,
    crates: Query<'w, 's, &'static Transform, With<SupplyCrate>>,
}

impl Senses<'_, '_> {
    pub(super) fn teams(&self) -> Vec<Team> {
        let player = controlled_player_team(self.visible_player.as_deref());
        ai_controlled_teams(player, Some(&*self.active), Some(&*self.setup)).collect()
    }

    pub(super) fn is_in(&self, team: Team) -> bool {
        self.clock.is_in(team)
    }

    /// Where the player has to hold out, the other side never gives up.
    pub(super) fn may_surrender(&self) -> bool {
        !(self.mission.as_ref()).is_some_and(|mission| mission.is_about_time())
    }

    pub(super) fn difficulty(&self, team: Team) -> AiDifficulty {
        self.difficulties.difficulty(team)
    }

    /// Looks around, and keeps in mind which buildings of the enemy stand where.
    pub(super) fn look(&self, team: Team, mind: &mut Mind) -> Side {
        let mut units = Vec::new();
        let mut buildings = Vec::new();
        let mut eyes = Vec::new();
        for (
            entity,
            owner,
            transform,
            health,
            (sight, domain),
            unit,
            structure,
            site,
            repair,
            beds,
            cargo,
        ) in &self.bodies
        {
            if health.current <= 0.0 {
                continue;
            }
            if self.relations.are_allied(team, *owner) {
                eyes.push(Eye::of((
                    owner,
                    transform,
                    sight,
                    domain,
                    structure.is_some(),
                )));
            }
            let id = unit
                .map(|unit| unit.id)
                .or(structure.map(|structure| structure.id));
            let Some(def) = id.and_then(registry::entity).filter(|_| *owner == team) else {
                continue;
            };
            if let Some(unit) = unit {
                units.push(OwnUnit {
                    entity,
                    def,
                    unit: *unit,
                    transform: *transform,
                    task: self.task_of(entity),
                    is_loaded: cargo.is_some_and(|cargo| cargo.has_any()),
                });
            } else {
                buildings.push(OwnBuilding {
                    entity,
                    def,
                    place: transform.translation,
                    health: health.ratio(),
                    is_site: site.is_some(),
                    is_in_repair: repair,
                    free_beds: beds.map_or(0, |beds| beds.capacity.saturating_sub(beds.count)),
                });
            }
        }
        let looks_at = |point: Vec3, is_in_air: bool| {
            eyes.iter()
                .any(|eye| eye.sees(point, is_in_air, &self.field))
        };
        let sees = |sighting: &Sighting| {
            let point = middle_of(sighting.place, sighting.is_building);
            (sighting.is_building && self.clock.is_exposed(sighting.team))
                || looks_at(point, sighting.def.domain == registry::MoveDomain::Air)
        };

        let mut seen = Vec::new();
        let mut neutral = Vec::new();
        for (entity, owner, transform, health, _, unit, structure, ..) in &self.bodies {
            let id = unit
                .map(|unit| unit.id)
                .or(structure.map(|structure| structure.id));
            let Some(def) = id
                .and_then(registry::entity)
                .filter(|_| health.current > 0.0)
            else {
                continue;
            };
            let sighting = Sighting {
                entity,
                team: *owner,
                def,
                place: transform.translation,
                is_building: structure.is_some(),
            };
            if *owner == Team::Neutral {
                neutral.push(sighting);
            } else if self.relations.are_enemies(team, *owner) && sees(&sighting) {
                seen.push(sighting);
            }
        }
        mind.known.retain(|entity, sighting| {
            !sees(sighting) || seen.iter().any(|other| other.entity == *entity)
        });
        for sighting in seen.iter().filter(|sighting| sighting.is_building) {
            mind.known.insert(sighting.entity, *sighting);
        }

        let deposits = self
            .deposits
            .iter()
            .filter(|(_, _, node)| node.amount > 0)
            .map(|(entity, transform, node)| Deposit {
                entity,
                kind: node.kind,
                place: transform.translation,
                workers: self
                    .tasks
                    .iter()
                    .filter(|(digs, ..)| digs.is_some_and(|digs| digs.resource == Some(entity)))
                    .count(),
            })
            .collect();
        let start = |team: Team| {
            let slot = self.setup.player_spawn_slot(team);
            team_start_position_for_spawn_slot(self.map.definition(), slot)
        };
        let home = buildings
            .iter()
            .find(|building| building.def.id == "CommandCenter")
            .or(buildings.first())
            .map(|building| building.place)
            .or(units.first().map(|unit| unit.place()))
            .unwrap_or_else(|| start(team));
        let mut enemy_starts = player_teams(self.active.0.len())
            .filter(|other| {
                team_is_active(*other, Some(&*self.active))
                    && self.relations.are_enemies(team, *other)
            })
            .map(start)
            .collect::<Vec<_>>();
        enemy_starts.sort_by(|a, b| xz_distance(home, *a).total_cmp(&xz_distance(home, *b)));
        Side {
            team,
            faction: self.factions.slot_faction(team),
            clock: self.clock.clock,
            home,
            units,
            buildings,
            seen,
            deposits,
            neutral,
            crates: self
                .crates
                .iter()
                .map(|transform| transform.translation)
                .filter(|place| looks_at(middle_of(*place, false), false))
                .collect(),
            enemy_starts,
        }
    }

    fn task_of(&self, unit: Entity) -> Task {
        let Ok((digs, builds, march, attacks, moves, (captures, repairs, boards), leaves)) =
            self.tasks.get(unit)
        else {
            return Task::Idle;
        };
        if let Some(digs) = digs {
            let kind = digs
                .resource
                .and_then(|node| self.deposits.get(node).ok())
                .map(|(_, _, node)| node.kind)
                .or(digs.last_kind);
            return Task::Digs(kind.unwrap_or(ResourceKind::Ore));
        }
        if let Some(builds) = builds {
            return Task::Builds(builds.target);
        }
        if captures || repairs || boards {
            return Task::Busy;
        }
        if let Some(march) = march {
            return Task::Marches(march.destination);
        }
        match (attacks, moves || leaves) {
            (true, _) => Task::Fights,
            (false, true) => Task::Moves,
            (false, false) => Task::Idle,
        }
    }

    /// Friends, and enemies in sight, as targets for powers.
    pub(super) fn power_targets(&self, side: &Side) -> Vec<PowerTarget> {
        let is_seen = |target: &PowerTarget| {
            side.seen
                .iter()
                .any(|sighting| xz_distance(sighting.place, target.position) < 0.1)
        };
        self.powers
            .iter()
            .filter_map(PowerTarget::take)
            .filter(|target| self.relations.are_allied(side.team, target.team) || is_seen(target))
            .collect()
    }
}
