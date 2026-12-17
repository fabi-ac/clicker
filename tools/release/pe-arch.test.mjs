import assert from "node:assert/strict";
import { test } from "node:test";
import { peMachine } from "./pe-arch.mjs";

/** Kleinste Datei, die wie eine PE-Datei aussieht: DOS-Kopf, Zeiger bei 0x3c, Signatur, Maschinentyp. */
function fakePe(machine, offset = 0x80) {
  const buffer = Buffer.alloc(offset + 24);
  buffer.write("MZ", 0, "latin1");
  buffer.writeUInt32LE(offset, 0x3c);
  buffer.write("PE\0\0", offset, "latin1");
  buffer.writeUInt16LE(machine, offset + 4);
  return buffer;
}

test("erkennt x64, x86 und arm64", () => {
  assert.equal(peMachine(fakePe(0x8664)), "x64");
  assert.equal(peMachine(fakePe(0x014c)), "x86");
  assert.equal(peMachine(fakePe(0xaa64)), "arm64");
});

test("unbekannter Maschinentyp und kaputte Dateien ergeben null", () => {
  assert.equal(peMachine(fakePe(0x1234)), null);
  assert.equal(peMachine(Buffer.from("kein Programm")), null);
  assert.equal(peMachine(Buffer.alloc(0)), null);
  const badPointer = fakePe(0x8664);
  badPointer.writeUInt32LE(0xfffffff0, 0x3c);
  assert.equal(peMachine(badPointer), null);
  const noSignature = fakePe(0x8664);
  noSignature.write("XX", 0x80, "latin1");
  assert.equal(peMachine(noSignature), null);
});
