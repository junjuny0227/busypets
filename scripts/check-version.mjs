#!/usr/bin/env node
// 릴리스 태그가 workspace Cargo.toml의 버전과 같은지 본다(계획 5 Task 4).
//
//   node scripts/check-version.mjs <tag> [Cargo.toml 경로]
//
// <tag>가 `v<x.y.z>`이고 x.y.z가 [workspace.package]의 version과 같으면 0으로 끝난다.
// 아니면 이유를 stderr에 쓰고 1로 끝난다. 프리릴리스 태그(v0.1.0-rc.1 등)도 막는다(0.x는 정식 릴리스, 계획 5).
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/** `[workspace.package]` 표의 `version = "…"` 값. 없으면 null. */
export function workspaceVersion(toml) {
  let inTable = false;
  for (const raw of toml.split(/\r?\n/)) {
    const line = raw.replace(/#.*$/, "").trim();
    if (line.startsWith("[")) {
      inTable = line === "[workspace.package]";
      continue;
    }
    if (!inTable) continue;
    const m = line.match(/^version\s*=\s*"([^"]+)"$/);
    if (m) return m[1];
  }
  return null;
}

/** 맞으면 null, 아니면 이유 문장. */
export function checkVersion(tag, cargoVersion) {
  const m = /^v(\d+\.\d+\.\d+)$/.exec(tag);
  if (!m) return `tag "${tag}" is not of the form v<x.y.z>`;
  if (m[1] !== cargoVersion) {
    return `tag ${tag} is version ${m[1]}, but Cargo.toml [workspace.package] version is ${cargoVersion}`;
  }
  return null;
}

function main(argv) {
  const [tag, manifestArg] = argv;
  if (!tag) {
    console.error("usage: node scripts/check-version.mjs <tag> [Cargo.toml]");
    return 2;
  }
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const manifest = resolve(manifestArg ?? join(root, "Cargo.toml"));
  const version = workspaceVersion(readFileSync(manifest, "utf8"));
  if (!version) {
    console.error(`check-version: no [workspace.package] version in ${manifest}`);
    return 1;
  }
  const reason = checkVersion(tag, version);
  if (reason) {
    console.error(`check-version: ${reason}`);
    return 1;
  }
  console.log(`check-version: ${tag} matches Cargo.toml ${version}`);
  return 0;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exit(main(process.argv.slice(2)));
}
