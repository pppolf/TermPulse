import { describe, expect, it } from "vitest";
import type { HostConfig } from "@/types/host";
import {
  buildHostCredentialUpdatePayload,
  computeAutoReconnectDelayMs,
  isRetryableReconnectErrorCode,
  shouldScheduleAutoReconnect,
} from "./useSessionManager";

describe("useSessionManager buildHostCredentialUpdatePayload", () => {
  it("preserves proxyJson, jumpHostId, host enhancements, tags, and metadata when binding a remembered credential", () => {
    const proxyJson = JSON.stringify({
      kind: "socks5",
      host: "127.0.0.1",
      port: 1080,
      username: "proxy-user",
      hasPassword: true,
    });
    const host: HostConfig = {
      id: "host-prod-1",
      groupId: "grp-prod",
      name: "prod-web-01",
      hostname: "10.20.30.40",
      port: 2222,
      username: "deploy",
      credentialId: null,
      jumpHostId: "host-bastion",
      proxyJson,
      keepaliveSec: 45,
      historyEnabled: true,
      tags: ["prod", "web"],
      notes: "via corporate socks5",
      startupCommand: "cd /opt/web && ls",
      envColor: "prod",
      autoReconnect: true,
      createdAt: 1000,
      updatedAt: 2000,
    };

    const payload = buildHostCredentialUpdatePayload(host, "cred-new-1");

    expect(payload).toEqual({
      id: "host-prod-1",
      groupId: "grp-prod",
      name: "prod-web-01",
      hostname: "10.20.30.40",
      port: 2222,
      username: "deploy",
      credentialId: "cred-new-1",
      jumpHostId: "host-bastion",
      proxyJson,
      keepaliveSec: 45,
      historyEnabled: true,
      tags: ["prod", "web"],
      notes: "via corporate socks5",
      startupCommand: "cd /opt/web && ls",
      envColor: "prod",
      autoReconnect: true,
    });
    // Clones tags array so caller mutations do not alias original host record
    expect(payload.tags).not.toBe(host.tags);
  });
});

describe("useSessionManager auto-reconnect policy", () => {
  it("uses exponential backoff 2s -> 4s -> 8s and stops after max attempts", () => {
    expect(computeAutoReconnectDelayMs(0)).toBe(2000);
    expect(computeAutoReconnectDelayMs(1)).toBe(4000);
    expect(computeAutoReconnectDelayMs(2)).toBe(8000);
    expect(computeAutoReconnectDelayMs(3)).toBeNull();
    expect(computeAutoReconnectDelayMs(-1)).toBeNull();
  });

  it("schedules only on unexpected disconnect when enabled and under limit", () => {
    expect(
      shouldScheduleAutoReconnect({
        autoReconnect: true,
        manualDisconnect: false,
        exitStatus: null,
        attemptsSoFar: 0,
      }),
    ).toBe(true);
    expect(
      shouldScheduleAutoReconnect({
        autoReconnect: true,
        manualDisconnect: false,
        exitStatus: 255,
        attemptsSoFar: 2,
      }),
    ).toBe(true);
    // Clean user shell exit (exit / Ctrl+D) should not reconnect
    expect(
      shouldScheduleAutoReconnect({
        autoReconnect: true,
        manualDisconnect: false,
        exitStatus: 0,
        attemptsSoFar: 0,
      }),
    ).toBe(false);
    // User-initiated close/reconnect should not auto-reconnect
    expect(
      shouldScheduleAutoReconnect({
        autoReconnect: true,
        manualDisconnect: true,
        exitStatus: null,
        attemptsSoFar: 0,
      }),
    ).toBe(false);
    // Disabled or exhausted
    expect(
      shouldScheduleAutoReconnect({
        autoReconnect: false,
        manualDisconnect: false,
        exitStatus: null,
        attemptsSoFar: 0,
      }),
    ).toBe(false);
    expect(
      shouldScheduleAutoReconnect({
        autoReconnect: true,
        manualDisconnect: false,
        exitStatus: null,
        attemptsSoFar: 3,
      }),
    ).toBe(false);
  });

  it("treats auth/vault/hostkey failures as non-retryable and transport failures as retryable", () => {
    expect(isRetryableReconnectErrorCode("AUTH_FAILED")).toBe(false);
    expect(isRetryableReconnectErrorCode("KEY_DECODE_FAILED")).toBe(false);
    expect(isRetryableReconnectErrorCode("VAULT_LOCKED")).toBe(false);
    expect(isRetryableReconnectErrorCode("HOST_KEY_CHANGED")).toBe(false);
    expect(isRetryableReconnectErrorCode("HOST_KEY_REJECTED")).toBe(false);
    expect(isRetryableReconnectErrorCode("CONNECTION_FAILED")).toBe(true);
    expect(isRetryableReconnectErrorCode("TIMEOUT")).toBe(true);
    expect(isRetryableReconnectErrorCode(undefined)).toBe(true);
  });
});
