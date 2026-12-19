# AGENTS.md

This is the `KevinYouu/alacritty` fork of Alacritty, a Rust/OpenGL terminal emulator.

- Keep code compatible with the workspace MSRV of Rust 1.85.0.
- Verify changes with `cargo test` and `cargo clippy --all-targets`.
- Format with `cargo +nightly fmt`; `rustfmt.toml` uses unstable options and CI checks with `cargo +nightly fmt -- --check`.
- End all comments with a period.
- Follow the documentation and changelog rules in `CONTRIBUTING.md` for user-visible or config changes.
- Keep fork changes focused; avoid unrelated refactors of upstream code and preserve upstream Rust style.
- Commit messages must use `<type>(<scope>): <简短说明>`.
- Merge review changes back into the original commit; do not leave separate fix or review commits.
