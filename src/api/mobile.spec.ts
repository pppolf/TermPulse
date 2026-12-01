import { describe, expect, it } from "vitest";
import { extractUploadFileName, parseNativeKeyboardState } from "./mobile";

describe("native keyboard state parsing", () => {
  it("accepts the JSON string returned by the Android bridge", () => {
    expect(parseNativeKeyboardState('{"visible":true,"height":312}')).toEqual({
      visible: true,
      height: 312,
    });
  });

  it("accepts CustomEvent detail objects and clamps bad heights", () => {
    expect(parseNativeKeyboardState({ visible: false, height: -4 })).toEqual({
      visible: false,
      height: 0,
    });
  });

  it("rejects malformed payloads", () => {
    expect(parseNativeKeyboardState("not json")).toBeNull();
    expect(parseNativeKeyboardState({ height: 10 })).toBeNull();
    expect(parseNativeKeyboardState(null)).toBeNull();
  });
});

describe("mobile URI filename extraction", () => {
  it("extracts plain Windows and POSIX filenames cleanly", () => {
    expect(extractUploadFileName("C:\\Users\\demo\\nginx.conf")).toBe("nginx.conf");
    expect(extractUploadFileName("/home/dev/deploy script.sh")).toBe("deploy script.sh");
  });

  it("decodes Android SAF content:// URIs with raw: and primary: document IDs", () => {
    expect(
      extractUploadFileName(
        "content://com.android.providers.downloads.documents/document/raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2Fdocker-compose.yml",
      ),
    ).toBe("docker-compose.yml");
    expect(
      extractUploadFileName(
        "content://com.android.externalstorage.documents/document/primary%3ADocuments%2Fmy%20key.pem",
      ),
    ).toBe("my key.pem");
  });

  it("decodes iOS file:// URLs with spaces and query parameters", () => {
    expect(
      extractUploadFileName("file:///private/var/mobile/Containers/Shared/app%20config.json?foo=1"),
    ).toBe("app config.json");
  });

  it("falls back safely on empty or root paths", () => {
    expect(extractUploadFileName("")).toBe("upload");
    expect(extractUploadFileName("/")).toBe("upload");
  });
});
