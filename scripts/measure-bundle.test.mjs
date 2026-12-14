import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import assert from "node:assert/strict";

import { assessBundle, findIntegratedEngine, MIN_ENGINE_BYTES } from "./measure-bundle.mjs";

test("finds the engine inside MySlicer.app", () => {
  const root = mkdtempSync(path.join(tmpdir(), "myslicer-bundle-"));
  const binary = path.join(
    root,
    "macos",
    "MySlicer.app",
    "Contents",
    "Resources",
    "engine",
    "OrcaSlicer.app",
    "Contents",
    "MacOS",
    "OrcaSlicer",
  );
  mkdirSync(path.dirname(binary), { recursive: true });
  writeFileSync(binary, "engine");
  assert.equal(findIntegratedEngine(root), binary);
});

test("finds orca-slicer.exe in an engine directory", () => {
  const root = mkdtempSync(path.join(tmpdir(), "myslicer-bundle-"));
  const binary = path.join(root, "engine", "orca-slicer.exe");
  mkdirSync(path.dirname(binary), { recursive: true });
  writeFileSync(binary, "engine");
  assert.equal(findIntegratedEngine(root), binary);
});

test("ignores a loose engine that is not in the app or an engine directory", () => {
  const root = mkdtempSync(path.join(tmpdir(), "myslicer-bundle-"));
  const loose = path.join(root, "OrcaSlicer");
  writeFileSync(loose, "engine");
  assert.equal(findIntegratedEngine(root), null);
});

test("rejects a missing engine and a shell-sized installer", () => {
  assert.deepEqual(assessBundle({ engineBytes: null, installerBytes: null }), [
    "No disk image or installer was found under target/release/bundle.",
    "The integrated engine binary was not found in the app bundle.",
  ]);
  const small = assessBundle({ engineBytes: 100, installerBytes: 7_000_000 });
  assert.equal(small.length, 2);
  assert.match(small[0], new RegExp(String(MIN_ENGINE_BYTES)));
});
