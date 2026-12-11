#!/usr/bin/env node
/**
 * Bumps the GPhoto semantic version and keeps every manifest in sync:
 *   package.json  <->  src-tauri/Cargo.toml  <->  src-tauri/tauri.conf.json
 *
 * Usage:
 *   node scripts/bump-version.mjs                 # auto bump from the last commit
 *   node scripts/bump-version.mjs patch|minor|major
 *   node scripts/bump-version.mjs 1.2.3           # explicit version
 */
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { execSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const read = (file) => readFileSync(resolve(root, file), "utf8");
const write = (file, content) => writeFileSync(resolve(root, file), content);

const currentVersion = () => JSON.parse(read("package.json")).version;

const parse = (value) => {
  const [core, rest = ""] = value.split(/[-+]/);
  const parts = core.split(".").map((part) => Number.parseInt(part, 10) || 0);
  while (parts.length < 3) parts.push(0);
  return { parts, rest };
};

const bumpType = (level, version) => {
  const { parts, rest } = parse(version);
  let next;
  if (level === "major") next = [parts[0] + 1, 0, 0];
  else if (level === "minor") next = [parts[0], parts[1] + 1, 0];
  else next = [parts[0], parts[1], parts[2] + 1];
  return next.join(".") + rest;
};

/** Conventional commits decide the bump level when none is given. */
const bumpFromCommit = (version) => {
  let message = "";
  try {
    message = execSync("git log -1 --pretty=%s", { cwd: root }).toString().trim();
  } catch {
    message = "";
  }
  if (/^(\w+)(\([^)]*\))?!:/.test(message)) return "major";
  if (/^feat(\([^)]*\))?:/i.test(message)) return "minor";
  if (/^fix(\([^)]*\))?:/i.test(message)) return "patch";
  if (/^chore\(release\):/i.test(message)) return "patch";
  return "patch";
};

const argument = process.argv[2];
let nextVersion;

if (argument && /^\d+\.\d+\.\d+/.test(argument)) {
  nextVersion = argument;
} else {
  const level = argument || bumpFromCommit(currentVersion());
  nextVersion = bumpType(level, currentVersion());
}

// package.json
const pkg = JSON.parse(read("package.json"));
pkg.version = nextVersion;
write("package.json", JSON.stringify(pkg, null, 2) + "\n");

// src-tauri/Cargo.toml - only the [package] version
let cargo = read("src-tauri/Cargo.toml");
cargo = cargo.replace(/^version\s*=\s*"[^"]+"/m, 'version = "' + nextVersion + '"');
write("src-tauri/Cargo.toml", cargo);

// src-tauri/Cargo.lock - keep the lock file in sync when it exists
const lockPath = resolve(root, "src-tauri/Cargo.lock");
if (existsSync(lockPath)) {
  let lock = readFileSync(lockPath, "utf8");
  lock = lock.replace(
    /(name = "gphoto"\nversion = )"[^"]+"/,
    '$1"' + nextVersion + '"',
  );
  writeFileSync(lockPath, lock);
}

// src-tauri/tauri.conf.json
const conf = JSON.parse(read("src-tauri/tauri.conf.json"));
conf.version = nextVersion;
write("src-tauri/tauri.conf.json", JSON.stringify(conf, null, 2) + "\n");

console.log(nextVersion);
