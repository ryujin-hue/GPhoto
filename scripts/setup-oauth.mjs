#!/usr/bin/env node
/**
 * One command GPhoto setup.
 *
 *   node scripts/setup-oauth.mjs <CLIENT_ID> [CLIENT_SECRET]
 *
 * 1. injects the Google OAuth client into tauri.conf.json
 * 2. bumps the patch version
 * 3. rebuilds a signed APK with the client compiled in
 * 4. copies it to dist-apk/GPhoto-vX.Y.Z.apk
 *
 * Without arguments it only reports the current configuration.
 */
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const run = (cmd, args, env) =>
  execFileSync(cmd, args, { cwd: root, stdio: "inherit", env: { ...process.env, ...env } });

const clientId = process.argv[2] || process.env.GPHOTO_CLIENT_ID;
const clientSecret = process.argv[3] || process.env.GPHOTO_CLIENT_SECRET;

const conf = JSON.parse(readFileSync(resolve(root, "src-tauri/tauri.conf.json"), "utf8"));
const current = (conf.plugins && conf.plugins.gphoto) || {};

console.log("Current Google OAuth client:", current.clientId || "(not set)");
console.log("GitHub repo for updates:    ", current.githubRepo || "(not set)");

if (!clientId) {
  console.log("\nUsage: node scripts/setup-oauth.mjs <CLIENT_ID> [CLIENT_SECRET]");
  console.log("Paste the client ID into the app instead: Settings -> Google OAuth client.");
  process.exit(0);
}

const env = {
  GPHOTO_CLIENT_ID: clientId,
  ...(clientSecret ? { GPHOTO_CLIENT_SECRET: clientSecret } : {}),
};

console.log("\n[1/4] Injecting the OAuth client...");
run("node", ["scripts/configure-client.mjs"], env);

console.log("[2/4] Bumping the version...");
const version = execFileSync("node", ["scripts/bump-version.mjs", "patch"], {
  cwd: root,
  encoding: "utf8",
}).trim();
console.log("New version:", version);

console.log("[3/4] Building the signed APK (this takes a few minutes)...");
run("npx", ["tauri", "android", "build", "--apk", "--target", "aarch64"]);

console.log("[4/4] Collecting the APK...");
const outputs = resolve(root, "src-tauri/gen/android/app/build/outputs/apk/universal/release");
const apk = existsSync(resolve(outputs, "app-universal-release.apk"))
  ? resolve(outputs, "app-universal-release.apk")
  : resolve(outputs, "app-universal-release-unsigned.apk");
mkdirSync(resolve(root, "dist-apk"), { recursive: true });
const target = resolve(root, "dist-apk/GPhoto-v" + version + ".apk");
copyFileSync(apk, target);
console.log("\nDone ->", target);
