// Aufruf: node tools/release/check-arch.mjs <datei> <x64|x86|arm64>
// Eigene Datei ohne "wurde ich direkt gestartet?"-Abfrage: So kann der Aufruf nie
// stillschweigend ohne Prüfung enden.
import { readFileSync } from "node:fs";
import { peMachine } from "./pe-arch.mjs";

const [file, expected] = process.argv.slice(2);
if (file === undefined || expected === undefined) {
  console.error("Aufruf: node tools/release/check-arch.mjs <datei> <x64|x86|arm64>");
  process.exit(2);
}
const actual = peMachine(readFileSync(file));
if (actual !== expected) {
  console.error(`${file}: Architektur ${actual ?? "unbekannt"}, erwartet ${expected}`);
  process.exit(1);
}
console.log(`${file}: ${actual}`);
