#!/usr/bin/env node
// Prepares a release: puts the version in package.json, Cargo.toml, Cargo.lock and tauri.conf.json,
// and dates its section in CHANGELOG.md. Changes files only; merging them into main is what makes the
// Release workflow build the version and draft its GitHub Release (docs/RELEASING.md).
//
//   node scripts/release.mjs 0.2.0
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const version = process.argv[2];
const fail = (message) => {
  console.error(message);
  process.exit(1);
};
if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) fail("Usage: node scripts/release.mjs <version>, such as 0.2.0");

const edits = [];
function edit(file, pattern, replacement) {
  const path = join(root, file);
  const before = readFileSync(path, "utf8");
  if (!pattern.test(before)) fail(`${file}: found no version to change.`);
  edits.push([path, before.replace(pattern, replacement)]);
}
const keep = (_, before) => before + version;
edit("package.json", /^( {2}"version": ")[^"]+/m, keep);
edit("src-tauri/tauri.conf.json", /^( {2}"version": ")[^"]+/m, keep);
edit("src-tauri/Cargo.toml", /^(version = ")[^"]+/m, keep);
edit("src-tauri/Cargo.lock", /(name = "zpeak"\nversion = ")[^"]+/, keep);

const path = join(root, "CHANGELOG.md");
let log = readFileSync(path, "utf8");
const today = new Date().toLocaleDateString("sv-SE"); // YYYY-MM-DD, local time
const unreleased = log.match(/^## \[Unreleased\]\n([\s\S]*?)(?=^## \[|(?![\s\S]))/m)?.[1].trim();
const heading = `## [${version}] - `;
if (log.includes(heading + "not yet released")) {
  // A section written ahead of its release: anything still under Unreleased would be left out of it.
  if (unreleased) fail(`CHANGELOG.md: move the Unreleased notes into the ${version} section first.`);
  log = log.replace(heading + "not yet released", heading + today);
} else if (log.includes(heading)) {
  fail(`CHANGELOG.md already has a dated section for ${version}.`);
} else {
  if (!unreleased) fail("CHANGELOG.md has nothing under Unreleased.");
  log = log.replace("## [Unreleased]\n", `## [Unreleased]\n\n${heading}${today}\n`);
}
edits.push([path, log]);

for (const [file, text] of edits) writeFileSync(file, text);
console.log(`Ready to release ${version}. Check the diff, then open a pull request and merge it into main.`);
