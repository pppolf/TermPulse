const WINDOWS_DRIVE_PREFIX_RE = /^[A-Za-z]:/;
const WINDOWS_RESERVED_DEVICE_RE = /^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\.|$)/i;
const CONTROL_CHAR_RE = /[\u0000-\u001F\u007F]/;

/**
 * Validates that a remote SFTP entry name is a single safe path segment
 * before joining it onto a user-selected local download directory.
 */
export function isSafeLocalEntryName(name: string): boolean {
  if (!name || name === "." || name === "..") {
    return false;
  }
  if (name.includes("/") || name.includes("\\") || CONTROL_CHAR_RE.test(name)) {
    return false;
  }
  if (WINDOWS_DRIVE_PREFIX_RE.test(name)) {
    return false;
  }
  if (WINDOWS_RESERVED_DEVICE_RE.test(name.trim())) {
    return false;
  }
  return true;
}

/**
 * Safely joins a validated remote entry name onto a local directory path.
 * Returns null if `entryName` attempts path traversal or uses unsafe characters.
 */
export function joinSafeLocalDownloadPath(
  localDir: string,
  entryName: string,
): string | null {
  if (!isSafeLocalEntryName(entryName)) {
    return null;
  }
  const cleanDir = localDir.replace(/[\\/]+$/, "");
  if (!cleanDir) {
    return null;
  }
  return `${cleanDir}/${entryName}`;
}

/**
 * Produces a safe suggested filename for native Save-As dialogs.
 */
export function sanitizeSuggestedFileName(rawName: string): string {
  const cleaned = rawName
    .replace(CONTROL_CHAR_RE, "")
    .replace(/[/\\:*?"<>|]/g, "_")
    .trim()
    .replace(/[. ]+$/, "");
  if (
    !cleaned ||
    cleaned === "." ||
    cleaned === ".." ||
    WINDOWS_RESERVED_DEVICE_RE.test(cleaned)
  ) {
    return "download.bin";
  }
  return cleaned;
}
