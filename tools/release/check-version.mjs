// Aufruf: node tools/release/check-version.mjs <tag>
// Schreibt `version` und `prerelease` nach $GITHUB_OUTPUT, wenn die Variable gesetzt ist.
import { appendFileSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { checkVersions } from "./version.mjs";

const read = (path) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8");

const tag = process.argv[2] ?? "";
const result = checkVersions(tag, {
  tauri: read("apps/desktop/src-tauri/tauri.conf.json"),
  cargo: read("apps/desktop/src-tauri/Cargo.toml"),
  pkg: read("apps/desktop/package.json"),
});

if (!result.ok) {
  for (const error of result.errors) {
    console.error(error);
  }
  process.exit(1);
}

console.log(`Tag ${tag} passt zur App-Version ${result.version}`);
if (process.env.GITHUB_OUTPUT) {
  appendFileSync(process.env.GITHUB_OUTPUT, `version=${result.version}\nprerelease=${result.prerelease}\n`);
}
