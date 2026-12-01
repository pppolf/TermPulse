import { describe, expect, it } from "vitest";
import {
  collectLeafTabIds,
  computePaneRects,
  computeSplitters,
  createLeaf,
  findAdjacentPane,
  removeLeaf,
  splitLeaf,
  updateSplitRatio,
} from "./paneTree";

describe("binary split pane tree engine", () => {
  it("splits leaves, computes nested percentage rects & splitters, and clamps ratio", () => {
    let root = createLeaf("A");
    root = splitLeaf(root, "A", "B", "horizontal", 0.4);
    root = splitLeaf(root, "B", "C", "vertical", 0.5);

    expect(collectLeafTabIds(root)).toEqual(["A", "B", "C"]);

    const rects = computePaneRects(root);
    expect(rects).toEqual([
      { tabId: "A", left: 0, top: 0, width: 40, height: 100 },
      { tabId: "B", left: 40, top: 0, width: 60, height: 50 },
      { tabId: "C", left: 40, top: 50, width: 60, height: 50 },
    ]);

    const splitters = computeSplitters(root);
    expect(splitters).toHaveLength(2);
    expect(splitters[0]).toMatchObject({
      direction: "horizontal",
      left: 40,
      top: 0,
      height: 100,
    });
    expect(splitters[1]).toMatchObject({
      direction: "vertical",
      left: 40,
      top: 50,
      width: 60,
    });

    // Clamps out-of-range ratios safely
    const clamped = updateSplitRatio(root, splitters[0].splitId, 0.99);
    expect(computePaneRects(clamped)[0].width).toBeCloseTo(85);
  });

  it("navigates geometrically adjacent panes across nested splits", () => {
    let root = createLeaf("A");
    root = splitLeaf(root, "A", "B", "horizontal", 0.5);
    root = splitLeaf(root, "B", "C", "vertical", 0.5);
    const rects = computePaneRects(root);

    expect(findAdjacentPane(rects, "A", "right")).toBe("B");
    expect(findAdjacentPane(rects, "B", "down")).toBe("C");
    expect(findAdjacentPane(rects, "C", "up")).toBe("B");
    expect(findAdjacentPane(rects, "C", "left")).toBe("A");
    expect(findAdjacentPane(rects, "A", "left")).toBeNull();
  });

  it("collapses parent split cleanly on removeLeaf and returns null for last leaf", () => {
    let root = createLeaf("A");
    root = splitLeaf(root, "A", "B", "horizontal", 0.5);
    root = splitLeaf(root, "B", "C", "vertical", 0.5);

    const afterRemoveB = removeLeaf(root, "B");
    expect(afterRemoveB).not.toBeNull();
    expect(collectLeafTabIds(afterRemoveB!)).toEqual(["A", "C"]);
    expect(computePaneRects(afterRemoveB!)).toEqual([
      { tabId: "A", left: 0, top: 0, width: 50, height: 100 },
      { tabId: "C", left: 50, top: 0, width: 50, height: 100 },
    ]);

    const afterRemoveA = removeLeaf(afterRemoveB!, "A");
    expect(afterRemoveA?.kind).toBe("leaf");
    expect(removeLeaf(afterRemoveA!, "C")).toBeNull();
  });
});
