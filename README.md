# Bevy Open RTS

A real-time strategy game in the classic manner, made with [Bevy](https://bevy.org) 0.19. Dig ore, build a
base, field one of three armies and take the other base down: alone in a campaign of six missions, in skirmishes
against computer players, or online with up to eight players. It runs on the desktop and in browsers with WebGPU.

![An attack on a base in the desert](docs/media/battle.jpg)

**[Play in the browser](https://xiongchenyu6.github.io/bevy-open-rts/)** · **[How to play](docs/PLAYER_GUIDE.md)**

- **Three armies** with their own units, buildings, defences and powers: the technical Alliance, the brute Demons
  and the strange Chaos.
- **Eight battlefields** in desert, highland, snow and ash. Cliffs, ramps, water, rocks and woods block what they
  look like they block, for units, buildings, shots and the computer players alike.
- **Computer players** with four levels of skill. They gather, build, scout and attack by the same rules as you.

## Run it

The development shell brings the compiler and the libraries for Wayland, Vulkan and sound:

```sh
direnv allow        # or: nix develop
cargo run
```

`scripts/run_desktop.sh` does both in one step. How the packages for players are made is in
[Linux delivery](docs/DESKTOP_DELIVERY.md) and [Windows delivery](docs/WINDOWS_DELIVERY.md).

The web build needs `wasm-bindgen` and `wasm-opt`, which the shell has as well:

```sh
scripts/build_web.sh
scripts/serve_web.py    # http://127.0.0.1:8080
```

How the page loads the game and keeps it for playing without a network is in [Web delivery](docs/WEB_DELIVERY.md).

## Playing online

Players meet in rooms. One of them is the host, whose game runs the match; the others send orders and are shown
what happens. The room service is part of this repository and knows nothing about this game, so other games can
share it:

```sh
cargo run -p open-bevy-signaling
curl http://127.0.0.1:3536/healthz
```

See [Online architecture](docs/ONLINE_ARCHITECTURE.md), and
[Using the service in another game](docs/OPEN_BEVY_GAME_INTEGRATION.md).

## Working on it

[STRUCTURE.md](STRUCTURE.md) shows where things are, [ASSETS.md](ASSETS.md) where pictures, models and sounds come
from and how they are made.

Two tools run the real game without a window:

```sh
# Pictures and films: of a map, of models, of two computer players, or of a played match.
cargo run --bin shot -- play menu out 1920x1080 press=Skirmish wait=1 snap=setup press=Start wait=5 snap=battle
# Matches between computer players as numbers, to judge balance and pace.
cargo run --bin duel -- dust_basin alliance:hard:0 demon:hard:1 15
```

The head of `src/bin/shot.rs` lists everything that `shot` can do.

## Licence

The code is under MIT or Apache-2.0, as you prefer. [ASSETS.md](ASSETS.md) names the licences of the material.
