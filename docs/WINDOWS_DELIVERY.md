# Windows delivery

## On Windows

With the Rust version that the workflow names and the Visual Studio Build Tools (C++, Windows SDK):

```powershell
rustup target add x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc --bin bevy-open-rts
./scripts/package_windows.ps1
python scripts/verify_package.py dist/bevy-open-rts-windows-x86_64.zip
```

The workflow **Build Windows desktop package** does the same on GitHub and keeps the archive. It publishes nothing.

## From Linux

```sh
./scripts/package_windows_cross.sh release
```

This builds with MinGW in a container, into `target/windows-cross`, and writes its log to `logs/`. It is good for
trying things out; releases come from the build on Windows.

## The package

It contains the program, `assets`, `launch.cmd`, the licences and `BUILD_INFO.json` with the hashes of everything.
Existing packages are never overwritten. Players start `launch.cmd`. Saved games, progress and options are in
`%LOCALAPPDATA%\bevy-open-rts`, so the installation may be read-only.

## Before a release

Try the archive on a clean Windows without Rust or Visual Studio: start, sound, a match, saving and loading, an online
match with a player on another system, all from a read-only folder. The game has never been tried on a real Windows.
