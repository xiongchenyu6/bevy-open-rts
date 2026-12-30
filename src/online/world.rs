//! The host shows the match to its guests, ten times a second.
//!
//! Once a second a [`Frame`] is complete; those in between only bring what has changed since.
//! Frames may get lost, so what happened is told again in several of them, with a number.

use super::*;

const FRAME_SECONDS: f32 = 0.1;
const COMPLETE_EVERY: u64 = 10;
/// How long an event is repeated.
const EVENT_SECONDS: f32 = 0.6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Frame {
    number: u64,
    /// The complete frame that this one changes. Complete frames have none.
    base: Option<u64>,
    /// Its things are only the changed ones when there is a base.
    field: Battlefield,
    gone: Vec<StableId>,
    events: Vec<(u64, Event)>,
}

/// Something that everybody sees or hears.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Event {
    Fired(Fired),
    Struck(Struck),
    Fell(Fell),
    News(News),
}

/// What the host has to remember between frames.
#[derive(Resource, Default)]
pub(super) struct Broadcast {
    number: u64,
    since: f32,
    /// The last complete frame.
    base: Option<(u64, Battlefield)>,
    last_event: u64,
    /// Events with their age.
    events: VecDeque<(u64, f32, Event)>,
}

impl Broadcast {
    fn note(&mut self, event: Event) {
        self.last_event += 1;
        self.events.push_back((self.last_event, 0.0, event));
    }

    fn age(&mut self, seconds: f32) {
        for (_, age, _) in &mut self.events {
            *age += seconds;
        }
        while self
            .events
            .front()
            .is_some_and(|(_, age, _)| *age > EVENT_SECONDS)
        {
            self.events.pop_front();
        }
    }

    fn next_frame(&mut self, field: Battlefield) -> Frame {
        self.number += 1;
        let events = self
            .events
            .iter()
            .map(|(number, _, event)| (*number, *event))
            .collect();
        let is_complete = self.number % COMPLETE_EVERY == 1;
        match self.base.as_ref().filter(|_| !is_complete) {
            Some((base, before)) => {
                let (field, gone) = changes(before, field);
                Frame {
                    number: self.number,
                    base: Some(*base),
                    field,
                    gone,
                    events,
                }
            }
            None => {
                self.base = Some((self.number, field.clone()));
                Frame {
                    number: self.number,
                    base: None,
                    field,
                    gone: Vec::new(),
                    events,
                }
            }
        }
    }
}

/// What is different now, and what is gone.
fn changes(before: &Battlefield, mut now: Battlefield) -> (Battlefield, Vec<StableId>) {
    let old = before
        .things
        .iter()
        .map(|thing| (thing.id, thing))
        .collect::<HashMap<_, _>>();
    let here = now
        .things
        .iter()
        .map(|thing| thing.id)
        .collect::<HashSet<_>>();
    let gone = before
        .things
        .iter()
        .map(|thing| thing.id)
        .filter(|id| !here.contains(id));
    let gone = gone.collect();
    now.things
        .retain(|thing| old.get(&thing.id) != Some(&thing));
    (now, gone)
}

/// The whole match again.
fn with_changes(before: &Battlefield, mut now: Battlefield, gone: &[StableId]) -> Battlefield {
    let new = now
        .things
        .iter()
        .map(|thing| thing.id)
        .collect::<HashSet<_>>();
    let stays = |thing: &&Thing| !new.contains(&thing.id) && !gone.contains(&thing.id);
    let old = before
        .things
        .iter()
        .filter(stays)
        .cloned()
        .collect::<Vec<_>>();
    now.things.extend(old);
    now.things.sort_unstable_by_key(|thing| thing.id);
    now
}

/// Collects what the guests should see and hear.
pub(super) fn note_events(
    time: Res<Time<Real>>,
    session: Res<OnlineSession>,
    mut broadcast: ResMut<Broadcast>,
    mut fired: MessageReader<Fired>,
    mut struck: MessageReader<Struck>,
    mut fell: MessageReader<Fell>,
    mut news: MessageReader<News>,
) {
    let running = session.running.as_ref().filter(|_| session.is_host);
    let Some(running) = running else {
        fired.clear();
        struck.clear();
        fell.clear();
        news.clear();
        return;
    };
    broadcast.age(time.delta_secs());
    let is_heard = |news: &&News| {
        let is_power = matches!(
            news.what,
            Happening::PowerCharging(_) | Happening::PowerReady(_) | Happening::PowerUsed(_)
        );
        is_power || running.is_human(news.team) || matches!(news.what, Happening::Captured { .. })
    };
    fired
        .read()
        .for_each(|fired| broadcast.note(Event::Fired(*fired)));
    struck
        .read()
        .for_each(|struck| broadcast.note(Event::Struck(*struck)));
    fell.read()
        .for_each(|fell| broadcast.note(Event::Fell(*fell)));
    news.read()
        .filter(is_heard)
        .for_each(|news| broadcast.note(Event::News(*news)));
}

pub(super) fn send_frame(world: &mut World) {
    let session = world.resource::<OnlineSession>();
    if !session.is_host || session.phase != OnlinePhase::InMatch {
        return;
    }
    let seconds = world.resource::<Time<Real>>().delta_secs();
    let mut broadcast = world.resource_mut::<Broadcast>();
    broadcast.since += seconds;
    if broadcast.since < FRAME_SECONDS {
        return;
    }
    broadcast.since %= FRAME_SECONDS;
    let field = take_battlefield(world);
    let frame = world.resource_mut::<Broadcast>().next_frame(field);
    let bytes = postcard::to_allocvec(&frame).map_err(|error| error.to_string());
    let bytes = bytes.and_then(|bytes| encode_snapshot_payload(&bytes).map_err(error_text));
    let mut transport = world.resource_mut::<OnlineTransport>();
    let sent = match (bytes, transport.socket.as_mut()) {
        (Ok(bytes), Some(socket)) => socket.broadcast_snapshot(&bytes).map_err(error_text),
        (Ok(_), None) => Ok(()),
        (Err(error), _) => Err(error),
    };
    if let Err(error) = sent {
        warn!("a frame was not sent: {error}");
    }
}

/// What a guest knows about the match.
#[derive(Resource, Default)]
pub(super) struct Replica {
    /// The last complete frame.
    base: Option<(u64, Battlefield)>,
    /// The newest frame, until it is shown.
    next: Option<(u64, Battlefield)>,
    /// What the map shows now.
    shown: Option<(u64, Battlefield)>,
    last_event: u64,
    events: Vec<Event>,
}

impl Replica {
    pub(super) fn has_picture(&self) -> bool {
        self.shown.is_some()
    }

    pub(super) fn receive(&mut self, bytes: &[u8]) {
        let Ok(bytes) = decode_snapshot_payload(bytes) else {
            return;
        };
        if let Ok(frame) = postcard::from_bytes::<Frame>(&bytes) {
            self.take(frame);
        }
    }

    fn take(&mut self, frame: Frame) {
        for (number, event) in frame.events {
            if number > self.last_event {
                self.last_event = number;
                self.events.push(event);
            }
        }
        let newest = self
            .next
            .as_ref()
            .or(self.shown.as_ref())
            .map_or(0, |(number, _)| *number);
        let field = match (frame.base, &self.base) {
            (None, _) => frame.field,
            (Some(base), Some((known, before))) if base == *known => {
                with_changes(before, frame.field, &frame.gone)
            }
            // The complete frame it is about got lost.
            _ => return,
        };
        if !field.is_sound() {
            return;
        }
        let is_newer_base = self
            .base
            .as_ref()
            .is_none_or(|(number, _)| frame.number > *number);
        if frame.base.is_none() && is_newer_base {
            self.base = Some((frame.number, field.clone()));
        }
        if frame.number > newest {
            self.next = Some((frame.number, field));
        }
    }
}

/// A guest makes its map look like the one of the host.
pub(super) fn show_frame(world: &mut World) {
    if *world.resource::<State<AppScreen>>().get() != AppScreen::InMatch
        || world.resource::<TerrainField>().is_empty()
    {
        return;
    }
    let mut replica = world.resource_mut::<Replica>();
    let events = std::mem::take(&mut replica.events);
    let next = replica.next.take();
    let shown = replica.shown.take();
    for event in events {
        match event {
            Event::Fired(fired) => drop(world.write_message(fired)),
            Event::Struck(struck) => drop(world.write_message(struck)),
            Event::Fell(fell) => drop(world.write_message(fell)),
            Event::News(news) => drop(world.write_message(news)),
        }
    }
    let shown = match next {
        Some((number, field)) => {
            put_battlefield(world, &field, shown.as_ref().map(|(_, before)| before));
            Some((number, field))
        }
        None => shown,
    };
    world.resource_mut::<Replica>().shown = shown;
}

#[cfg(test)]
impl Replica {
    pub(super) fn show_something(&mut self) {
        self.shown = Some((1, default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deposit(id: u32, amount: i32) -> Thing {
        Thing {
            id: StableId(id),
            what: What::Deposit(ResourceKind::Ore, amount),
            team: Team::Neutral,
            faction: None,
            place: Vec3::splat(id as f32),
            yaw: 0.0,
            body: None,
        }
    }

    fn field(things: &[Thing]) -> Battlefield {
        Battlefield {
            things: things.to_vec(),
            ..default()
        }
    }

    fn news(team: usize) -> Event {
        Event::News(News::new(Team::Player(team), Happening::UnitLost(None)))
    }

    #[test]
    fn frames_in_between_bring_only_changes_and_give_the_whole_match() {
        let mut host = Broadcast::default();
        let mut guest = Replica::default();
        let first = field(&[deposit(1, 100), deposit(2, 100), deposit(3, 100)]);
        guest.take(host.next_frame(first.clone()));
        assert_eq!(guest.next, Some((1, first)));
        let second = field(&[deposit(1, 100), deposit(3, 60), deposit(4, 10)]);
        let frame = host.next_frame(second.clone());
        assert_eq!((frame.field.things.len(), frame.gone.len()), (2, 1));
        guest.take(frame);
        assert_eq!(guest.next, Some((2, second)));
    }

    #[test]
    fn a_change_without_its_complete_frame_is_not_used_and_late_ones_neither() {
        let mut host = Broadcast::default();
        let first = host.next_frame(field(&[deposit(1, 100)]));
        let second = host.next_frame(field(&[deposit(1, 50)]));
        let third = host.next_frame(field(&[deposit(1, 25)]));
        let mut guest = Replica::default();
        guest.take(second.clone());
        assert_eq!(guest.next, None);
        guest.take(first);
        guest.take(third);
        guest.take(second);
        assert_eq!(guest.next, Some((3, field(&[deposit(1, 25)]))));
    }

    #[test]
    fn events_arrive_once_even_when_frames_get_lost() {
        let mut host = Broadcast::default();
        let mut guest = Replica::default();
        host.note(news(0));
        let _lost = host.next_frame(field(&[]));
        host.note(news(1));
        for _ in 0..3 {
            guest.take(host.next_frame(field(&[])));
        }
        assert_eq!(guest.events, [news(0), news(1)]);
        host.age(EVENT_SECONDS * 1.1);
        assert!(host.next_frame(field(&[])).events.is_empty());
    }

    #[test]
    fn a_frame_that_makes_no_sense_changes_nothing() {
        let mut guest = Replica::default();
        let mut broken = deposit(1, 100);
        broken.place = Vec3::NAN;
        guest.take(Broadcast::default().next_frame(field(&[broken])));
        assert_eq!(guest.next, None);
        guest.receive(b"not a frame");
        assert_eq!(guest.next, None);
    }
}
