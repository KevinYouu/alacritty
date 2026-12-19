Scripts
=======

## Flamegraph

Run the release version of Alacritty while recording call stacks. After the
Alacritty process exits, a flamegraph will be generated and it's URI printed
as the only output to STDOUT.

```sh
./create-flamegraph.sh
```

Running this script depends on an installation of `perf`.

## Linux Packaging

Build the release binary and create the Linux `.deb` installer and standalone
binary:

```sh
cargo build --release
./scripts/package-linux.sh v0.1.5
```

Artifacts are written to `target/package/`. The script requires `scdoc`, `tic`,
`dpkg-deb`, and `readelf` (from `binutils`). It reads the binary's highest
`GLIBC_*` symbol version with `readelf` and declares that version as the `.deb`
`libc6` dependency. The release workflow uses the same script for tag builds.

## ANSI Color Tests

We include a few scripts for testing the color of text inside a terminal. The
first shows various foreground and background variants. The second enumerates
all the colors of a standard terminal. The third enumerates the 24-bit colors.

```sh
./fg-bg.sh
./colors.sh
./24-bit-colors.sh
```
