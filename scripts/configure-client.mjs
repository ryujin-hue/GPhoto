#!/usr/bin/env node
/**
 * Validates the Google OAuth client that is used for the build.
 *
 * The client is deliberately NEVER written into a tracked file. It reaches the
 * app through the GPHOTO_CLIENT_ID / GPHOTO_CLIENT_SECRET environment
 * variables, which src-tauri/src/config.rs bakes into the binary with
 * option_env!(). That keeps the credential out of the git history, so GitHub
 * Push Protection never blocks a push.
 *
 * Build an APK with the client pre-configured:
 *   GPHOTO_CLIENT_ID=... GPHOTO_CLIENT_SECRET=... npx tauri android build
 *
 * Without the variables the app still works - the user can paste the client
 * into Settings -> Google OAuth client, which is stored in SQLite.
 */
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
void root;

const clientId = (process.env.GPHOTO_CLIENT_ID || "").trim();
const clientSecret = (process.env.GPHOTO_CLIENT_SECRET || "").trim();
const redirectUri = (process.env.GPHOTO_REDIRECT_URI || "").trim();
const strict = process.argv.includes("--strict");

const mask = (v) => (v ? v.slice(0, 6) + "..." + v.slice(-4) : "(unset)");

console.log("Google OAuth client for this build:");
console.log("  client id     :", mask(clientId));
console.log("  client secret :", clientSecret ? "(set)" : "(unset)");
console.log("  redirect uri  :", redirectUri || "gphoto://callback");

if (!clientId) {
  console.log(
    "\nNo GPHOTO_CLIENT_ID set - the APK will ask for the client in Settings."
  );
  if (strict) {
    console.error("GPHOTO_CLIENT_ID is required in strict mode.");
    process.exit(1);
  }
} else {
  console.log("\nThe client will be baked into the binary at compile time.");
}
