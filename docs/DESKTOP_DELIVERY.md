# Linux delivery

Build inside the development shell, then pack:

```sh
cargo build --release --bin bevy-open-rts
./scripts/package_linux.sh target/release/bevy-open-rts dist
```

The script needs Python 3.11, `patchelf`, `strip`, `ldd` and `tar`, and finds Wayland and xkbcommon through
`LD_LIBRARY_PATH`, which the shell sets. The archive contains the program, `assets`, the libraries it needs and their
licences, and `BUILD_INFO.json` with the hashes of everything. `scripts/verify_package.py` compares an archive with
these hashes, `scripts/verify_runtime_assets.py` an unpacked folder. Existing packages are never overwritten.

Players start `launch.sh`, from any folder. The installation may be read-only: saved games, progress and options are
in `$XDG_DATA_HOME/bevy-open-rts`, or `~/.local/share/bevy-open-rts`. The computer has to bring a Vulkan driver, a
Wayland desktop and ALSA. Without a sound card the game runs silently.

## Before a release

Try the packed archive, not the build folder: on a computer without Nix, with graphics of AMD, Intel and NVIDIA, with
sound, from a read-only folder; start, play a match, save, quit, load. For Steam, build inside the SDK of the runtime
the store entry asks for and repeat this there. None of it has been done for the present game.
