# System libraries in the Linux package

`scripts/package_linux.sh` puts the program's dynamic libraries into the package: glibc, Wayland, libxkbcommon,
libffi, GCC's runtime and ALSA. Their licence texts are in `third-party/linux-runtime`, with a manifest of the exact
versions. The script stops when the libraries at hand are not those of the manifest; then the manifest and the texts
have to be brought up to date with the new versions.

Several of these licences ask for the sources of the very same build to be offered along with the package. Prepare
them together with the release: the source inputs, all patches and the build description of each library. That has not
been done for a public release.
