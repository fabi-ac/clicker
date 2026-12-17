import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));

function fakePe(machine) {
  const buffer = Buffer.alloc(0x80 + 24);
  buffer.write("MZ", 0, "latin1");
  buffer.writeUInt32LE(0x80, 0x3c);
  buffer.write("PE\0\0", 0x80, "latin1");
  buffer.writeUInt16LE(machine, 0x80 + 4);
  return buffer;
}

function run(script, ...args) {
  return spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
}

test("meldet die Architektur und endet mit 0, wenn sie passt", () => {
  const dir = mkdtempSync(join(tmpdir(), "arch-"));
  const file = join(dir, "app.exe");
  writeFileSync(file, fakePe(0x8664));
  const result = run(join(here, "check-arch.mjs"), file, "x64");
  assert.equal(result.status, 0);
  assert.match(result.stdout, /x64/);
});

test("endet mit 1 bei falscher Architektur, fehlender Datei und fehlenden Argumenten", () => {
  const dir = mkdtempSync(join(tmpdir(), "arch-"));
  const file = join(dir, "app.exe");
  writeFileSync(file, fakePe(0xaa64));
  assert.equal(run(join(here, "check-arch.mjs"), file, "x64").status, 1);
  assert.notEqual(run(join(here, "check-arch.mjs"), join(dir, "fehlt.exe"), "x64").status, 0);
  assert.notEqual(run(join(here, "check-arch.mjs")).status, 0);
});

test("prüft auch dann, wenn das Skript über einen Symlink aufgerufen wird", () => {
  const dir = mkdtempSync(join(tmpdir(), "arch-"));
  const link = join(dir, "tools");
  symlinkSync(here, link, "dir");
  const result = run(join(link, "check-arch.mjs"), join(dir, "fehlt.exe"), "x64");
  assert.notEqual(result.status, 0);
});
