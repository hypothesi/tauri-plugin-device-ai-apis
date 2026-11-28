# Project Instructions for AI Agents

This file provides instructions and context for AI coding agents working on this project.

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:ca08a54f -->

## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for persistent knowledge — do NOT use MEMORY.md files

## Session Completion

**When ending a work session**, you MUST complete ALL steps below. Work is NOT complete until `git push` succeeds.

**MANDATORY WORKFLOW:**

1. **File issues for remaining work** - Create issues for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **PUSH TO REMOTE** - This is MANDATORY:
   ```bash
   git pull --rebase
   bd dolt push
   git push
   git status  # MUST show "up to date with origin"
   ```
5. **Clean up** - Clear stashes, prune remote branches
6. **Verify** - All changes committed AND pushed
7. **Hand off** - Provide context for next session

**CRITICAL RULES:**

- Work is NOT complete until `git push` succeeds
- NEVER stop before pushing - that leaves work stranded locally
- NEVER say "ready to push when you are" - YOU must push
- If push fails, resolve and retry until it succeeds
<!-- END BEADS INTEGRATION -->

## Build & Test

```bash
npm ci                  # install JS dependencies (also installs the husky hook)
npm run build           # clean dist-js/, then bundle guest-js/ with rollup (fails on type errors)
npm run typecheck       # tsc --noEmit
npm run lint            # oxlint .
npm test                # vitest run (tests/**/*.test.ts)
npm run standards       # what CI enforces: cargo lint-clippy, cargo lint-fmt, oxlint, tsc
npm run standards:fix   # cargo fix-clippy, cargo fix-fmt, oxlint --fix, oxfmt
cargo test --locked --workspace --all-targets --all-features
npm run release:validate -- vX.Y.Z   # version, lockfile, changelog, and README consistency
```

`cargo lint-clippy`, `cargo lint-fmt`, `cargo fix-clippy`, and `cargo fix-fmt` are aliases in
`.cargo/config.toml`. The pre-commit hook runs `npm run standards`. `Cargo.lock` files are
committed, so run cargo with `--locked` in CI and release scripts. See `RELEASING.md` and
`workflows-README.md`.

## Architecture Overview

* Root crate `tauri-plugin-device-ai-apis` (`src/`): the Tauri plugin. `commands/` holds the
  command handlers, and `desktop.rs` and `mobile.rs` are the platform adapters. On desktop it
  calls the `device-ai` crate; on mobile it calls the native plugins.
* `crates/device-ai`: the Rust crate with the platform implementations. `src/macos/` uses
  Apple frameworks and `src/windows/` covers Windows, with one module per Cargo feature.
  The Swift bridge in `src/swift/` (FoundationModels and Translation) is compiled by
  `build.rs` with `swiftc`. Set
  `DEVICE_AI_REQUIRE_SWIFT_BRIDGE=1` to make a failed Swift compile fail the build.
* `ios/` (Swift) and `android/` (Kotlin) are the native Tauri mobile plugins.
* `guest-js/`: the TypeScript API, bundled by rollup into `dist-js/` and published to npm as
  `@hypothesi/tauri-plugin-device-ai-apis`. `@tauri-apps/api` is a required peer dependency.
* `permissions/`: Tauri permission and ACL definitions.
* `examples/tauri-app`: the demo app. It depends on the root package via `file:../../`, so
  run `npm run build` in the root before building it.
* Releases publish `device-ai`, then the plugin crate, then the npm package, from a signed
  `v*` tag (`.github/workflows/release.yml`).

## Conventions & Patterns

* Rust: toolchain `1.89.0` (`rust-toolchain.toml`), Cargo dependencies pinned with `=` exact
  versions, errors as typed enums with codes (`DeviceAiErrorCode`). Code must compile for
  macOS, Windows, iOS, and Android, so gate platform code with `cfg(target_os)`.
* JS: npm only, exact versions in `package.json`, ESM TypeScript with `strict` on.
* Keep these in step when you change a public API: `guest-js/`, `src/commands/`,
  `permissions/`, the iOS and Android plugins, and `README.md`.
* Commits follow Conventional Commits (see `commitlint` rules in the global git rules).
* Each release bumps every version listed in `RELEASING.md` together and adds a
  `CHANGELOG.md` entry.
