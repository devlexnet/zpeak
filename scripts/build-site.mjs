#!/usr/bin/env node
// Builds the website: copies site/ and fills in the published GitHub Releases, so the Download
// button gets the newest DMG and releases.html lists every version with its notes.
//
//   node scripts/build-site.mjs <output folder> [releases.json]
//
// The Website workflow runs it, also when a release is published. It reads the releases from GitHub
// with GITHUB_TOKEN; a releases.json (the API's answer, saved) previews the page without it.
// When GitHub can't be read it fails, and the site already online stays as it is.
import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = process.env.GITHUB_REPOSITORY || "devlexnet/zpeak";
const site = join(dirname(fileURLToPath(import.meta.url)), "..", "site");
const [out, saved] = process.argv.slice(2);
if (!out) {
  console.error("Usage: node scripts/build-site.mjs <output folder> [releases.json]");
  process.exit(1);
}

const escape = (text) =>
  String(text).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

async function github(path, options = {}) {
  const token = process.env.GITHUB_TOKEN;
  const response = await fetch(`https://api.github.com/${path}`, {
    ...options,
    headers: {
      Accept: "application/vnd.github+json",
      "User-Agent": "zpeak-website",
      ...(token && { Authorization: `Bearer ${token}` }),
    },
  });
  if (response.status === 404 && options.optional) return null;
  if (!response.ok) throw new Error(`GitHub answered ${response.status} to ${path}`);
  return response;
}

async function releases() {
  if (saved) return JSON.parse(readFileSync(saved, "utf8"));
  const all = [];
  for (let page = 1; ; page++) {
    const some = await (await github(`repos/${REPO}/releases?per_page=100&page=${page}`)).json();
    all.push(...some);
    if (some.length < 100) return all;
  }
}

/** The tag GitHub calls latest, which installed copies update to: not always the last one published. */
async function latestTag(all) {
  if (saved) return all.find((r) => !r.prerelease)?.tag_name;
  const response = await github(`repos/${REPO}/releases/latest`, { optional: true });
  return response && (await response.json()).tag_name;
}

/** The release's notes as HTML, made safe by GitHub, without the install steps the release adds. */
async function notes(body) {
  const text = (body ?? "").split("<!-- install -->")[0].trim();
  if (!text) return "<p>No notes.</p>";
  const response = await github("markdown", {
    method: "POST",
    body: JSON.stringify({ text, mode: "markdown" }),
  });
  return response.text();
}

const day = (iso) =>
  new Date(iso).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });

async function entry(release, latest) {
  const { dmg } = release;
  const sha = dmg.digest?.replace(/^sha256:/, "");
  const name = release.tag_name.replace(/^v/, "");
  const label = release === latest ? "Latest" : release.prerelease ? "Test version" : "";
  const html = await notes(release.body);
  return `
          <article class="release" id="${escape(release.tag_name)}">
            <header>
              <h2>Zpeak ${escape(name)}${label && ` <span class="tag">${label}</span>`}</h2>
              <p><time datetime="${escape(release.published_at)}">${day(release.published_at)}</time> · ${Math.round(dmg.size / 1e6)} MB</p>
              <a class="${release === latest ? "cap" : "get"}" href="${escape(dmg.browser_download_url)}">Download ${escape(name)}</a>
            </header>
            <details${release === latest ? " open" : ""}>
              <summary>Release notes</summary>
              <div class="notes">${html}</div>
            </details>${sha ? `
            <p class="sha">SHA-256 <code>${escape(sha)}</code></p>` : ""}
          </article>`;
}

/** Replaces what is between <!-- name --> and <!-- /name -->, which must be there. */
function fill(page, name, html) {
  const block = new RegExp(`<!-- ${name} -->[\\s\\S]*?<!-- /${name} -->`);
  if (!block.test(page)) throw new Error(`No ${name} block in the page`);
  return page.replace(block, () => html);
}

const published = (await releases())
  .filter((r) => !r.draft)
  .map((r) => ({ ...r, dmg: r.assets.find((a) => a.name.endsWith(".dmg")) }))
  .filter((r) => r.dmg)
  .sort((a, b) => b.published_at.localeCompare(a.published_at));
const tag = await latestTag(published);
const latest = published.find((r) => r.tag_name === tag);

cpSync(site, out, { recursive: true });
if (latest) {
  const path = join(out, "index.html");
  const page = readFileSync(path, "utf8");
  const version = escape(latest.tag_name.replace(/^v/, ""));
  writeFileSync(
    path,
    fill(
      page,
      "download",
      `<a class="cap" href="${escape(latest.dmg.browser_download_url)}">Download for Mac</a>
          <small>Version ${version} · <a href="releases.html">what's new and older versions</a><br />Free and open source · macOS 13+ on Apple Silicon</small>`,
    ),
  );
}
if (published.length) {
  const path = join(out, "releases.html");
  const entries = [];
  for (const release of published) entries.push(await entry(release, latest));
  writeFileSync(path, fill(readFileSync(path, "utf8"), "releases", entries.join("\n")));
}
console.log(`Website: ${published.length} version(s), latest ${latest?.tag_name ?? "none"}`);
