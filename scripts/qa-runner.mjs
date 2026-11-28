#!/usr/bin/env node
/**
 * End-to-end QA for the demo app in examples/tauri-app.
 *
 * Drives a running debug build through its automation bridge: opens every tab, saves a
 * screenshot of each, runs the in-app test suite (the same expectations the Tests tab
 * uses) and exits non-zero when anything fails.
 *
 * Start the app first:   cd examples/tauri-app && npm run tauri:dev:automation
 * Then run:              npm run qa [-- --out <dir>]
 *
 * Options (flag or environment variable):
 *   --out <dir>   QA_OUTPUT_DIR   Where screenshots go. Default: a new temporary directory.
 *   --url <url>   QA_BRIDGE_URL   Bridge address. Default: ws://127.0.0.1:9223.
 */
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";

const DEFAULT_BRIDGE_URL = "ws://127.0.0.1:9223",
   CONNECT_TIMEOUT_MS = 10_000,
   COMMAND_TIMEOUT_MS = 60_000,
   SUITE_TIMEOUT_MS = 300_000,
   APP_MOUNT_TIMEOUT_MS = 60_000,
   POLL_INTERVAL_MS = 1_000,
   TAB_SETTLE_MS = 400;

const TABS = Object.freeze([
   "capabilities",
   "llm",
   "vision",
   "text",
   "speech",
   "tests",
   "activity",
]);

const { values: options } = parseArgs({
   options: {
      out: { type: "string" },
      url: { type: "string" },
   },
});

const outputDir =
      options.out ??
      process.env.QA_OUTPUT_DIR ??
      fs.mkdtempSync(path.join(os.tmpdir(), "device-ai-qa-")),
   bridgeURL = options.url ?? process.env.QA_BRIDGE_URL ?? DEFAULT_BRIDGE_URL;

/** @type {string[]} */
const failures = [];

let nextRequestID = 0;

/**
 * @param {number} ms
 */
function wait(ms) {
   return new Promise((resolve) => {
      setTimeout(resolve, ms);
   });
}

/**
 * @param {string} name
 * @param {boolean} passed
 * @param {string} details
 */
function check(name, passed, details) {
   console.log(`${passed ? "PASS" : "FAIL"}  ${name}: ${details}`);

   if (!passed) {
      failures.push(name);
   }
}

/**
 * @returns {Promise<WebSocket>}
 */
function connect() {
   return new Promise((resolve, reject) => {
      const socket = new WebSocket(bridgeURL),
         timer = setTimeout(() => {
            socket.close();
            reject(
               new Error(`Timed out after ${CONNECT_TIMEOUT_MS} ms connecting to ${bridgeURL}.`),
            );
         }, CONNECT_TIMEOUT_MS);

      socket.addEventListener("open", () => {
         clearTimeout(timer);
         resolve(socket);
      });
      socket.addEventListener("error", () => {
         clearTimeout(timer);
         reject(
            new Error(
               `Could not connect to ${bridgeURL}. Start the demo with ` +
                  "`cd examples/tauri-app && npm run tauri:dev:automation` (debug build with the automation bridge).",
            ),
         );
      });
   });
}

/**
 * @param {WebSocket} socket
 * @param {string} command
 * @param {Record<string, unknown>} args
 */
function send(socket, command, args = {}) {
   nextRequestID += 1;

   const id = `qa-${nextRequestID}`;

   return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
         cleanup();
         reject(new Error(`${command} timed out after ${COMMAND_TIMEOUT_MS} ms.`));
      }, COMMAND_TIMEOUT_MS);

      function cleanup() {
         clearTimeout(timer);
         socket.removeEventListener("message", handleMessage);
         socket.removeEventListener("close", handleClose);
      }

      /** @param {MessageEvent} event */
      function handleMessage(event) {
         let response;

         try {
            response = JSON.parse(String(event.data));
         } catch {
            return;
         }

         if (response.id !== id) {
            return;
         }

         cleanup();

         if (response.success) {
            resolve(response.data);
            return;
         }

         reject(new Error(`${command} failed: ${response.error ?? "unknown error"}`));
      }

      function handleClose() {
         cleanup();
         reject(new Error(`The app closed the connection during ${command}.`));
      }

      socket.addEventListener("message", handleMessage);
      socket.addEventListener("close", handleClose);
      socket.send(JSON.stringify({ id, command, args }));
   });
}

/**
 * @param {WebSocket} socket
 * @param {string} script Body of an async function; its `return` value is sent back.
 */
function evaluate(socket, script) {
   return send(socket, "execute_js", { script });
}

/**
 * Entrance animations wait for a rendered frame, and a window that is not on screen gets
 * none, so a capture could show a page whose content has not appeared yet. Animations
 * that repeat forever, such as spinners, have no end to skip to and are left alone.
 *
 * @param {WebSocket} socket
 */
function finishEntrances(socket) {
   return evaluate(
      socket,
      "for (const animation of document.getAnimations()) {" +
         " if (Number.isFinite(animation.effect?.getComputedTiming().endTime)) { animation.finish(); }" +
         " } return true;",
   );
}

/**
 * @param {WebSocket} socket
 * @param {string} name
 */
async function saveScreenshot(socket, name) {
   await finishEntrances(socket);

   const response = await send(socket, "capture_native_screenshot", { format: "png" }),
      dataURL = typeof response === "string" ? response : response.dataUrl,
      filePath = path.join(outputDir, name);

   fs.writeFileSync(filePath, Buffer.from(dataURL.slice(dataURL.indexOf(",") + 1), "base64"));
   return filePath;
}

/**
 * @param {WebSocket} socket
 */
async function checkTabs(socket) {
   for (const tab of TABS) {
      const state = await evaluate(
         socket,
         `document.querySelector('[data-nav="${tab}"]').click();
       await new Promise((resolve) => { setTimeout(resolve, ${TAB_SETTLE_MS}); });
       const page = document.querySelector('[data-tab="${tab}"]');
       return { isVisible: Boolean(page) && !page.hidden, heading: page?.querySelector('h1')?.textContent ?? '' };`,
      );

      check(
         `tab ${tab}`,
         state.isVisible && state.heading.length > 0,
         `heading "${state.heading}"`,
      );
      console.log(`      screenshot ${await saveScreenshot(socket, `tab-${tab}.png`)}`);
   }
}

/**
 * @param {WebSocket} socket
 */
async function runInAppSuite(socket) {
   await evaluate(socket, `document.querySelector('[data-nav="tests"]').click(); return true;`);
   await wait(TAB_SETTLE_MS);

   const hasButton = await evaluate(
      socket,
      `const button = document.querySelector('[data-action="run-tests"]');
     if (!button || button.disabled) { return false; }
     button.click();
     return true;`,
   );

   check(
      "start in-app test suite",
      hasButton,
      hasButton ? "started" : "Run tests button missing or disabled",
   );

   if (!hasButton) {
      return;
   }

   const deadline = Date.now() + SUITE_TIMEOUT_MS;

   let state = "";

   while (Date.now() < deadline) {
      await wait(POLL_INTERVAL_MS);
      state = await evaluate(
         socket,
         `return document.querySelector('[data-testid="test-summary"]')?.dataset.state ?? '';`,
      );

      if (state === "done") {
         break;
      }
   }

   check(
      "in-app test suite finished",
      state === "done",
      state === "done" ? "done" : `still "${state}" after timeout`,
   );

   const results = await evaluate(
      socket,
      `return [...document.querySelectorAll('[data-test-id]')].map((item) => {
       return {
         id: item.dataset.testId,
         status: item.dataset.status,
         details: item.querySelector('.tests-itemDetails')?.textContent ?? '',
       };
     });`,
   );

   check("in-app tests listed", results.length > 0, `${results.length} tests`);

   for (const result of results) {
      if (result.status === "skipped") {
         console.log(`SKIP  ${result.id}: ${result.details}`);
         continue;
      }

      check(result.id, result.status === "pass", `${result.status}. ${result.details}`);
   }

   console.log(`      screenshot ${await saveScreenshot(socket, "tests-result.png")}`);
}

/**
 * The document title is set by the static HTML, so it is readable before the app has
 * rendered. The navigation exists only once the app is mounted.
 *
 * @param {WebSocket} socket
 */
async function waitForAppMount(socket) {
   const deadline = Date.now() + APP_MOUNT_TIMEOUT_MS;

   while (Date.now() < deadline) {
      if (await evaluate(socket, "return document.querySelector('[data-nav]') !== null;")) {
         return true;
      }

      await wait(POLL_INTERVAL_MS);
   }

   return false;
}

async function main() {
   fs.mkdirSync(outputDir, { recursive: true });
   console.log(`Bridge: ${bridgeURL}`);
   console.log(`Output: ${outputDir}\n`);

   const socket = await connect();

   try {
      await runChecks(socket);
   } finally {
      socket.close();
   }

   console.log(
      failures.length
         ? `\n${failures.length} check(s) failed: ${failures.join(", ")}`
         : "\nAll checks passed.",
   );
   process.exitCode = failures.length ? 1 : 0;
}

/**
 * @param {WebSocket} socket
 */
async function runChecks(socket) {
   const title = await evaluate(socket, "return document.title;");

   check("app loaded", title === "Device AI Demo", `title "${title}"`);

   if (!(await waitForAppMount(socket))) {
      throw new Error(`The app did not render within ${APP_MOUNT_TIMEOUT_MS} ms.`);
   }

   await checkTabs(socket);
   await runInAppSuite(socket);
}

main().catch((error) => {
   console.error(`\nQA run aborted: ${error instanceof Error ? error.message : String(error)}`);
   process.exitCode = 1;
});
