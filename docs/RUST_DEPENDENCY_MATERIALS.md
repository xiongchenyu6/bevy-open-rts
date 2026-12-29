# Licences of the Rust dependencies

`Cargo.lock` names every crate and the hash of its published archive. Nearly all archives contain their licence
texts. The exceptions:

| Crate | What is known |
| --- | --- |
| constgebra 0.1.4 (through bevy_mesh, hexasphere) | declares `MIT OR Apache-2.0`; neither the archive nor the repository at that revision has a licence text |
| hexf-parse 0.2.1 (through naga) | declares `CC0-1.0`; the same |
| crc-catalog 2.5.0 | texts in the archive's folder `LICENSES/`, copied to `third-party/rust/crc-catalog-2.5.0` |
| wayland-protocols-plasma 0.3.12 | contains protocol files under several licences, copied to `third-party/rust/wayland-protocols-plasma-0.3.12` |

The packages for players contain the copied texts. Before a release, the texts of all other crates have to be
collected from their archives as well, and somebody has to review the whole list. Neither has been done.

The licences of the system libraries in the Linux package are in `LINUX_RUNTIME_SOURCE_MATERIALS.md`, those of
pictures, models and sounds in `ASSETS.md`.
