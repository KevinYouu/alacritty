Scripts
=======

## Linux Packaging

Build the release binary and create the Linux `.deb` installer and standalone
binary:

```sh
cargo build --release
./scripts/package-linux.sh <tag>
```

Artifacts are written to `target/package/`. The script requires `scdoc`, `tic`,
`dpkg-deb`, and `readelf` (from `binutils`). It reads the binary's highest
`GLIBC_*` symbol version with `readelf` and declares that version as the `.deb`
`libc6` dependency. The release workflow uses the same script for tag builds.
