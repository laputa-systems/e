# Build and release

The Rust toolchain is pinned in `rust-toolchain.toml`. `make build` runs a development build. `make release` builds a stripped release for `TARGET`; the default is the host target, with Linux defaulting to a static binary linked against the pinned Crabc libc in `tasks/crabc.lock.json` (this needs `mold`). It then runs the tests against that binary. `make install` copies the release binary to `~/.local/bin/e` and ad-hoc signs it on macOS.

`make lint` checks the workspace with warnings denied (`cargo check --workspace --all-targets`). For a locked check across all features, run `cargo check --locked --all-targets --all-features`.

## hi-lite dependency

Cargo resolves dependencies including `laputa-hi-lite = "0.4"` through the `stuff` registry replacing crates.io in `.cargo/config.toml`. Changes in the adjacent [hi-lite repository](https://github.com/laputa-systems/hi-lite) do not affect this app until a compatible version is published and the dependency is updated. For local work, apply a Cargo `[patch.crates-io]` override pointing `laputa-hi-lite` at the checkout; its package version must satisfy `Cargo.toml`.

## Release workflow

The manual GitHub Actions release workflow builds macOS arm64 and Linux x86_64/aarch64 binaries, tests them, and publishes a pre-release. Buildlib, which links the Linux binaries, rejects one with an ELF interpreter or shared-library dependency. The CI workflow runs `cargo check` and tests on pushes to `main` and on pull requests.
