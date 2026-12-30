//! Builds a lost connection again. The match, the player and the seat stay the same.

use super::*;

const RETRY_SECONDS: f32 = 1.0;

/// Whether news about a connection concerns the present one.
pub(super) fn is_present(
    transport: &OnlineTransport,
    session: &OnlineSession,
    generation: u64,
) -> bool {
    generation == transport.generation
        && transport.config.is_some()
        && session.phase != OnlinePhase::Home
}

pub(super) fn request_recovery(transport: &mut OnlineTransport) {
    if transport.config.is_some() && !transport.needs_rebuild {
        transport.recovering = true;
        transport.needs_rebuild = true;
        transport.retry_elapsed = 0.0;
    }
}

pub(super) fn recover_transport(
    time: Res<Time<Real>>,
    mut session: ResMut<OnlineSession>,
    mut transport: ResMut<OnlineTransport>,
    inbox: Res<Inbox>,
) {
    let (session, transport) = (&mut *session, &mut *transport);
    let is_waiting = transport.needs_rebuild || (!session.is_host && transport.recovering);
    if session.phase == OnlinePhase::Home || !is_waiting {
        return;
    }
    transport.retry_elapsed += time.delta_secs();
    if transport.retry_elapsed < RETRY_SECONDS || transport.authority_pending {
        return;
    }
    transport.retry_elapsed = 0.0;
    if session.is_host {
        // The ticket from the beginning lets the host in again.
        let Some(config) = transport.config.clone() else {
            return;
        };
        match connect(transport, &inbox, config) {
            Ok(()) => transport.needs_rebuild = false,
            Err(error) => session.say(error),
        }
        return;
    }
    // A guest asks the service who the host is now.
    let code = session.room.as_ref().map(|room| room.room_code.clone());
    if let (Some(code), Ok(client)) = (code, rooms::client(session)) {
        transport.authority_pending = true;
        let generation = transport.generation;
        rooms::ask(&inbox, async move {
            let room = match client.room(&code).await {
                Err(ClientError::Api { status: 404, .. }) => Ok(None),
                room => room.map(Some).map_err(error_text),
            };
            rooms::Answer::Host { generation, room }
        });
    }
}

/// The host of the same room, as the service knows it.
fn host_of(session: &OnlineSession, room: &RoomDescriptor) -> Option<PeerId> {
    let before = session.room.as_ref()?;
    let is_same = room.game_id == before.game_id
        && room.game_protocol == before.game_protocol
        && room.session_protocol == before.session_protocol
        && room.room_code == before.room_code
        && room.build_id == before.build_id;
    let id = room
        .host_peer_id
        .as_ref()
        .filter(|_| is_same && room.host_connected)?;
    Some(PeerId(id.parse().ok()?))
}

pub(super) fn hear_host(
    session: &mut OnlineSession,
    transport: &mut OnlineTransport,
    lifecycle: &mut OnlineLifecycle,
    inbox: &Inbox,
    generation: u64,
    room: Result<Option<RoomDescriptor>, String>,
) {
    if !transport.recovering || !is_present(transport, session, generation) {
        return;
    }
    transport.authority_pending = false;
    let room = match room {
        Ok(Some(room)) => room,
        Ok(None) => {
            lifecycle.put_out(host_has_left());
            return;
        }
        Err(problem) => {
            session.say(problem);
            return;
        }
    };
    let Some(host) = host_of(session, &room) else {
        session.say(t(
            "房主掉线了，正在等待…",
            "The host has lost the connection. Waiting…",
        ));
        return;
    };
    if transport.needs_rebuild {
        let Some(config) = transport.config.clone() else {
            return;
        };
        if let Err(error) = connect(transport, inbox, config) {
            session.say(error);
            return;
        }
        transport.needs_rebuild = false;
    }
    session.host_peer = Some(host);
    session.room = Some(room);
    session.since_hello = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn peer(id: u64) -> PeerId {
        PeerId(format!("00000000-0000-0000-0000-{id:012}").parse().unwrap())
    }

    fn room(host: Option<PeerId>) -> RoomDescriptor {
        RoomDescriptor {
            host_connected: host.is_some(),
            host_peer_id: host.map(|peer| peer.0.to_string()),
            ..described_room("ABC12345")
        }
    }

    /// A guest in a running match.
    fn guest() -> App {
        let mut app = build_game_app(GameAppMode::Headless);
        let descriptor = room(Some(peer(1)));
        let config = TransportConfig::player(
            "ws://127.0.0.1:1/v1/signal",
            &descriptor,
            PlayerName::new("Guest").unwrap(),
            rooms::build_id(),
            None,
            vec![],
        );
        let mut session = app.world_mut().resource_mut::<OnlineSession>();
        session.phase = OnlinePhase::InMatch;
        session.room = Some(descriptor);
        session.host_peer = Some(peer(1));
        session.player = Some(2);
        session.lobby = Some(Lobby::new("Host".into()));
        let mut transport = app.world_mut().resource_mut::<OnlineTransport>();
        transport.config = Some(config);
        transport.generation = 7;
        app
    }

    #[test]
    fn a_lost_connection_keeps_the_player_and_leaving_ends_it() {
        let mut app = guest();
        app.world_mut()
            .resource_mut::<OnlineLifecycle>()
            .lose_connection("test");
        app.world_mut()
            .run_system_once(lifecycle::process_lifecycle)
            .unwrap();
        let session = app.world().resource::<OnlineSession>();
        assert_eq!(
            (session.phase, session.player),
            (OnlinePhase::InMatch, Some(2))
        );
        let transport = app.world().resource::<OnlineTransport>();
        assert!(transport.recovering && transport.needs_rebuild);
        assert!(is_present(transport, session, 7) && !is_present(transport, session, 6));

        app.world_mut().resource_mut::<OnlineLifecycle>().leave = true;
        app.world_mut()
            .run_system_once(lifecycle::process_lifecycle)
            .unwrap();
        let session = app.world().resource::<OnlineSession>();
        let transport = app.world().resource::<OnlineTransport>();
        assert_eq!(session.phase, OnlinePhase::Home);
        assert!(transport.config.is_none() && !transport.recovering);
        assert!(!is_present(transport, session, transport.generation));
    }

    #[test]
    fn only_the_service_can_name_another_host_and_only_for_the_same_room() {
        let mut app = guest();
        let mut session = app.world_mut().remove_resource::<OnlineSession>().unwrap();
        let mut transport = app
            .world_mut()
            .remove_resource::<OnlineTransport>()
            .unwrap();
        let inbox = Inbox::default();
        let mut lifecycle = OnlineLifecycle::default();
        let mut hears = |session: &mut _, transport: &mut _, generation, room| {
            hear_host(
                session,
                transport,
                &mut lifecycle,
                &inbox,
                generation,
                Ok(room),
            );
            lifecycle.reason_to_go().is_some()
        };
        transport.recovering = true;
        let moved = room(Some(peer(9)));
        let mut foreign = moved.clone();
        foreign.room_code = RoomCode::new("FOREIGN1").unwrap();
        let mut other_build = moved.clone();
        other_build.build_id = BuildId::new("other").unwrap();
        for wrong in [foreign, other_build, room(None)] {
            assert!(!hears(&mut session, &mut transport, 7, Some(wrong)));
            assert_eq!(session.host_peer, Some(peer(1)));
        }
        assert!(!hears(&mut session, &mut transport, 6, Some(moved.clone())));
        assert_eq!(
            session.host_peer,
            Some(peer(1)),
            "an answer to an old question"
        );
        assert!(!hears(&mut session, &mut transport, 7, Some(moved)));
        assert_eq!(session.host_peer, Some(peer(9)));
        assert!(session.is_new_host(peer(9)) && !session.is_new_host(peer(8)));
        assert_eq!(session.player, Some(2));
        assert!(
            hears(&mut session, &mut transport, 7, None),
            "nobody waits for a room that is gone"
        );
    }
}
