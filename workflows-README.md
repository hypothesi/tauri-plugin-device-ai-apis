# GitHub Actions workflows

This repository has three GitHub Actions workflows:

1. `test.yml` runs on pushes to `main` and on pull requests, with these jobs:
   * `fmt` runs `cargo lint-fmt` and `clippy` runs `cargo lint-clippy` (aliases in
     `.cargo/config.toml`, the same ones `npm run standards` uses)
   * `test` runs `cargo test --locked --workspace --all-targets --all-features` on Linux
   * `js` runs `npm run lint`, `npm run typecheck`, `npm test`, `npm run build`, and the
     example app build
2. `build-platforms.yml` runs on pushes to `main` and on pull requests, and `release.yml`
   calls it with `workflow_call`:
   * `rust-desktop` runs `cargo check` on Ubuntu and Windows (Windows covers `src/windows/`)
   * `rust-macos` runs `cargo lint-clippy` and `cargo test --workspace` on a macOS runner,
     with `DEVICE_AI_REQUIRE_SWIFT_BRIDGE=1` so a Swift bridge compile error fails the job.
     It is the only job that compiles and tests `src/macos/`
   * `rust-mobile-check` runs `cargo check --target aarch64-linux-android` (type-check
     only, no linking, no NDK). The iOS Rust target cannot be checked on Linux (Apple SDK
     headers); `ios-example` covers it on a macOS runner
   * `android-example` builds the example app's Android APK, compiling the Kotlin plugin
     (`DeviceAiPlugin.kt`). It is the only gate that catches Kotlin compile errors
   * `ios-example` builds the Swift package and the example app for the iOS simulator. The
     direct package build compiles `DeviceAiPlugin.swift`; simulator builds need no signing
3. `release.yml` runs only when a `v*` tag is pushed. The tag must be an annotated tag with a
   GitHub-verified signature.

## Release workflow behavior

When a signed release tag is pushed, `release.yml` does this:

1. Verifies the tag is annotated and GitHub marks its signature as verified.
2. Confirms the tag version matches every versioned file (`npm run release:validate`):
   - `package.json`, `package-lock.json`, and `examples/tauri-app/package-lock.json`
   - `Cargo.toml`, `crates/device-ai/Cargo.toml`, and the root crate's `device-ai`
     dependency version
   - the install snippet in `crates/device-ai/README.md`
   - a heading for the version in `CHANGELOG.md`
3. Re-runs the repository release gates in `verify-release`:
   - `npm run standards`
   - `cargo test --locked --workspace --all-targets --all-features`
   - `npm test`
   - `npm run build`
   - the example app build
   - `cargo package --locked` for `device-ai`
   - `cargo package --list` for the plugin crate, because the plugin depends on `device-ai`
     being present on crates.io before a full publish verification can succeed
4. Runs `build-platforms.yml` against the tagged commit in the `platform-builds` job.
   `publish-release` needs both `verify-release` and `platform-builds`, so no publish happens
   unless the macOS, Windows, Android, and iOS builds pass.
5. Publishes `device-ai` to crates.io.
6. Publishes `tauri-plugin-device-ai-apis` to crates.io, retrying only while the `device-ai`
   release is missing from the crates.io index.
7. Publishes `@hypothesi/tauri-plugin-device-ai-apis` to npm with provenance.
8. Creates a GitHub release for the tag with generated release notes.

## Required repository configuration

Before the first release, complete the one-time setup in `.github/TRUSTED_PUBLISHING_SETUP.md`.

The workflow expects:

1. npm Trusted Publishing for `@hypothesi/tauri-plugin-device-ai-apis`
2. a repository secret named `CARGO_REGISTRY_TOKEN` (crates.io publishing)
3. maintainers who create release tags to have a GPG key configured locally and uploaded to
   GitHub so tag signatures verify
