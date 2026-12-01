import { parseOsc7Cwd } from "./prototypeRules";

export { parseOsc7Cwd };

/**
 * Expands a leading `~` against `homeDir` and normalizes trailing slashes.
 * Returns `null` if the string is not a valid POSIX absolute or `~`-prefixed path.
 */
export function resolveDetectedPath(
  rawPath: string,
  homeDir?: string | null,
): string | null {
  const trimmed = rawPath.trim();
  if (!trimmed) {
    return null;
  }

  let resolved: string;
  if (trimmed === "~") {
    if (!homeDir || !homeDir.startsWith("/")) {
      return null;
    }
    resolved = homeDir;
  } else if (trimmed.startsWith("~/")) {
    if (!homeDir || !homeDir.startsWith("/")) {
      return null;
    }
    const base = homeDir === "/" ? "" : homeDir.replace(/\/+$/, "");
    resolved = `${base}${trimmed.slice(1)}`;
  } else if (trimmed.startsWith("/")) {
    resolved = trimmed;
  } else {
    return null;
  }

  // Reject URLs or obvious non-path text containing control characters or quotes
  if (/[\r\n\x00-\x1f]/.test(resolved) || resolved.startsWith("//")) {
    return null;
  }

  if (resolved.length > 1) {
    resolved = resolved.replace(/\/+$/, "");
  }
  return resolved || "/";
}

/**
 * Tier 2: Extracts CWD from standard Linux/macOS OSC 0 / OSC 2 terminal window titles,
 * such as Ubuntu/Debian/CentOS default `PS1` titles:
 *   - `root@prod-ubuntu: /opt/myapp`
 *   - `testuser@dev-01:~/projects`
 *   - `(venv) ubuntu@host: /var/log/nginx`
 */
export function parseTitleCwd(
  title: string,
  homeDir?: string | null,
): string | null {
  const trimmed = title.trim();
  if (!trimmed) {
    return null;
  }

  // Pattern 1: `[optional (env) ]user@host: <path>` or `user@host:<path>`
  const userHostMatch =
    /^(?:\([^)]+\)\s+)?[A-Za-z0-9._-]+@[A-Za-z0-9._-]+:\s*(.+)$/.exec(trimmed);
  if (userHostMatch) {
    return resolveDetectedPath(userHostMatch[1], homeDir);
  }

  // Pattern 2: Bare absolute or `~` path title (e.g. zsh / fish `%~`)
  if (trimmed === "~" || trimmed.startsWith("~/") || trimmed.startsWith("/")) {
    return resolveDetectedPath(trimmed, homeDir);
  }

  return null;
}

/**
 * Tier 3: Extracts CWD from standard interactive Bash/Zsh/CentOS prompt lines rendered in xterm,
 * e.g.:
 *   - `root@prod-ubuntu:/opt/myapp# ls`
 *   - `testuser@dev-01:~/src$ `
 *   - `[root@centos /var/www/html]# `
 *   - `(base) ubuntu@gpu-01:/workspace/train$ `
 */
export function parsePromptLineCwd(
  line: string,
  homeDir?: string | null,
): string | null {
  const trimmedStart = line.trimStart();
  if (!trimmedStart) {
    return null;
  }

  // Standard Debian/Ubuntu prompt: `[optional (env) ]user@host:<path>[$#%]`
  const colonPrompt =
    /^(?:\([^)]+\)\s+)?[A-Za-z0-9._-]+@[A-Za-z0-9._-]+:(~(?:\/[^$#%\r\n]*)?|\/[^$#%\r\n]*)[$#%](?:\s|$)/.exec(
      trimmedStart,
    );
  if (colonPrompt) {
    return resolveDetectedPath(colonPrompt[1], homeDir);
  }

  // Standard RHEL/CentOS/Rocky bracket prompt: `[user@host <path>][$#%]`
  const bracketPrompt =
    /^(?:\([^)]+\)\s+)?\[[A-Za-z0-9._-]+@[A-Za-z0-9._-]+\s+(~(?:\/[^\]\r\n]*)?|\/[^\]\r\n]*)\][$#%](?:\s|$)/.exec(
      trimmedStart,
    );
  if (bracketPrompt) {
    return resolveDetectedPath(bracketPrompt[1], homeDir);
  }

  return null;
}
