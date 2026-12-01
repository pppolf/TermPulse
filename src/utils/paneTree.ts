export type SplitDirection = "horizontal" | "vertical";
export type FocusDirection = "left" | "right" | "up" | "down";

export type PaneNode =
  | {
      kind: "leaf";
      id: string;
      tabId: string;
    }
  | {
      kind: "split";
      id: string;
      direction: SplitDirection;
      ratio: number;
      first: PaneNode;
      second: PaneNode;
    };

export interface PaneBounds {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface PaneRect extends PaneBounds {
  tabId: string;
}

export interface SplitterBar {
  splitId: string;
  direction: SplitDirection;
  ratio: number;
  containerLeft: number;
  containerTop: number;
  containerWidth: number;
  containerHeight: number;
  /** Position of the divider line in workspace percentage coordinates (0..100). */
  left: number;
  top: number;
  width: number;
  height: number;
}

export const MIN_SPLIT_RATIO = 0.15;
export const MAX_SPLIT_RATIO = 0.85;

let paneNodeCounter = 0;

function nextNodeId(prefix: string): string {
  paneNodeCounter += 1;
  return `${prefix}-${paneNodeCounter}`;
}

export function clampSplitRatio(ratio: number): number {
  if (!Number.isFinite(ratio)) {
    return 0.5;
  }
  return Math.min(MAX_SPLIT_RATIO, Math.max(MIN_SPLIT_RATIO, ratio));
}

export function createLeaf(tabId: string): PaneNode {
  return {
    kind: "leaf",
    id: nextNodeId("leaf"),
    tabId,
  };
}

export function collectLeafTabIds(node: PaneNode): string[] {
  if (node.kind === "leaf") {
    return [node.tabId];
  }
  return [...collectLeafTabIds(node.first), ...collectLeafTabIds(node.second)];
}

export function containsLeaf(node: PaneNode, tabId: string): boolean {
  if (node.kind === "leaf") {
    return node.tabId === tabId;
  }
  return containsLeaf(node.first, tabId) || containsLeaf(node.second, tabId);
}

export function splitLeaf(
  root: PaneNode,
  targetTabId: string,
  newTabId: string,
  direction: SplitDirection,
  ratio = 0.5,
): PaneNode {
  if (root.kind === "leaf") {
    if (root.tabId !== targetTabId) {
      return root;
    }
    return {
      kind: "split",
      id: nextNodeId("split"),
      direction,
      ratio: clampSplitRatio(ratio),
      first: root,
      second: createLeaf(newTabId),
    };
  }

  const nextFirst = splitLeaf(root.first, targetTabId, newTabId, direction, ratio);
  if (nextFirst !== root.first) {
    return { ...root, first: nextFirst };
  }
  const nextSecond = splitLeaf(root.second, targetTabId, newTabId, direction, ratio);
  if (nextSecond !== root.second) {
    return { ...root, second: nextSecond };
  }
  return root;
}

export function removeLeaf(root: PaneNode, targetTabId: string): PaneNode | null {
  if (root.kind === "leaf") {
    return root.tabId === targetTabId ? null : root;
  }

  if (root.first.kind === "leaf" && root.first.tabId === targetTabId) {
    return root.second;
  }
  if (root.second.kind === "leaf" && root.second.tabId === targetTabId) {
    return root.first;
  }

  const nextFirst = removeLeaf(root.first, targetTabId);
  if (nextFirst === null) {
    return root.second;
  }
  if (nextFirst !== root.first) {
    return { ...root, first: nextFirst };
  }

  const nextSecond = removeLeaf(root.second, targetTabId);
  if (nextSecond === null) {
    return root.first;
  }
  if (nextSecond !== root.second) {
    return { ...root, second: nextSecond };
  }

  return root;
}

export function updateSplitRatio(
  root: PaneNode,
  splitId: string,
  ratio: number,
): PaneNode {
  if (root.kind === "leaf") {
    return root;
  }
  if (root.id === splitId) {
    return { ...root, ratio: clampSplitRatio(ratio) };
  }
  const nextFirst = updateSplitRatio(root.first, splitId, ratio);
  if (nextFirst !== root.first) {
    return { ...root, first: nextFirst };
  }
  const nextSecond = updateSplitRatio(root.second, splitId, ratio);
  if (nextSecond !== root.second) {
    return { ...root, second: nextSecond };
  }
  return root;
}

export function computePaneRects(
  root: PaneNode,
  bounds: PaneBounds = { left: 0, top: 0, width: 100, height: 100 },
): PaneRect[] {
  if (root.kind === "leaf") {
    return [{ tabId: root.tabId, ...bounds }];
  }

  const r = clampSplitRatio(root.ratio);
  if (root.direction === "horizontal") {
    const w1 = bounds.width * r;
    const w2 = bounds.width - w1;
    return [
      ...computePaneRects(root.first, {
        left: bounds.left,
        top: bounds.top,
        width: w1,
        height: bounds.height,
      }),
      ...computePaneRects(root.second, {
        left: bounds.left + w1,
        top: bounds.top,
        width: w2,
        height: bounds.height,
      }),
    ];
  }

  const h1 = bounds.height * r;
  const h2 = bounds.height - h1;
  return [
    ...computePaneRects(root.first, {
      left: bounds.left,
      top: bounds.top,
      width: bounds.width,
      height: h1,
    }),
    ...computePaneRects(root.second, {
      left: bounds.left,
      top: bounds.top + h1,
      width: bounds.width,
      height: h2,
    }),
  ];
}

export function computeSplitters(
  root: PaneNode,
  bounds: PaneBounds = { left: 0, top: 0, width: 100, height: 100 },
): SplitterBar[] {
  if (root.kind === "leaf") {
    return [];
  }

  const r = clampSplitRatio(root.ratio);
  if (root.direction === "horizontal") {
    const w1 = bounds.width * r;
    const w2 = bounds.width - w1;
    const bar: SplitterBar = {
      splitId: root.id,
      direction: "horizontal",
      ratio: r,
      containerLeft: bounds.left,
      containerTop: bounds.top,
      containerWidth: bounds.width,
      containerHeight: bounds.height,
      left: bounds.left + w1,
      top: bounds.top,
      width: 0,
      height: bounds.height,
    };
    return [
      bar,
      ...computeSplitters(root.first, {
        left: bounds.left,
        top: bounds.top,
        width: w1,
        height: bounds.height,
      }),
      ...computeSplitters(root.second, {
        left: bounds.left + w1,
        top: bounds.top,
        width: w2,
        height: bounds.height,
      }),
    ];
  }

  const h1 = bounds.height * r;
  const h2 = bounds.height - h1;
  const bar: SplitterBar = {
    splitId: root.id,
    direction: "vertical",
    ratio: r,
    containerLeft: bounds.left,
    containerTop: bounds.top,
    containerWidth: bounds.width,
    containerHeight: bounds.height,
    left: bounds.left,
    top: bounds.top + h1,
    width: bounds.width,
    height: 0,
  };
  return [
    bar,
    ...computeSplitters(root.first, {
      left: bounds.left,
      top: bounds.top,
      width: bounds.width,
      height: h1,
    }),
    ...computeSplitters(root.second, {
      left: bounds.left,
      top: bounds.top + h1,
      width: bounds.width,
      height: h2,
    }),
  ];
}

export function findAdjacentPane(
  rects: PaneRect[],
  currentTabId: string,
  dir: FocusDirection,
): string | null {
  const cur = rects.find((r) => r.tabId === currentTabId);
  if (!cur) {
    return null;
  }

  const curCx = cur.left + cur.width / 2;
  const curCy = cur.top + cur.height / 2;
  const curRight = cur.left + cur.width;
  const curBottom = cur.top + cur.height;
  const eps = 0.5;

  let bestId: string | null = null;
  let bestScore = Number.POSITIVE_INFINITY;

  for (const cand of rects) {
    if (cand.tabId === currentTabId) {
      continue;
    }
    const candRight = cand.left + cand.width;
    const candBottom = cand.top + cand.height;
    const candCx = cand.left + cand.width / 2;
    const candCy = cand.top + cand.height / 2;

    if (dir === "right" && cand.left >= curRight - eps) {
      const overlap = Math.min(curBottom, candBottom) - Math.max(cur.top, cand.top);
      if (overlap > 0.1) {
        const score = (cand.left - curRight) * 10 + Math.abs(candCy - curCy);
        if (score < bestScore) {
          bestScore = score;
          bestId = cand.tabId;
        }
      }
    } else if (dir === "left" && candRight <= cur.left + eps) {
      const overlap = Math.min(curBottom, candBottom) - Math.max(cur.top, cand.top);
      if (overlap > 0.1) {
        const score = (cur.left - candRight) * 10 + Math.abs(candCy - curCy);
        if (score < bestScore) {
          bestScore = score;
          bestId = cand.tabId;
        }
      }
    } else if (dir === "down" && cand.top >= curBottom - eps) {
      const overlap = Math.min(curRight, candRight) - Math.max(cur.left, cand.left);
      if (overlap > 0.1) {
        const score = (cand.top - curBottom) * 10 + Math.abs(candCx - curCx);
        if (score < bestScore) {
          bestScore = score;
          bestId = cand.tabId;
        }
      }
    } else if (dir === "up" && candBottom <= cur.top + eps) {
      const overlap = Math.min(curRight, candRight) - Math.max(cur.left, cand.left);
      if (overlap > 0.1) {
        const score = (cur.top - candBottom) * 10 + Math.abs(candCx - curCx);
        if (score < bestScore) {
          bestScore = score;
          bestId = cand.tabId;
        }
      }
    }
  }

  return bestId;
}
