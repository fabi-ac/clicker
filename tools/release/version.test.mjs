import assert from "node:assert/strict";
import { test } from "node:test";
import { cargoVersion, checkVersions, parseTag } from "./version.mjs";

const files = (version) => ({
  tauri: JSON.stringify({ version }),
  pkg: JSON.stringify({ name: "@fabi-clicker/desktop", version }),
  cargo: `[package]\nname = "fabi-clicker"\nversion = "${version}"\n\n[dependencies]\nserde = { version = "1" }\n`,
});

test("parseTag nimmt v plus SemVer an", () => {
  assert.deepEqual(parseTag("v1.2.3"), { version: "1.2.3", prerelease: false });
  assert.deepEqual(parseTag("v0.1.0"), { version: "0.1.0", prerelease: false });
  assert.deepEqual(parseTag("v1.0.0-rc.1"), { version: "1.0.0-rc.1", prerelease: true });
});

test("parseTag weist alles andere ab", () => {
  for (const bad of ["1.2.3", "v1.2", "v1.2.3.4", "v01.2.3", "v1.2.3-", "v1.2.3+build", "vabc", "", "v1.2.3\nv9.9.9", "v1.2.3 "]) {
    assert.equal(parseTag(bad), null, bad);
  }
});

test("cargoVersion liest nur die Version des Pakets, nicht die einer Abhängigkeit", () => {
  assert.equal(cargoVersion(files("0.4.0").cargo), "0.4.0");
  assert.equal(cargoVersion('[dependencies]\nfoo = { version = "9.9.9" }\n\n[package]\nversion = "0.4.0"\n'), "0.4.0");
  assert.equal(cargoVersion('[dependencies]\nversion = "9.9.9"\n'), null);
});

test("checkVersions ist grün, wenn Tag und alle drei Dateien übereinstimmen", () => {
  assert.deepEqual(checkVersions("v0.4.0", files("0.4.0")), {
    ok: true,
    version: "0.4.0",
    prerelease: false,
    errors: [],
  });
});

test("checkVersions nennt jede Datei, die abweicht", () => {
  const mixed = { ...files("0.4.0"), cargo: files("0.3.9").cargo, pkg: files("0.5.0").pkg };
  const result = checkVersions("v0.4.0", mixed);
  assert.equal(result.ok, false);
  assert.equal(result.errors.length, 2);
  assert.match(result.errors.join("\n"), /Cargo\.toml.*0\.3\.9/);
  assert.match(result.errors.join("\n"), /package\.json.*0\.5\.0/);
});

test("checkVersions lehnt einen Tag ab, der kein SemVer ist", () => {
  const result = checkVersions("release-1", files("0.4.0"));
  assert.equal(result.ok, false);
  assert.match(result.errors[0], /release-1/);
});

test("checkVersions übersteht defekte Dateien ohne Ausnahme", () => {
  const result = checkVersions("v0.4.0", { tauri: "{", pkg: "[]", cargo: "" });
  assert.equal(result.ok, false);
  assert.equal(result.errors.length, 3);
});

test("parseTag hält sich bei Vorabversionen an SemVer", () => {
  assert.deepEqual(parseTag("v1.0.0-rc-1"), { version: "1.0.0-rc-1", prerelease: true });
  assert.equal(parseTag("v1.0.0-01"), null);
  assert.deepEqual(parseTag("v1.0.0-0"), { version: "1.0.0-0", prerelease: true });
});

test("cargoVersion erkennt Abschnitte auch mit Kommentar dahinter", () => {
  const text = '[package]\nname = "x"\n\n[dependencies] # Kommentar\nversion = "9.9.9"\n';
  assert.equal(cargoVersion(text), null);
  assert.equal(cargoVersion('[package] # App\nversion = "0.4.0"\n'), "0.4.0");
});
