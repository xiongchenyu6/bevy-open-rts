//! Units that have nothing to do help friends who are attacked close by.

use super::*;

/// A call for help is heard this far away.
const HELP_M: f32 = 17.0;
/// Seconds between two calls.
const CALL_SECONDS: f32 = 0.5;

type HelperItem<'a> = (
    Entity,
    &'a Transform,
    &'a Team,
    &'a Unit,
    &'a Weapon,
    Option<&'a HoldPosition>,
);

/// Sends idle units against those who hurt their friends, if somebody on their side sees them.
pub(crate) fn help_friends(
    mut commands: Commands,
    time: Res<Time>,
    mut next_call: Local<f32>,
    lookout: Lookout,
    victims: Query<(&Transform, &Team, &RecentDamage)>,
    helpers: Query<HelperItem<'_>, (IdleUnitOrderFilter, Without<EmpDisabled>)>,
) {
    *next_call -= time.delta_secs();
    if *next_call > 0.0 {
        return;
    }
    *next_call = CALL_SECONDS;
    if victims.is_empty() {
        return;
    }
    let targets = lookout.look();
    let calls = victims
        .iter()
        .filter_map(|(place, team, damage)| {
            let enemy = targets.get(damage.by?)?;
            (targets.relations.are_enemies(*team, enemy.team) && targets.is_seen_by(*team, &enemy))
                .then_some((place.translation, *team, enemy))
        })
        .collect::<Vec<_>>();
    for (helper, place, team, unit, weapon, hold) in &helpers {
        if unit.speed <= 0.0 || weapon.damage <= 0.0 || hold.is_some_and(|hold| hold.enabled) {
            continue;
        }
        let here = place.translation;
        let nearest = calls
            .iter()
            .filter(|(_, caller, enemy)| {
                targets.relations.are_allied(*team, *caller) && weapon.can_attack(enemy.domain)
            })
            .map(|(place, _, enemy)| (xz_distance(*place, here), enemy))
            .filter(|(far, _)| *far <= HELP_M)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, enemy)) = nearest {
            // As far as the enemy is now, and no further.
            let leash = xz_distance(enemy.body.at, here);
            let order = AttackOrder::from_post(enemy.entity, here, leash);
            commands.entity(helper).try_insert(order);
        }
    }
}
