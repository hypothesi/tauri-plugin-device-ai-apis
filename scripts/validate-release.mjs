import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";
import process from "node:process";

const rootDir = path.dirname(fileURLToPath(new URL("../package.json", import.meta.url)));

function readJson(relativePath) {
   const filePath = path.join(rootDir, relativePath),
      content = readFileSync(filePath, "utf8");

   return JSON.parse(content);
}

function readText(relativePath) {
   const filePath = path.join(rootDir, relativePath);

   return readFileSync(filePath, "utf8");
}

function extractCargoVersion(relativePath) {
   const filePath = path.join(rootDir, relativePath),
      content = readText(relativePath),
      match = content.match(/^version = "([^"]+)"/m);

   if (!match) {
      throw new Error(`Could not find a package version in ${filePath}.`);
   }

   return match[1];
}

function extractDeviceAiDependencyVersion() {
   const filePath = path.join(rootDir, "Cargo.toml"),
      content = readText("Cargo.toml"),
      dependencyLine = content.split("\n").find((line) => {
         return line.startsWith("device-ai = {");
      });

   if (!dependencyLine) {
      throw new Error(`Could not find the device-ai dependency in ${filePath}.`);
   }

   if (!dependencyLine.includes('path = "crates/device-ai"')) {
      throw new Error(`The device-ai dependency in ${filePath} must point at crates/device-ai.`);
   }

   // The dependency may be an exact pin ("=0.3.0"); compare the version without the operator.
   const versionMatch = dependencyLine.match(/version = "=?([^"]+)"/);

   if (!versionMatch) {
      throw new Error(`The device-ai dependency in ${filePath} must declare a version.`);
   }

   return versionMatch[1];
}

function extractCargoRepository(relativePath) {
   const filePath = path.join(rootDir, relativePath),
      content = readText(relativePath),
      match = content.match(/^repository = "([^"]+)"/mu);

   if (!match) {
      throw new Error(`Could not find a repository URL in ${filePath}.`);
   }

   return match[1];
}

function extractInstallSnippetVersion(relativePath) {
   const filePath = path.join(rootDir, relativePath),
      content = readText(relativePath),
      match = content.match(/^device-ai = "([^"]+)"/mu);

   if (!match) {
      throw new Error(`Could not find a \`device-ai = "x.y.z"\` install snippet in ${filePath}.`);
   }

   return match[1];
}

function hasChangelogHeading(version) {
   const escapedVersion = version.replace(/[.*+?^${}()|[\]\\]/gu, "\\$&"),
      headingPattern = new RegExp(`^## \\[${escapedVersion}\\]`, "mu");

   return headingPattern.test(readText("CHANGELOG.md"));
}

function normalizeRepositoryURL(repositoryURL) {
   return repositoryURL.replace(/^git\+/u, "").replace(/\.git$/u, "");
}

function normalizeTagVersion(tagValue) {
   if (!tagValue) {
      return null;
   }

   const normalizedTag = tagValue.replace(/^refs\/tags\//u, "");

   if (!/^v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/u.test(normalizedTag)) {
      throw new Error(`Release tags must look like vX.Y.Z. Received: ${tagValue}`);
   }

   return normalizedTag.slice(1);
}

function main() {
   const packageJson = readJson("package.json"),
      packageVersion = packageJson.version,
      packageRepositoryURL = packageJson.repository?.url ?? "",
      cargoRepositoryURL = extractCargoRepository("Cargo.toml"),
      pluginCargoVersion = extractCargoVersion("Cargo.toml"),
      deviceAiVersion = extractCargoVersion(path.join("crates", "device-ai", "Cargo.toml")),
      deviceAiDependencyVersion = extractDeviceAiDependencyVersion(),
      deviceAiRepositoryURL = extractCargoRepository(
         path.join("crates", "device-ai", "Cargo.toml"),
      ),
      lockfile = readJson("package-lock.json"),
      exampleLockfile = readJson(path.join("examples", "tauri-app", "package-lock.json")),
      installSnippetVersion = extractInstallSnippetVersion(
         path.join("crates", "device-ai", "README.md"),
      ),
      tagVersion = normalizeTagVersion(process.argv[2]),
      mismatches = [];

   if (packageVersion !== pluginCargoVersion) {
      mismatches.push(
         `package.json version ${packageVersion} does not match Cargo.toml version ${pluginCargoVersion}.`,
      );
   }

   if (packageVersion !== deviceAiVersion) {
      mismatches.push(
         `package.json version ${packageVersion} does not match crates/device-ai/Cargo.toml version ${deviceAiVersion}.`,
      );
   }

   if (deviceAiDependencyVersion !== deviceAiVersion) {
      mismatches.push(
         `Cargo.toml depends on device-ai ${deviceAiDependencyVersion}, but crates/device-ai/Cargo.toml is ${deviceAiVersion}.`,
      );
   }

   // npm rejects a provenance-signed publish whose package.json repository does not match
   // the repository the workflow built from.
   if (!packageRepositoryURL) {
      mismatches.push(
         "package.json must declare a repository URL for provenance-signed npm publishes.",
      );
   } else if (
      normalizeRepositoryURL(packageRepositoryURL) !== normalizeRepositoryURL(cargoRepositoryURL)
   ) {
      mismatches.push(
         `package.json repository ${packageRepositoryURL} does not match Cargo.toml repository ${cargoRepositoryURL}.`,
      );
   }

   if (
      normalizeRepositoryURL(deviceAiRepositoryURL) !== normalizeRepositoryURL(cargoRepositoryURL)
   ) {
      mismatches.push(
         `crates/device-ai/Cargo.toml repository ${deviceAiRepositoryURL} does not match Cargo.toml repository ${cargoRepositoryURL}.`,
      );
   }

   if (lockfile.version !== packageVersion) {
      mismatches.push(
         `package-lock.json version ${lockfile.version} does not match package.json version ${packageVersion}.`,
      );
   }

   if (lockfile.packages?.[""]?.version !== packageVersion) {
      mismatches.push(
         `package-lock.json packages[""] version ${lockfile.packages?.[""]?.version} does not match package.json version ${packageVersion}.`,
      );
   }

   if (exampleLockfile.packages?.["../.."]?.version !== packageVersion) {
      mismatches.push(
         `examples/tauri-app/package-lock.json packages["../.."] version ${exampleLockfile.packages?.["../.."]?.version}` +
            ` does not match package.json version ${packageVersion}.`,
      );
   }

   if (!hasChangelogHeading(packageVersion)) {
      mismatches.push(`CHANGELOG.md has no "## [${packageVersion}]" heading.`);
   }

   if (installSnippetVersion !== packageVersion) {
      mismatches.push(
         `crates/device-ai/README.md install snippet uses device-ai ${installSnippetVersion}, but the release is ${packageVersion}.`,
      );
   }

   if (tagVersion && tagVersion !== packageVersion) {
      mismatches.push(
         `Release tag version ${tagVersion} does not match repository version ${packageVersion}.`,
      );
   }

   if (mismatches.length > 0) {
      console.error("Release validation failed:\n");
      mismatches.forEach((mismatch) => {
         console.error(`- ${mismatch}`);
      });
      process.exit(1);
   }

   console.log(`Release validation passed for version ${packageVersion}.`);
}

main();
