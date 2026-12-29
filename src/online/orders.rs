//! Commands of the guests on their way to the host.

use super::*;

/// Commands in the order they were given, each with a number.
#[derive(Resource, Default)]
pub(super) struct CommandOutbox {
    last: u64,
    waiting: VecDeque<(u64, PlayerCommand<StableId>)>,
}

/// Commands that the host has got, with the player who gave them.
#[derive(Resource, Default)]
pub(super) struct CommandInbox {
    last: HashMap<u64, u64>,
    waiting: VecDeque<(u64, PlayerCommand<StableId>)>,
}

impl CommandInbox {
    /// Takes a command unless it is old or makes no sense.
    pub(super) fn accept(
        &mut self,
        player: u64,
        number: u64,
        command: PlayerCommand<StableId>,
    ) -> bool {
        let last = self.last.entry(player).or_default();
        let is_good = number > *last && command.is_sound();
        if is_good {
            *last = number;
            self.waiting.push_back((player, command));
        }
        is_good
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
            outbox.last += 1;
            let number = outbox.last;
            outbox.waiting.push_back((number, command));
        }
    }
    let Some((socket, host)) = transport.socket.as_mut().zip(session.host_peer) else {
        return;
    };
    while let Some((number, command)) = outbox.waiting.front() {
        let talk = Talk::PlayerCommand {
            number: *number,
            command: command.clone(),
        };
        if let Err(error) = talk::send(socket, host, &talk) {
            // It stays in the queue until the host is there again.
            session.say(error);
            return;
        }
        outbox.waiting.pop_front();
    }
}

/// The host takes the commands of its guests like those of anybody else.
pub(super) fn receive_commands(
    session: Res<OnlineSession>,
    mut inbox: ResMut<CommandInbox>,
    mut told: MessageWriter<TeamCommand>,
    things: Query<(Entity, &StableId)>,
) {
    if inbox.waiting.is_empty() {
        return;
    }
    let things = things
        .iter()
        .map(|(entity, id)| (*id, entity))
        .collect::<HashMap<_, _>>();
    for (player, command) in std::mem::take(&mut inbox.waiting) {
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
    fn each_command_of_a_player_counts_once_and_in_order() {
        let mut inbox = CommandInbox::default();
        assert!(inbox.accept(2, 1, stop(1)));
        assert!(!inbox.accept(2, 1, stop(1)), "the same again");
        assert!(inbox.accept(3, 1, stop(1)), "somebody else counts alone");
        assert!(inbox.accept(2, 5, stop(1)));
        assert!(!inbox.accept(2, 4, stop(1)), "too late");
    }

    #[test]
    fn nonsense_is_not_taken() {
        let mut inbox = CommandInbox::default();
        assert!(!inbox.accept(2, 1, stop(100_000)));
        let nowhere = PlayerCommand::Power {
            power: SupportPowerKind::RadarSweep,
            target: Vec3::NAN,
        };
        assert!(!inbox.accept(2, 1, nowhere));
        assert!(inbox.accept(2, 1, stop(1)), "the number is still free");
    }
}
