import { describe, expect, it } from "vitest";
import {
  isSafeLocalEntryName,
  joinSafeLocalDownloadPath,
  sanitizeSuggestedFileName,
} from "./sftpPath";

describe("sftpPath traversal guards", () => {
  it("rejects traversal, separators, drive prefixes, and reserved device names", () => {
    const unsafeNames = [
      "",
      ".",
      "..",
      "../evil.bat",
      "..\\..\\AppData\\Roaming\\Startup\\tp.bat",
      "sub/file.txt",
      "sub\\file.txt",
      "/etc/passwd",
      "C:/Windows/Temp/x.txt",
      "C:\\Windows\\Temp\\x.txt",
      "C:evil.txt",
      "CON",
      "nul.txt",
      "bad\0name",
      "bad\nname",
    ];
    for (const bad of unsafeNames) {
      expect(isSafeLocalEntryName(bad), `should reject ${JSON.stringify(bad)}`).toBe(false);
      expect(joinSafeLocalDownloadPath("/tmp/dl", bad)).toBeNull();
    }
  });

  it("allows normal filenames and dotfiles inside target directory", () => {
    expect(isSafeLocalEntryName("report.pdf")).toBe(true);
    expect(isSafeLocalEntryName(".gitignore")).toBe(true);
    expect(joinSafeLocalDownloadPath("C:\\Users\\demo\\Downloads\\", "app.log")).toBe(
      "C:\\Users\\demo\\Downloads/app.log",
    );
  });

  it("sanitizes unsafe names for save dialogs", () => {
    expect(sanitizeSuggestedFileName("..")).toBe("download.bin");
    expect(sanitizeSuggestedFileName("CON")).toBe("download.bin");
    expect(sanitizeSuggestedFileName("../../evil.sh")).toBe(".._.._evil.sh");
    expect(sanitizeSuggestedFileName("archive.tar.gz")).toBe("archive.tar.gz");
  });
});
