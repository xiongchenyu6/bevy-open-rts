//! What stands, drives and flies on the battlefield.

use crate::*;

/// Goes away together with the match.
#[derive(Component)]
pub(crate) struct MatchScopedEntity;

#[derive(Component, Clone, Copy, Debug)]
#[require(Motion)]
pub(crate) struct Unit {
    pub(crate) id: Id,
    pub(crate) speed: f32,
    pub(crate) can_crush: bool,
    pub(crate) can_be_crushed: bool,
}

impl Unit {
    pub(crate) fn of(def: &registry::EntityDef) -> Self {
        Self {
            id: def.id,
            speed: def.speed,
            can_crush: def.can_crush,
            can_be_crushed: def.can_be_crushed,
        }
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) struct Structure {
    pub(crate) id: Id,
}

/// Soldiers can go inside and shoot from there.
#[derive(Component, Clone, Copy)]
pub(crate) struct Garrison {
    pub(crate) capacity: usize,
    pub(crate) damage_per_unit: f32,
    pub(crate) count: usize,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MovementDomain {
    Terrain,
    Air,
}

impl MovementDomain {
    pub(crate) fn from_registry(domain: registry::MoveDomain) -> Self {
        match domain {
            registry::MoveDomain::Terrain => Self::Terrain,
            registry::MoveDomain::Air => Self::Air,
        }
    }
}

pub(crate) fn is_infantry_unit(unit: &Unit) -> bool {
    registry::entity(unit.id).is_some_and(|def| def.armour == registry::Armour::Infantry)
}

pub(crate) fn is_worker(unit: &Unit) -> bool {
    unit.id == "Worker"
}
