export interface PosixModeBits {
  ownerRead: boolean;
  ownerWrite: boolean;
  ownerExec: boolean;
  groupRead: boolean;
  groupWrite: boolean;
  groupExec: boolean;
  otherRead: boolean;
  otherWrite: boolean;
  otherExec: boolean;
}

export function modeToBits(mode: number): PosixModeBits {
  const m = mode & 0o777;
  return {
    ownerRead: Boolean(m & 0o400),
    ownerWrite: Boolean(m & 0o200),
    ownerExec: Boolean(m & 0o100),
    groupRead: Boolean(m & 0o040),
    groupWrite: Boolean(m & 0o020),
    groupExec: Boolean(m & 0o010),
    otherRead: Boolean(m & 0o004),
    otherWrite: Boolean(m & 0o002),
    otherExec: Boolean(m & 0o001),
  };
}

export function bitsToMode(bits: PosixModeBits, specialBits = 0): number {
  let m = specialBits & 0o7000;
  if (bits.ownerRead) m |= 0o400;
  if (bits.ownerWrite) m |= 0o200;
  if (bits.ownerExec) m |= 0o100;
  if (bits.groupRead) m |= 0o040;
  if (bits.groupWrite) m |= 0o020;
  if (bits.groupExec) m |= 0o010;
  if (bits.otherRead) m |= 0o004;
  if (bits.otherWrite) m |= 0o002;
  if (bits.otherExec) m |= 0o001;
  return m;
}

export function formatOctalMode(mode: number): string {
  const masked = mode & 0o7777;
  const width = masked > 0o777 ? 4 : 3;
  return masked.toString(8).padStart(width, "0");
}

export function parseOctalMode(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^[0-7]{3,4}$/.test(trimmed)) {
    return null;
  }
  const value = Number.parseInt(trimmed, 8);
  if (Number.isNaN(value) || value < 0 || value > 0o7777) {
    return null;
  }
  return value;
}

export function formatSymbolicMode(mode: number): string {
  const b = modeToBits(mode);
  const seg = (r: boolean, w: boolean, x: boolean) =>
    `${r ? "r" : "-"}${w ? "w" : "-"}${x ? "x" : "-"}`;
  return (
    seg(b.ownerRead, b.ownerWrite, b.ownerExec) +
    seg(b.groupRead, b.groupWrite, b.groupExec) +
    seg(b.otherRead, b.otherWrite, b.otherExec)
  );
}
