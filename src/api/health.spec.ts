import { describe, expect, it } from "vitest";
import { fetchHealthStatus, isTauriRuntime } from "./health";

describe("health api", () => {
  it("detects non-tauri node environment safely", () => {
    expect(isTauriRuntime()).toBe(false);
  });

  it("returns fallback health status outside tauri runtime", async () => {
    const res = await fetchHealthStatus();
    expect(res.appName).toBe("TermPulse");
    expect(res.status).toBe("ok");
  });
});
