import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "@/i18n";
import { getPortForwardErrorHint, parseProxyConfig } from "./forwards";

describe("parseProxyConfig", () => {
  it("parses valid SOCKS5 and HTTP proxy JSON", () => {
    expect(
      parseProxyConfig(
        JSON.stringify({
          kind: "socks5",
          host: " 127.0.0.1 ",
          port: 1080,
          username: " alice ",
          hasPassword: true,
        }),
      ),
    ).toEqual({
      kind: "socks5",
      host: "127.0.0.1",
      port: 1080,
      username: "alice",
      hasPassword: true,
    });

    expect(
      parseProxyConfig(
        JSON.stringify({
          kind: "http",
          host: "proxy.corp.local",
          port: 8080,
        }),
      ),
    ).toEqual({
      kind: "http",
      host: "proxy.corp.local",
      port: 8080,
      username: null,
      hasPassword: false,
    });
  });

  it("rejects empty, malformed, unsupported kind, or out-of-range ports", () => {
    expect(parseProxyConfig(null)).toBeNull();
    expect(parseProxyConfig("")).toBeNull();
    expect(parseProxyConfig("{bad json")).toBeNull();
    expect(parseProxyConfig(JSON.stringify({ kind: "ftp", host: "127.0.0.1", port: 21 }))).toBeNull();
    expect(parseProxyConfig(JSON.stringify({ kind: "socks5", host: "  ", port: 1080 }))).toBeNull();
    expect(parseProxyConfig(JSON.stringify({ kind: "socks5", host: "127.0.0.1", port: 0 }))).toBeNull();
    expect(parseProxyConfig(JSON.stringify({ kind: "http", host: "127.0.0.1", port: 70000 }))).toBeNull();
  });
});

describe("getPortForwardErrorHint", () => {
  beforeEach(() => {
    setLocalePreference("en");
  });

  afterEach(() => {
    setLocalePreference("system");
  });

  it("explains remote port forward rejection and suggests -L", () => {
    const hint = getPortForwardErrorHint(
      "[CHANNEL_FAILED] channel error: remote server rejected port forward 127.0.0.1:3004: The request was rejected by the other party",
      "remote",
    );
    expect(hint).toContain("Local Forwarding (-L)");
    expect(hint).toContain("AllowTcpForwarding");

    setLocalePreference("zh-CN");
    const zhHint = getPortForwardErrorHint(
      "[CHANNEL_FAILED] channel error: remote server rejected port forward 127.0.0.1:3004: The request was rejected by the other party",
      "remote",
    );
    expect(zhHint).toContain("本地转发 (-L)");
  });

  it("explains local bind conflict", () => {
    const hint = getPortForwardErrorHint(
      "[CONNECTION_FAILED] failed to bind local port 127.0.0.1:9999: address in use",
      "local",
    );
    expect(hint).toContain("already in use");
  });

  it("explains administratively prohibited direct-tcpip errors", () => {
    const enumHint = getPortForwardErrorHint(
      "direct-tcpip 127.0.0.1:3004 failed: AdministrativelyProhibited",
      "local",
    );
    expect(enumHint).toContain("PermitOpen");

    const spacedHint = getPortForwardErrorHint(
      "direct-tcpip localhost:3004 failed: administratively prohibited",
      "local",
    );
    expect(spacedHint).toContain("PermitOpen");
  });

  it("explains ConnectFailed target errors", () => {
    const hint = getPortForwardErrorHint(
      "direct-tcpip 127.0.0.1:3004 failed: ConnectFailed",
      "local",
    );
    expect(hint).toContain("could not connect to the target address and port");
  });

  it("returns null for unrecognized errors", () => {
    expect(getPortForwardErrorHint("some unknown error")).toBeNull();
  });
});
