import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";

const require = createRequire(import.meta.url);
const { chromium } = require("/usr/local/lib/node_modules/playwright");

const OUT = "/workspace/GPhoto/preview";
mkdirSync(OUT, { recursive: true });

const accounts = [
  { id: 1, email: "ryujin.hue@gmail.com", googleAccountId: "ryujin", quotaTotal: 15 * 1024 ** 3, quotaUsed: 11.2 * 1024 ** 3, expiresAt: 0, connectedAt: 0, renewable: true },
  { id: 2, email: "photos.backup@gmail.com", googleAccountId: "backup", quotaTotal: 15 * 1024 ** 3, quotaUsed: 3.4 * 1024 ** 3, expiresAt: 0, connectedAt: 0, renewable: true },
];

const now = Date.now() / 1000;
const photos = [];
for (let i = 0; i < 26; i += 1) {
  const isDevice = i % 3 === 0;
  const daysAgo = Math.floor(i / 3);
  photos.push({
    id: (isDevice ? "device:" : "drive:") + i,
    source: isDevice ? "device" : "drive",
    name: "IMG_2026" + (1000 + i) + ".jpg",
    accountId: isDevice ? null : i % 2 === 0 ? 1 : 2,
    accountEmail: isDevice ? null : i % 2 === 0 ? "ryujin.hue@gmail.com" : "photos.backup@gmail.com",
    driveFileId: isDevice ? null : "file" + i,
    localPath: isDevice ? "/storage/emulated/0/DCIM/Camera/IMG_" + i + ".jpg" : null,
    mimeType: "image/jpeg",
    size: 2400000 + i * 1000,
    modifiedAt: now - daysAgo * 86400 - i * 900,
    thumbnailUrl: isDevice ? null : "/mock/" + ((i % 14) + 1) + ".jpg",
    thumbnailData: isDevice ? "/mock/" + ((i % 14) + 1) + ".jpg" : null,
    width: 300,
    height: 400,
  });
}

const mock = {
  app_info: { name: "GPhoto", version: "1.0.0", identifier: "com.gphoto.app", platform: "android" },
  list_accounts: accounts,
  refresh_quotas: accounts,
  list_photos: photos,
  scan_device_photos: photos.filter((p) => p.source === "device"),
  sync_drive_photos: photos.filter((p) => p.source === "drive"),
  device_thumbnail: (args) => "/mock/1.jpg",
  get_config: { clientId: "1234.apps.googleusercontent.com", clientSecret: "***", redirectUri: "gphoto://callback", scopes: [], githubRepo: "ryujin-hue/GPhoto" },
  permission_state: { readMediaImages: true, readExternalStorage: true, canRequest: true, permanentlyDenied: false },
  request_media_permission: { readMediaImages: true, readExternalStorage: true, canRequest: true, permanentlyDenied: false },
  check_for_update: {
    currentVersion: "1.0.0",
    latestVersion: "1.1.0",
    updateAvailable: true,
    releaseUrl: "https://github.com/ryujin-hue/GPhoto/releases/tag/v1.1.0",
    releaseNotes: "Adds the new calendar view.",
    publishedAt: "2026-12-10",
    assetName: "GPhoto-v1.1.0.apk",
    assetUrl: "https://github.com/ryujin-hue/GPhoto/releases/download/v1.1.0/GPhoto-v1.1.0.apk",
    assetSize: 8450000,
    prerelease: false,
  },
};

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 412, height: 892 }, deviceScaleFactor: 2 });

await page.addInitScript((data) => {
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd) => {
      const value = data[cmd];
      if (typeof value === "function") return value();
      return value ?? null;
    },
    transformCallback: (cb) => {
      const id = Math.floor(Math.random() * 100000);
      window["_" + id] = cb;
      return id;
    },
    plugins: {},
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
  };
}, mock);

await page.goto("http://localhost:4173", { waitUntil: "networkidle" });
await page.waitForTimeout(1200);
await page.screenshot({ path: OUT + "/01-home.png" });

await page.getByLabel("Calendar").click();
await page.waitForTimeout(600);
await page.screenshot({ path: OUT + "/02-calendar.png" });

await page.getByLabel("Smart Backup").click();
await page.waitForTimeout(600);
await page.screenshot({ path: OUT + "/03-backup.png" });

await page.getByLabel("Home").click();
await page.waitForTimeout(400);
await page.getByLabel("Google accounts and storage").click();
await page.waitForTimeout(700);
await page.screenshot({ path: OUT + "/04-drawer.png" });
await page.mouse.click(40, 400);
await page.waitForTimeout(500);

await page.getByLabel("Settings").click();
await page.waitForTimeout(700);
await page.screenshot({ path: OUT + "/05-settings.png" });
await page.mouse.click(200, 120);
await page.waitForTimeout(500);

const firstPhoto = page.locator("main button").first();
await firstPhoto.click();
await page.waitForTimeout(900);
await page.screenshot({ path: OUT + "/06-lightbox.png" });

await browser.close();
console.log("screenshots written");
