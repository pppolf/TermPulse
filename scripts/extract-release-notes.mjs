import { randomBytes } from "node:crypto";
import { appendFileSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

function escapeRegExp(str) {
  return str.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * Extracts the Markdown body for `version` (e.g. "1.3.2") from a Keep-a-Changelog
 * style CHANGELOG.md. Falls back to the `[Unreleased]` section if non-empty, and
 * finally to a minimal single-line summary so release CI never emits empty notes.
 *
 * @param {string} changelog
 * @param {string} version
 * @returns {string}
 */
export function extractReleaseNotes(changelog, version) {
  const cleanVer = String(version || "").trim().replace(/^v/i, "");
  const lines = String(changelog || "").replace(/\r\n?/g, "\n").split("\n");

  const findSectionBody = (headingPattern) => {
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
  };

  if (cleanVer) {
    const verPattern = new RegExp(
      `^##\\s+\\[?v?${escapeRegExp(cleanVer)}\\]?(?:\\s+-\\s+.*|\\s*)$`,
      "i",
    );
    const matched = findSectionBody(verPattern);
    if (matched) {
      return matched;
    }
  }

  const unreleased = findSectionBody(/^##\s+\[?Unreleased\]?\s*$/i);
  if (unreleased) {
    return unreleased;
  }

  return cleanVer ? `TermPulse v${cleanVer}` : "TermPulse release";
}

function main() {
  const args = process.argv.slice(2);
  let versionArg = "";
  let changelogPath = "CHANGELOG.md";
  let githubOutputName = "";

  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === "--version" && args[i + 1]) {
      versionArg = args[i + 1];
      i += 1;
    } else if (args[i] === "--changelog" && args[i + 1]) {
      changelogPath = args[i + 1];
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
  const changelog = readFileSync(resolve(changelogPath), "utf8");
  const notes = extractReleaseNotes(changelog, version);

  if (githubOutputName) {
    const outputFile = process.env.GITHUB_OUTPUT;
    if (!outputFile) {
      throw new Error("GITHUB_OUTPUT environment variable is not set");
    }
    const delim = `EOF_RELEASE_NOTES_${randomBytes(8).toString("hex")}`;
    appendFileSync(outputFile, `${githubOutputName}<<${delim}\n${notes}\n${delim}\n`, "utf8");
    console.log(
      `Extracted release notes for v${String(version).replace(/^v/i, "")} (${notes.split("\n").length} lines).`,
    );
  } else {
    process.stdout.write(`${notes}\n`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main();
}
