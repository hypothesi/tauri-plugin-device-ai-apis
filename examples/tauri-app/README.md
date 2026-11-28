# Device AI Demo

A reference app for `tauri-plugin-device-ai-apis`. It calls every plugin API from a small
UI, shows the exact function each control maps to, and runs an end-to-end test suite
against bundled samples. It builds the local plugin crate and the local JS package, so it
always exercises the code in this repository.

## Run it

From the repository root:

```bash
npm run build            # builds dist-js/, which the demo imports
cd examples/tauri-app
npm ci
npm run tauri dev
```

Rebuild the root package after changing `guest-js/`.

Other targets:

* `npm run dev`: Vite only, in a browser. The Rust plugin is not loaded, so only the
  web fallbacks (Web Speech, `BarcodeDetector`) work.
* `npm run tauri android dev` / `npm run tauri ios dev`: mobile, once the platform
  toolchains are installed.

On macOS, a build that includes the Swift LLM bridge requires macOS 26
(`bundle.macOS.minimumSystemVersion`). The privacy usage descriptions in
`src-tauri/Info.plist` are merged into the app by Tauri on macOS and iOS.

## Automated QA

`scripts/qa-runner.mjs` at the repository root drives the running app, opens every tab,
saves screenshots, runs the in-app test suite and exits non-zero on any failure. It
talks to the app through the automation bridge described below.

```bash
cd examples/tauri-app
npm run tauri:dev:automation     # debug build with the bridge
# in a second terminal, from the repository root:
node scripts/qa-runner.mjs --out ./qa-output
```

`--out` (or `QA_OUTPUT_DIR`) sets the screenshot directory; the default is a new
temporary directory. `--url` (or `QA_BRIDGE_URL`) overrides `ws://127.0.0.1:9223`.

### Automation bridge security

The bridge (`tauri-plugin-mcp-bridge`) can run arbitrary JavaScript in the webview, which
can call every plugin command. It has no authentication, so it is opt-in and debug-only:

* It is an optional dependency behind the `automation` Cargo feature, which only
  `npm run tauri:dev:automation` enables. A plain `tauri dev` or `tauri build` does not
  compile it.
* `src-tauri/src/lib.rs` refuses to compile when the feature is enabled in a release
  build.
* It listens on `127.0.0.1` only, never on other network interfaces.
* Its permissions (`src-tauri/automation-capability.json`) are granted at runtime only
  when the bridge is compiled in, so release builds do not reference them.

## Code layout

* `src/App.svelte`: sidebar navigation and the tab pages. Every tab stays mounted, so
  inputs, results and open sessions survive switching tabs.
* `src/components/tabs/`: one component per tab. Each tab owns its state and calls the
  plugin directly. `tabs/llm/` holds the language model sub-sections.
* `src/components/ui/`: shared primitives (page header, panel, button, form fields,
  file picker, result block, status badge, empty state, inline error, segmented tabs).
* `src/lib/Operation.svelte.js`: pending, result, error and duration state for one plugin
  call, with logging and screen-reader announcements. Every tab uses it.
* `src/lib/*.svelte.js`: shared state for capabilities, the activity log and the global
  status indicator.
* `src/lib/errors.js`: maps plugin errors to messages with the typed helpers
  (`isPermissionError`, `isModelNotInstalled`, `isFeatureNotAvailable`, ...).
* `src/lib/test-suite.js`: the in-app test suite. Expectations for the sample files are
  in `public/samples/manifest.json`.
* `src/styles/`: design tokens (`_tokens.scss`), mixins (injected into every component by
  `vite.config.js`) and base styles.

## Sample assets

`public/samples/` holds the inputs for the test suite and the Vision tab samples.

* `face_detection.jpg`: *Mona Lisa* by Leonardo da Vinci (c. 1503-1506), scaled to
  1000 px. Source:
  <https://commons.wikimedia.org/wiki/File:Mona_Lisa,_by_Leonardo_da_Vinci,_from_C2RMF_retouched.jpg>.
  Public domain: the author died more than 100 years ago, and Wikimedia Commons marks
  the file as public domain.
