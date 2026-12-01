export type QuoteContext = "none" | "single" | "double";

const SAFE_UNQUOTED_RE = /^[A-Za-z0-9._/@:+-]+$/;

/**
 * Quotes a remote filesystem path for Bash/Zsh without producing double quotes
 * when the user has already opened a quote token.
 */
export function quoteShellPath(path: string, quoteContext: QuoteContext): string {
  if (quoteContext === "single") {
    return path.replace(/'/g, "'\\''");
  }
  if (quoteContext === "double") {
    return path.replace(/([\\"`$])/g, "\\$1");
  }
  if (path.length > 0 && SAFE_UNQUOTED_RE.test(path)) {
    return path;
  }
  return `'${path.replace(/'/g, "'\\''")}'`;
}
