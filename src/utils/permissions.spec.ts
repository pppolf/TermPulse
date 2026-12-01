import { describe, expect, it } from "vitest";
import {
  bitsToMode,
  formatOctalMode,
  formatSymbolicMode,
  modeToBits,
  parseOctalMode,
} from "./permissions";

describe("POSIX permission utilities", () => {
  it("converts octal modes to rwx bits and symbolic strings", () => {
    expect(formatOctalMode(0o100644)).toBe("644");
    expect(formatOctalMode(0o40755)).toBe("755");
    expect(formatOctalMode(0o4755)).toBe("4755");

    expect(formatSymbolicMode(0o644)).toBe("rw-r--r--");
    expect(formatSymbolicMode(0o755)).toBe("rwxr-xr-x");
    expect(formatSymbolicMode(0o600)).toBe("rw-------");

    const bits = modeToBits(0o750);
    expect(bits.ownerExec).toBe(true);
    expect(bits.groupWrite).toBe(false);
    expect(bits.otherRead).toBe(false);
    expect(bitsToMode(bits)).toBe(0o750);
  });

  it("parses valid 3-4 digit octal inputs and rejects invalid ones", () => {
    expect(parseOctalMode("644")).toBe(0o644);
    expect(parseOctalMode("0755")).toBe(0o755);
    expect(parseOctalMode("4755")).toBe(0o4755);
    expect(parseOctalMode("888")).toBeNull();
    expect(parseOctalMode("77")).toBeNull();
    expect(parseOctalMode("rwx")).toBeNull();
    expect(parseOctalMode("")).toBeNull();
  });
});
