// Liest den Maschinentyp aus dem Kopf einer Windows-Programmdatei (PE).
// Kommandozeile dazu: check-arch.mjs

const MACHINES = new Map([
  [0x8664, "x64"],
  [0x014c, "x86"],
  [0xaa64, "arm64"],
]);

export function peMachine(buffer) {
  if (buffer.length < 0x40 || buffer.toString("latin1", 0, 2) !== "MZ") {
    return null;
  }
  const offset = buffer.readUInt32LE(0x3c);
  if (offset + 6 > buffer.length || buffer.toString("latin1", offset, offset + 4) !== "PE\0\0") {
    return null;
  }
  return MACHINES.get(buffer.readUInt16LE(offset + 4)) ?? null;
}
