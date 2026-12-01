import { describe, expect, it } from "vitest";
import { shouldPollServerTelemetry } from "./telemetryPolling";

describe("shouldPollServerTelemetry", () => {
  const base = {
    sessionId: "sess-1",
    sessionState: "connected",
    sidebarVisible: true,
    sidebarMode: "monitor" as const,
    documentVisible: true,
    paused: false,
  };

  it("allows polling only when connected, visible in monitor mode, foregrounded, and unpaused", () => {
    expect(shouldPollServerTelemetry(base)).toBe(true);
  });

  it("stops polling when sidebar is collapsed or on another mobile view", () => {
    expect(shouldPollServerTelemetry({ ...base, sidebarVisible: false })).toBe(false);
  });

  it("stops polling when viewing the hosts list instead of monitor", () => {
    expect(shouldPollServerTelemetry({ ...base, sidebarMode: "hosts" })).toBe(false);
  });

  it("stops polling when app/window is backgrounded or screen is locked", () => {
    expect(shouldPollServerTelemetry({ ...base, documentVisible: false })).toBe(false);
  });

  it("stops polling when manually paused or disconnected", () => {
    expect(shouldPollServerTelemetry({ ...base, paused: true })).toBe(false);
    expect(shouldPollServerTelemetry({ ...base, sessionState: "disconnected" })).toBe(false);
    expect(shouldPollServerTelemetry({ ...base, sessionId: null })).toBe(false);
  });
});
