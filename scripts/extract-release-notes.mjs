import { randomBytes } from "node:crypto";
import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

function escapeRegExp(str) {
  return str.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function findSectionBody(changelog, headingPattern) {
  const lines = String(changelog || "").replace(/\r\n?/g, "\n").split("\n");
  const startIdx = lines.findIndex((line) => headingPattern.test(line));
  if (startIdx === -1) {
    return "";
  }
  const body = [];
  for (let i = startIdx + 1; i < lines.length; i += 1) {
    if (/^##\s+/.test(lines[i])) {
      break;
    }
    body.push(lines[i]);
  }
  return body.join("\n").trim();
}

function findVersionBody(changelog, version) {
  const cleanVer = String(version || "").trim().replace(/^v/i, "");
  if (!cleanVer) {
    return "";
  }
  const verPattern = new RegExp(
    `^##\\s+\\[?v?${escapeRegExp(cleanVer)}\\]?(?:\\s+-\\s+.*|\\s*)$`,
    "i",
  );
  return findSectionBody(changelog, verPattern);
}

function findUnreleasedBody(changelog) {
  return findSectionBody(changelog, /^##\s+\[?Unreleased\]?\s*$/i);
}

/**
 * Extracts the Markdown body for `version` (e.g. "1.3.2") from a single
 * Keep-a-Changelog style file, falling back to `[Unreleased]` and finally a
 * minimal single-line summary.
 *
 * @param {string} changelog
 * @param {string} version
 * @returns {string}
 */
export function extractReleaseNotes(changelog, version) {
  const cleanVer = String(version || "").trim().replace(/^v/i, "");
  const matched = findVersionBody(changelog, cleanVer);
  if (matched) {
    return matched;
  }
  const unreleased = findUnreleasedBody(changelog);
  if (unreleased) {
    return unreleased;
  }
  return cleanVer ? `TermPulse v${cleanVer}` : "TermPulse release";
}

/**
 * Builds combined bilingual Markdown release notes (`## 简体中文` + `---` + `## English`)
 * so GitHub Releases, older clients, and locale-aware TermPulse clients all render cleanly.
 *
 * @param {{ enChangelog?: string; zhChangelog?: string; version: string }} params
 * @returns {string}
 */
export function extractBilingualReleaseNotes({ enChangelog = "", zhChangelog = "", version }) {
  const cleanVer = String(version || "").trim().replace(/^v/i, "");

  let enNotes = findVersionBody(enChangelog, cleanVer);
  let zhNotes = findVersionBody(zhChangelog, cleanVer);

  if (!enNotes && !zhNotes) {
    enNotes = findUnreleasedBody(enChangelog);
    zhNotes = findUnreleasedBody(zhChangelog);
  }

  if (zhNotes && enNotes) {
    return `## 简体中文\n\n${zhNotes}\n\n---\n\n## English\n\n${enNotes}`;
  }
  if (zhNotes) {
    return zhNotes;
  }
  if (enNotes) {
    return enNotes;
  }
  return cleanVer ? `TermPulse v${cleanVer}` : "TermPulse release";
}

function main() {
  const args = process.argv.slice(2);
  let versionArg = "";
  let enChangelogPath = "CHANGELOG.md";
  let zhChangelogPath = "CHANGELOG_zh.md";
  let githubOutputName = "";

  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === "--version" && args[i + 1]) {
      versionArg = args[i + 1];
      i += 1;
    } else if (args[i] === "--changelog" && args[i + 1]) {
      enChangelogPath = args[i + 1];
      i += 1;
    } else if (args[i] === "--zh-changelog" && args[i + 1]) {
      zhChangelogPath = args[i + 1];
      i += 1;
    } else if (args[i] === "--github-output" && args[i + 1]) {
      githubOutputName = args[i + 1];
      i += 1;
    }
  }

  const version =
    versionArg ||
    JSON.parse(readFileSync(resolve("package.json"), "utf8")).version ||
    "";
  const resolvedEn = resolve(enChangelogPath);
  const resolvedZh = resolve(zhChangelogPath);
  const enChangelog = existsSync(resolvedEn) ? readFileSync(resolvedEn, "utf8") : "";
  const zhChangelog = existsSync(resolvedZh) ? readFileSync(resolvedZh, "utf8") : "";
  const notes = extractBilingualReleaseNotes({ enChangelog, zhChangelog, version });

  if (githubOutputName) {
    const outputFile = process.env.GITHUB_OUTPUT;
    if (!outputFile) {
      throw new Error("GITHUB_OUTPUT environment variable is not set");
    }
    const delim = `EOF_RELEASE_NOTES_${randomBytes(8).toString("hex")}`;
    appendFileSync(outputFile, `${githubOutputName}<<${delim}\n${notes}\n${delim}\n`, "utf8");
    console.log(
      `Extracted bilingual release notes for v${String(version).replace(/^v/i, "")} (${notes.split("\n").length} lines).`,
    );
  } else {
    process.stdout.write(`${notes}\n`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main();
}
