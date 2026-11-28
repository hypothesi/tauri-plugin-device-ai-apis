# Releasing

This repository releases from GitHub Actions only when a signed and verified `v*` tag is
pushed. The release workflow validates the committed version, reruns release checks, publishes
both Rust crates plus the npm package, and then creates a GitHub release.

## Requirements

1. You have push access to the repository.
2. You have a configured GPG key for Git tag signing, and GitHub can verify that key.
3. npm Trusted Publishing is configured for `@hypothesi/tauri-plugin-device-ai-apis`.
4. The repository has a `CARGO_REGISTRY_TOKEN` secret for crates.io publishing.

For one-time setup, follow `.github/TRUSTED_PUBLISHING_SETUP.md`.

## Files that must stay in sync

Before tagging a release, keep these version fields aligned:

1. `package.json`
2. `package-lock.json` (`version` and `packages[""].version`)
3. `examples/tauri-app/package-lock.json` (`packages["../.."].version`)
4. `Cargo.toml`
5. `crates/device-ai/Cargo.toml`
6. The root `device-ai` dependency entry in `Cargo.toml` (an exact pin, `=X.Y.Z`)
7. The `device-ai = "X.Y.Z"` install snippet in `crates/device-ai/README.md`
8. A `## [X.Y.Z]` heading in `CHANGELOG.md`

`Cargo.lock` and `examples/tauri-app/src-tauri/Cargo.lock` are committed. Commit them with
the version bump, because the workflows and `scripts/publish-crate.mjs` run cargo with
`--locked`.

## Release steps

1. Ensure `main` is up to date and clean.

   ```bash
   git checkout main
   git pull --ff-only
   ```

2. Update the release version in the repository before tagging:
   * `package.json`, then `npm install --package-lock-only` in the root and in
     `examples/tauri-app` to update both lockfiles
   * `Cargo.toml`
   * `crates/device-ai/Cargo.toml`
   * the `device-ai` dependency version in `Cargo.toml`
   * the install snippet in `crates/device-ai/README.md`
   * a new section in `CHANGELOG.md`
   * `Cargo.lock` files (run `cargo update --workspace`)

3. Run the release validation and normal quality gates:

   ```bash
   npm run release:validate -- vX.Y.Z
   npm run standards
   cargo test --locked --workspace --all-targets --all-features
   npm test
   npm run build
   cd examples/tauri-app && npm ci && npm run build
   cd ../..
   cargo package --locked --allow-dirty -p device-ai
   cargo package --list --allow-dirty -p tauri-plugin-device-ai-apis
   ```

4. Commit the version changes.

5. Create a signed annotated tag.

   ```bash
   git tag -s vX.Y.Z -m "vX.Y.Z"
   ```

6. Push the branch and the tag.

   ```bash
   git push origin main
   git push origin vX.Y.Z
   ```

## What the release workflow enforces

1. The tag name must match `v*`.
2. The tag must be annotated, not lightweight.
3. GitHub must verify the tag signature.
4. The tag version must match every file listed under "Files that must stay in sync".
5. `npm run standards` (Rust lint, `oxlint`, `tsc`), `cargo test --locked --workspace
   --all-targets --all-features`, `npm test`, `npm run build`, the example app build, and
   cargo package checks must all pass.
6. The `platform-builds` job, which calls `build-platforms.yml` for the tagged commit, must
   pass. It lints and tests on macOS (with the Swift bridge required to compile), checks
   Linux, Windows, and Android Rust targets, builds the Android Kotlin plugin, and builds the
   iOS Swift plugin. Publishing needs both `verify-release` and `platform-builds`.
7. `device-ai` publishes before `tauri-plugin-device-ai-apis`. The crates.io steps retry
   only while a freshly published dependency is missing from the crates.io index, and stop
   at once on any other failure. A yanked version stops the release.
8. npm publish uses Trusted Publishing with provenance.
9. A GitHub release is created only after publish succeeds.

If any check fails, publish is skipped and the workflow fails.

Each publish step skips a version that is already on its registry, so a workflow that fails
part way through can be rerun without hand-editing the release. Trusted Publishing needs npm
11.5.1 or newer to exchange the Actions OIDC token for a registry token, so the publish job
installs a pinned npm rather than relying on the one the runner's Node bundles.

## Recovering from a partial release

If the workflow published some artifacts and then failed, fix the cause on `main`, then move
the tag onto the fix and push it again:

```bash
git tag -d vX.Y.Z
git push origin :refs/tags/vX.Y.Z
git tag -s vX.Y.Z -m "vX.Y.Z"
git push origin vX.Y.Z
```

The rerun republishes only what is still missing.

The plugin crate preflight uses `cargo package --list` because the plugin depends on
`device-ai`, and that dependency is not available from crates.io until the release job has
published it. The actual publish job still performs the full crates.io-backed publish after
`device-ai` is available.
