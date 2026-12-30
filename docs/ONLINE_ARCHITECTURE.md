# Matches online

One player opens a room and is its host: the match runs on that machine. The others send it their orders and get the
battlefield back. A small service lists the rooms and brings the players together; after that they talk to each other
directly over WebRTC, or through a TURN relay when nothing else gets through.

| Part | What it does |
| --- | --- |
| `services/open-bevy-signaling` | the service: rooms, tickets, exchange of WebRTC descriptions, TURN credentials |
| `crates/open-bevy-net` | the client any game can use: rooms over HTTP, the connection, packing of snapshots |
| `crates/open-bevy-protocol` | the types both sides share |
| `src/online` | what this game says to its players |

`OPEN_BEVY_GAME_INTEGRATION.md` tells how another game uses the first three.

## The service

There are two builds with the same interface: a native one (Axum, rooms in memory, `deploy/signaling`) and one for
Cloudflare Workers (a directory object and one hibernating object per room,
`services/open-bevy-signaling/cloudflare-worker`). It carries no game packets and knows nothing about games. A room is
found by `(game_id, game_protocol, room_code)`:

- `game_id` is the name of the game, `build_id` the exact build: another build is turned away before the connection;
- `session_protocol` is the version of the service, `game_protocol` that of the game's packets, now 7.

```text
GET  /healthz  /readyz  /metrics
GET  /v1/config                                       versions and ICE servers with short-lived TURN credentials
POST /v1/rooms                                        opens a room
GET  /v1/rooms?game_id=…&game_protocol=…              the public rooms
GET  /v1/rooms/{game_id}/{game_protocol}/{room_code}  one room, listed or not
wss  /v1/signal/{game_id}/{game_protocol}/{room_code}?name=…&role=host|player|spectator&build_id=…&ticket=…
```

```sh
curl -sS http://127.0.0.1:3536/v1/rooms -H 'content-type: application/json' -d '{
  "game_id": "bevy-open-rts", "build_id": "0.1.0+git.abcdef0", "session_protocol": 1, "game_protocol": 7,
  "max_peers": 8, "visibility": "public", "metadata": {"map": "four_corners"}
}'
```

The answer holds the room, its address and the ticket of the host. The host connects first and keeps the ticket: with
it, it may come back to its room after a lost connection. Private rooms ask the others for a join token.

Over the socket go `matchbox_protocol::JsonPeerRequest` and `JsonPeerEvent` as text, so a stock
`matchbox_socket::WebRtcSocketBuilder` works. `IdAssigned` comes first; who is there already gets `NewPeer` and makes
the offer; `PeerLeft` tells that somebody has gone. When the host is gone, nobody new gets in, and after a while the
service closes the room.

Browsers cannot send headers with a WebSocket, so tickets travel in the address: always use TLS, and do not log query
strings at the proxy.

## The match

Channel 0 is reliable and ordered: the talk of the lobby, orders, start and end. Channel 1 may lose packets and brings
the battlefield.

1. The host runs the only simulation. Guests show what it sends and never compute results themselves.
2. Guests send the same `TeamCommand`s that the interface, the computer players and the campaign use. They name things
   by their number in the match, never by a Bevy `Entity`.
3. The host checks who sends an order and whether it is allowed, and carries it out like its own.
4. Ten times a second it sends a `Frame`. Every tenth is complete, the others contain what has changed since the last
   complete one. A guest who misses the complete one waits for the next.
5. What happened in a moment, shots, hits, explosions, news, is repeated in several frames with a number, so that a
   lost packet hides nothing and nothing is shown twice.

The host's clock starts when every guest sees the battlefield, or after 30 seconds.

Snapshots are packed with LZ4 when that makes them smaller. A packet may have 64 KiB, unpacked 4 MiB.

Somebody whose connection breaks has 30 seconds to come back; the seat, the base and the army stay. After that the
host takes the side out of the match. When the host's connection breaks, everybody waits for it in the same way. After
the match all go back to the room and can start another one.

In a browser a guest also comes back when the page has to be loaded anew: the tab keeps the key of its player, its
address names the room, and a mark in its history says that the player was in there. The host cannot do that, since the
match is on that machine alone.

A browser lets a page sleep that nobody looks at. While its player is in a room, the page of this game drives the game
with a worker's clock then, ten times a second. A phone can stop it all the same; after four seconds without anything
new from the host the guests are told that it does not answer.

While the page for online matches is open it asks for the public rooms every four seconds. Rooms whose host is not
connected are left out, and so is the one that the player has just closed: the service lists it for half a minute more.

## Running it

The game uses the address in `OPEN_BEVY_SIGNALING_URL`, read when it starts and when it was built, or the public one.
In a browser `?service=http://127.0.0.1:<port>` names a service on the same machine, for tests.
A service of your own needs:

- HTTPS in front of it, with limits per address;
- `CLOUDFLARE_TURN_KEY_ID` and `CLOUDFLARE_TURN_API_TOKEN`, or players behind strict routers cannot meet. The service
  never hands these out;
- the list of web addresses that may use it, `OPEN_BEVY_ALLOWED_ORIGINS` or `ALLOWED_ORIGINS`.

## Checking it

`cargo test online` checks what host and guests say to each other: seats, orders, snapshots, lost connections and the
way back to the room.
`scripts/browser-smoke/multiplayer.mjs` opens the packed web build in two browsers and goes through the real
interface: one opens a room, the other finds it in the list, leaves it and comes back with its code. They fight, the
page of the guest is loaded anew, and the guest gives up. At last it follows the link to the room. With
`OPEN_BEVY_FORCE_RELAY=1` both may only use the relay, and the script checks with the browser's statistics that they
did. The workflow for the web build runs it.
