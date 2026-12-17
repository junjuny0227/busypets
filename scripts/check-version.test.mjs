// node --test scripts/check-version.test.mjs  (계획 5 Task 4)
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { checkVersion, workspaceVersion } from "./check-version.mjs";

const SCRIPT = join(dirname(fileURLToPath(import.meta.url)), "check-version.mjs");

test("v0.1.0 matches Cargo version 0.1.0", () => {
  assert.equal(checkVersion("v0.1.0", "0.1.0"), null);
});

test("v0.1.1 does not match 0.1.0", () => {
  assert.match(checkVersion("v0.1.1", "0.1.0"), /0\.1\.1.*0\.1\.0/);
});

test("a tag without the v prefix is rejected", () => {
  assert.match(checkVersion("0.1.0", "0.1.0"), /v<x\.y\.z>/);
});

test("a pre-release tag is rejected even if the base matches", () => {
  assert.notEqual(checkVersion("v0.1.0-rc.1", "0.1.0"), null);
});

test("workspaceVersion reads [workspace.package] version", () => {
  const toml = [
    "[workspace]",
    'members = ["crates/*"]',
    "",
    "[workspace.package]",
    'version = "1.2.3"',
    'edition = "2024"',
    "",
    "[workspace.dependencies]",
    'serde = { version = "1" }',
  ].join("\n");
  assert.equal(workspaceVersion(toml), "1.2.3");
});

test("workspaceVersion ignores version keys outside [workspace.package]", () => {
  const toml = ['[workspace.dependencies]', 'x = { version = "9.9.9" }', "[workspace.package]", 'version = "0.2.0"'].join("\n");
  assert.equal(workspaceVersion(toml), "0.2.0");
});

test("the CLI exits 0 on a match and 1 with a reason otherwise", () => {
  const dir = mkdtempSync(join(tmpdir(), "check-version-"));
  try {
    const manifest = join(dir, "Cargo.toml");
    writeFileSync(manifest, '[workspace.package]\nversion = "0.1.0"\n');
    execFileSync(process.execPath, [SCRIPT, "v0.1.0", manifest], { stdio: "pipe" });
    assert.throws(
      () => execFileSync(process.execPath, [SCRIPT, "v0.1.1", manifest], { stdio: "pipe" }),
      (err) => err.status === 1 && /0\.1\.0/.test(String(err.stderr)),
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
