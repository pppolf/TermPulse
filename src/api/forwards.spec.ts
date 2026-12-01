import { describe, expect, it } from "vitest";
import { parseProxyConfig } from "./forwards";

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
