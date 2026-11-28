import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";
import process from "node:process";

const rootDir = path.dirname(fileURLToPath(new URL("../package.json", import.meta.url))),
   CRATE_MANIFESTS = Object.freeze({
      "device-ai": path.join("crates", "device-ai", "Cargo.toml"),
      "tauri-plugin-device-ai-apis": "Cargo.toml",
   }),
   PUBLISH_ATTEMPTS = 10,
   RETRY_DELAY_MS = 30000,
   NOT_PUBLISHED_STATUS = 404,
   // Cargo prints one of these while a dependency published moments ago is not in the index yet.
   DEPENDENCY_NOT_INDEXED_PATTERN =
      /no matching package named|failed to select a version for the requirement/u,
   USER_AGENT = "tauri-plugin-device-ai-apis-release";

function extractCargoVersion(relativePath) {
   const filePath = path.join(rootDir, relativePath),
      content = readFileSync(filePath, "utf8"),
      match = content.match(/^version = "([^"]+)"/mu);

   if (!match) {
      throw new Error(`Could not find a package version in ${filePath}.`);
   }

   return match[1];
}

async function isPublished(crateName, version) {
   const response = await fetch(`https://crates.io/api/v1/crates/${crateName}/${version}`, {
      headers: { "user-agent": USER_AGENT },
   });

   if (response.status === NOT_PUBLISHED_STATUS) {
      return false;
   }

   if (!response.ok) {
      throw new Error(
         `crates.io returned ${response.status} while checking ${crateName} ${version}.`,
      );
   }

   const body = await response.json();

   // crates.io keeps answering 200 for a yanked version, but it cannot be installed from a new lockfile.
   if (body.version?.yanked) {
      throw new Error(
         `${crateName} ${version} is on crates.io but yanked. Bump the version instead of republishing.`,
      );
   }

   return true;
}

function runCargoPublish(crateName) {
   const result = spawnSync("cargo", ["publish", "--locked", "-p", crateName], {
      cwd: rootDir,
      encoding: "utf8",
      stdio: ["inherit", "inherit", "pipe"],
   });

   if (result.error) {
      throw new Error(`Could not run cargo: ${result.error.message}`);
   }

   process.stderr.write(result.stderr);

   return {
      succeeded: result.status === 0,
      isDependencyPending: DEPENDENCY_NOT_INDEXED_PATTERN.test(result.stderr),
   };
}

function wait(durationMS) {
   return new Promise((resolve) => {
      setTimeout(resolve, durationMS);
   });
}

async function main() {
   const crateName = process.argv[2],
      manifestPath = CRATE_MANIFESTS[crateName];

   if (!manifestPath) {
      const knownCrates = Object.keys(CRATE_MANIFESTS).join(", ");

      throw new Error(`Unknown crate ${crateName}. Expected one of: ${knownCrates}.`);
   }

   const version = extractCargoVersion(manifestPath);

   for (let attempt = 1; attempt <= PUBLISH_ATTEMPTS; attempt++) {
      if (await isPublished(crateName, version)) {
         console.log(`${crateName} ${version} is already on crates.io. Skipping publish.`);
         return;
      }

      const { succeeded, isDependencyPending } = runCargoPublish(crateName);

      if (succeeded) {
         console.log(`Published ${crateName} ${version}.`);
         return;
      }

      if (!isDependencyPending) {
         throw new Error(
            `cargo publish failed for ${crateName} ${version}. See the cargo output above.`,
         );
      }

      if (attempt < PUBLISH_ATTEMPTS) {
         console.log(
            `Publish attempt ${attempt} for ${crateName} failed because a dependency is not in the` +
               ` crates.io index yet. Retrying in ${RETRY_DELAY_MS / 1000} seconds.`,
         );
         await wait(RETRY_DELAY_MS);
      }
   }

   throw new Error(`Could not publish ${crateName} ${version} after ${PUBLISH_ATTEMPTS} attempts.`);
}

main().catch((error) => {
   console.error(error.message);
   process.exit(1);
});
