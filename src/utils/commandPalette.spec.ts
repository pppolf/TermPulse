import { describe, expect, it, vi } from "vitest";
import { filterPaletteItems, type PaletteItem } from "./commandPalette";

function makeItem(overrides: Partial<PaletteItem> & Pick<PaletteItem, "id" | "category" | "title">): PaletteItem {
  return {
    run: vi.fn(),
    ...overrides,
  };
}

describe("commandPalette filterPaletteItems", () => {
  const items: PaletteItem[] = [
    makeItem({
      id: "act-settings",
      category: "action",
      title: "打开终端与补全设置",
      keywords: ["settings", "theme"],
    }),
    makeItem({
      id: "host-prod",
      category: "host",
      title: "prod-api-01",
      subtitle: "ops@10.0.1.20:22",
      keywords: ["production", "nginx"],
    }),
    makeItem({
      id: "sess-1",
      category: "session",
      title: "dev-01",
      subtitle: "root@127.0.0.1:2221",
    }),
    makeItem({
      id: "snip-1",
      category: "snippet",
      title: "查看 Nginx 错误日志",
      subtitle: "tail -f /var/log/nginx/error.log",
    }),
  ];

  it("orders empty query by category priority (session > host > snippet > action)", () => {
    expect(filterPaletteItems(items, "").map((i) => i.id)).toEqual([
      "sess-1",
      "host-prod",
      "snip-1",
      "act-settings",
    ]);
  });

  it("matches across title, subtitle, and keywords with multi-term queries", () => {
    expect(filterPaletteItems(items, "prod 10.0").map((i) => i.id)).toEqual(["host-prod"]);
    expect(filterPaletteItems(items, "nginx").map((i) => i.id)).toEqual([
      "snip-1",
      "host-prod",
    ]);
    expect(filterPaletteItems(items, "settings").map((i) => i.id)).toEqual(["act-settings"]);
  });

  it("supports fuzzy subsequence matching and returns empty when a term does not match", () => {
    expect(filterPaletteItems(items, "pa01").map((i) => i.id)).toEqual(["host-prod"]);
    expect(filterPaletteItems(items, "prod nonexistent")).toEqual([]);
  });
});
