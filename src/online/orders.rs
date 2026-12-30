//! Commands of the guests on their way to the host.

use super::*;

/// Commands in the order they were given. Each is sent once, and the channel keeps the order.
#[derive(Resource, Default)]
pub(super) struct CommandOutbox(VecDeque<PlayerCommand<StableId>>);

/// Commands that the host has got, with the player who gave them.
#[derive(Resource, Default)]
pub(super) struct CommandInbox(VecDeque<(u64, PlayerCommand<StableId>)>);

impl CommandInbox {
    /// Takes a command unless it makes no sense.
    pub(super) fn accept(&mut self, player: u64, command: PlayerCommand<StableId>) {
        if command.is_sound() {
            self.0.push_back((player, command));
        }
    }
}

/// A guest sends what the player wants.
pub(super) fn send_commands(
    mut told: MessageReader<TeamCommand>,
    mut session: ResMut<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    mut outbox: ResMut<CommandOutbox>,
    ids: Query<&StableId>,
) {
    if session.phase != OnlinePhase::InMatch || session.is_host {
        told.clear();
        return;
    }
    for told in told.read() {
        if let Some(command) = told
            .command
            .with_names(|thing| ids.get(thing).ok().copied())
        {
            outbox.0.push_back(command);
        }
    }
    let Some((socket, host)) = transport.socket.as_mut().zip(session.host_peer) else {
        return;
    };
    while let Some(command) = outbox.0.front() {
        let talk = Talk::PlayerCommand(command.clone());
        if let Err(error) = talk::send(socket, host, &talk) {
            // It stays in the queue until the host is there again.
            session.say(error);
            return;
        }
        outbox.0.pop_front();
    }
}

/// The host takes the commands of its guests like those of anybody else.
pub(super) fn receive_commands(
    session: Res<OnlineSession>,
    mut inbox: ResMut<CommandInbox>,
    mut told: MessageWriter<TeamCommand>,
    things: Query<(Entity, &StableId)>,
) {
    if inbox.0.is_empty() {
        return;
    }
    let things = things
        .iter()
        .map(|(entity, id)| (*id, entity))
        .collect::<HashMap<_, _>>();
    for (player, command) in std::mem::take(&mut inbox.0) {
        let team = session
            .running
            .as_ref()
            .and_then(|running| running.team_of(player));
        let command = command.with_names(|id| things.get(&id).copied());
        if let (Some(team), Some(command)) = (team, command) {
            told.write(TeamCommand { team, command });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(units: usize) -> PlayerCommand<StableId> {
        PlayerCommand::Units {
            units: (0..units as u32).map(StableId).collect(),
            action: UnitAction::Stop,
        }
    }

    #[test]
    fn nonsense_is_not_taken() {
        let mut inbox = CommandInbox::default();
        inbox.accept(2, stop(100_000));
        let nowhere = PlayerCommand::Power {
            power: SupportPowerKind::RadarSweep,
            target: Vec3::NAN,
        };
        inbox.accept(2, nowhere);
        assert!(inbox.0.is_empty());
        inbox.accept(2, stop(1));
        assert_eq!(inbox.0.len(), 1);
    }
}
