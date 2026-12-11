#!/usr/bin/env node
/**
 * Injects the Google OAuth client into the Tauri configuration.
 * Used by CI so the released APK is built with the real client ID.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const file = resolve(root, "src-tauri/tauri.conf.json");

const clientId = process.env.GPHOTO_CLIENT_ID;
const clientSecret = process.env.GPHOTO_CLIENT_SECRET;
const redirectUri = process.env.GPHOTO_REDIRECT_URI;

if (!clientId) {
  console.log("GPHOTO_CLIENT_ID not set - keeping the placeholder in tauri.conf.json");
  process.exit(0);
}

const conf = JSON.parse(readFileSync(file, "utf8"));
conf.plugins = conf.plugins || {};
conf.plugins.gphoto = conf.plugins.gphoto || {};
if (clientId) conf.plugins.gphoto.clientId = clientId;
if (clientSecret) conf.plugins.gphoto.clientSecret = clientSecret;
if (redirectUri) conf.plugins.gphoto.redirectUri = redirectUri;

writeFileSync(file, JSON.stringify(conf, null, 2) + "\n");
console.log("Injected Google OAuth client into tauri.conf.json");
