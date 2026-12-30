# Where things are

## Workspace

- `.` — the game, `bevy-open-rts`. A plain `cargo run` starts it.
- `crates/open-bevy-protocol` — what a room service and its clients say to each other. Knows no game and no Bevy.
- `crates/open-bevy-net` — a client for rooms and connections between players, native and in browsers. Games poll
  it and run its loop on their own task pool. `examples/universal_room.rs` is the smallest user of it.
- `services/open-bevy-signaling` — the room service: a native server, and the same contract for Cloudflare Workers
  in `cloudflare-worker/`. `deploy/signaling` holds the container and the proxy around the native one.

## The game (`src/`)

Rules, view and interface are kept apart. The rules leave facts behind (`Fired`, `Struck`, `Fell`, `News`, positions,
health); the view, the sounds and the interface read them and never change them. Matches without a picture, like the
tests and `duel`, load the rules only.

**Every thing a player does goes one way:** pointer, keys and command card write a `TeamCommand` (`commands.rs`), and so
do computer players and, over the network, the guests of an online match.

| Rules | |
| --- | --- |
| `registry.rs` | every unit and building: numbers, price, needs, who has it, names |
| `things.rs`, `spawn.rs`, `footprint.rs` | what stands on the battlefield, how it gets there, and how much room it takes |
| `terrain.rs`, `terrain/spec.rs`, `maps/` | the battlefields. A map is a few shapes; heights, kinds of ground, the ways, the picture and the small map all come from them |
| `nav.rs`, `movement.rs`, `movement/march.rs` | searching ways, moving along them without overlapping, marching together |
| `orders.rs`, `orders/`, `commands.rs` | orders, waiting orders, and what a click means |
| `combat.rs`, `combat/`, `support_powers.rs` | targets, guns, flying shots, damage, experience, repair, powers |
| `economy.rs`, `economy/`, `production.rs`, `production/` | ore, crystal, power, crates, training, building sites and where they may be |
| `ai.rs`, `ai/` | computer players |
| `rules.rs`, `setup.rs`, `teams.rs`, `factions.rs`, `campaign.rs`, `duel.rs` | clock, end of a match, setup, sides, missions, matches for measuring |
| `snapshot.rs`, `save.rs`, `online.rs`, `online/` | a match as plain data, which saved games and the network share |

| View | |
| --- | --- |
| `view.rs`, `camera.rs`, `canvas.rs`, `scene.rs`, `weather.rs` | the order of drawing, camera, how sharp the battlefield is drawn, light, weather |
| `terrain/{ground,water,scatter,overview}.rs` | ground, water, rocks and plants, the map from above |
| `model.rs`, `bones.rs`, `figure.rs`, `army.rs`, `army/` | the model files, soldiers' movements, drawing many figures at once, what moves on them, wrecks |
| `effects.rs`, `effects/`, `sprites.rs`, `marks.rs`, `fog.rs` | shots, fire, smoke, explosions; rings, bars and plans; fog of war |
| `sound.rs`, `sound/`, `news.rs` | what is heard, and what the player is told |

| Interface | |
| --- | --- |
| `ui.rs`, `ui/{style,controls,glyphs,pieces,tooltip,cursor}.rs` | screen sizes, letters and plates, everything that can be pressed, signs, explanations, the pointer |
| `ui/hud.rs`, `ui/hud/` | the interface over a battle |
| `ui/menu.rs`, `ui/menu/` | all pages around the battles |
| `pointer.rs`, `selection.rs` | mouse and fingers, what is selected |
| `language.rs`, `preferences.rs`, `storage.rs`, `campaign_progress.rs`, `loading.rs`, `web_delivery.rs` | both languages, options, what is kept between runs, loading |

`app.rs` puts all of it together. `shot_api.rs` and `src/bin/{shot,duel}.rs` are the tools described in the README.

## Making the material (`tools/`)

`tools/art/` builds models, ground, plants, signs and portraits with Blender and Python, `tools/audio/` the sounds.
[ASSETS.md](ASSETS.md) says which script makes which file. The rest of `tools/` packs and tests the web page.

## The page (`web/`) and packages (`scripts/`)

See [Web delivery](docs/WEB_DELIVERY.md), [Linux delivery](docs/DESKTOP_DELIVERY.md) and
[Windows delivery](docs/WINDOWS_DELIVERY.md).
