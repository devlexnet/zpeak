#!/usr/bin/env node
// `tauri build` refuses to run when the tauri crate and the @tauri-apps/api npm package differ in
// major or minor version. CI doesn't run `tauri build`, so this catches a mismatch (for example
// from a Dependabot update on one side only) before it reaches a release. Reads the two lock files.
import { readFileSync } from "node:fs";

const root = new URL("..", import.meta.url);
const cargo = readFileSync(new URL("src-tauri/Cargo.lock", root), "utf8");
const pnpm = readFileSync(new URL("pnpm-lock.yaml", root), "utf8");

const crate = cargo.match(/^name = "tauri"\nversion = "([^"]+)"/m)?.[1];
const npm = pnpm.match(/^ {6}'@tauri-apps\/api':\n {8}specifier: [^\n]+\n {8}version: ([^\s(]+)/m)?.[1];
if (!crate || !npm) {
  console.error(`Could not read the versions: tauri crate ${crate ?? "?"}, @tauri-apps/api ${npm ?? "?"}.`);
  process.exit(1);
}

const minor = (v) => v.split(".").slice(0, 2).join(".");
if (minor(crate) !== minor(npm)) {
  console.error(
    `tauri crate ${crate} and @tauri-apps/api ${npm} differ; tauri build will refuse to run.\n` +
      "Bring them to the same minor version: in src-tauri, cargo update with -p for each tauri* crate, " +
      "or pnpm update @tauri-apps/api.",
  );
  process.exit(1);
}
console.log(`tauri crate ${crate} matches @tauri-apps/api ${npm}.`);
