<p align="center">
  <img src="assets/app-icon.png" width="128" height="128" alt="GPhoto icon" />
</p>

<h1 align="center">GPhoto</h1>

<p align="center">
  A personal, multi-account Google Drive photo gallery for Android.<br/>
  Device photos and every connected Drive account pooled into one OLED timeline.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-v1.0.0-6366F1?style=flat-square" alt="Version" />
  <a href="https://github.com/ryujin-hue/GPhoto/actions/workflows/build-apk.yml"><img src="https://github.com/ryujin-hue/GPhoto/actions/workflows/build-apk.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/ryujin-hue/GPhoto/releases/latest"><img src="https://img.shields.io/github/v/release/ryujin-hue/GPhoto?label=APK&style=flat-square" alt="Latest release" /></a>
  <img src="https://img.shields.io/badge/platform-Android-3DDC84?style=flat-square" alt="Platform" />
  <img src="https://img.shields.io/badge/license-MIT-8E8E93?style=flat-square" alt="License" />
</p>

<p align="center">
  <a href="#download-the-apk">Download the APK</a> &nbsp;•&nbsp;
  <a href="#google-oauth-setup-without-the-cli">Google OAuth setup</a> &nbsp;•&nbsp;
  <a href="#architecture">Architecture</a>
</p>

---

## Features

| | |
|---|---|
| **Multi-account Drive** | Sign in to several Google accounts at once. Every 15 GB pool is merged into a single gallery, with combined storage, per-account quotas and instant account filters. |
| **Device + Drive timeline** | Local photos from /DCIM/Camera, /Pictures and friends are scanned natively and interleaved with Drive images, newest first. |
| **Photo calendar** | A month view where every day with photos becomes a thumbnail tile, with a soft glow on the selected day. |
| **Smart Backup** | Uploads device photos to the connected account that has the most free space, and remembers what was already backed up. |
| **Lightbox** | Pure black viewer with swipe navigation, pinch-to-zoom, and per-photo Backup / Download / Share / Delete actions. |
| **In-app auto-update** | Checks the GitHub Releases API, shows an "Update available" banner and installs the new APK through the Android package installer. |
| **Pure OLED theme** | True #000000 background, translucent #1C1C1E surfaces, indigo to cyan accents. |
| **Custom icon** | A hand-built geometric **G** whose counter is a camera iris. No default Android or Tauri launcher icon anywhere. |

---

## The interface

* **Header** - bold *GPhoto* wordmark on the left, a cloud button (accounts + storage) and a settings button on the right.
* **Home** - a four-column grid of 3:4 rounded cards grouped by *Today*, *Yesterday*, *Friday*, with a tiny Device/Drive badge on every tile.
* **Calendar** - a seven-column month grid; days with photos show the thumbnail with the date number at the bottom, empty days are outlined boxes.
* **Smart Backup** - a dashboard with the auto-backup switch, the target account, live counters and the last run log.
* **Bottom navigation** - a floating translucent pill with Home, Calendar and Smart Backup.
* **Sidebar** - combined storage with a gradient progress bar, per-account quotas, quick filters and **+ Add Google Account**.

---

## Architecture

```
GPhoto/
|-- assets/                     # app-icon.svg + 1024px app-icon.png (custom launcher icon)
|-- scripts/                    # version bump, client injection, android patcher
|-- src/                        # React + TypeScript + Tailwind (OLED dark UI)
|   |-- components/             # Header, Sidebar, Grid, Calendar, Backup, Lightbox
|   `-- lib/ipc.ts           # typed wrappers around the Rust commands
|-- src-tauri/
|   |-- src/
|   |   |-- main.rs             # entry point
|   |   |-- lib.rs              # Tauri builder + all #[tauri::command] handlers
|   |   |-- oauth.rs            # Google OAuth2 (offline + consent), token refresh
|   |   |-- drive.rs            # Drive API v3: about.get, files.list, upload, download
|   |   |-- db.rs               # SQLite (rusqlite) accounts / photos / backups
|   |   |-- local.rs            # device scanning, EXIF dates, thumbnail cache
|   |   |-- updater.rs          # GitHub Releases check, download, install
|   |   |-- android.rs          # platform helpers
|   |   `-- models.rs        # shared serde models
|   |-- native/android/         # GPhotoPlugin.kt (permissions + package installer)
|   |-- capabilities/           # Tauri v2 ACL
|   `-- tauri.conf.json
`-- .github/workflows/build-apk.yml
```

**Stack**

| Layer | Technology |
|---|---|
| Shell | Tauri v2 (Rust) |
| UI | React 18 + TypeScript + Tailwind CSS 3 |
| Storage | SQLite via rusqlite (bundled) |
| Cloud | Google Drive API v3 (drive.readonly + drive.file) |
| Auth | Google OAuth2 access_type=offline&prompt=consent + tauri-plugin-deep-link |
| Updates | GitHub Releases API + Android package installer |
| Icons | Custom SVG to PNG to npx tauri icon |

---

## Google OAuth setup (without the CLI)

No gcloud, no gh. Everything below happens in the browser.

### 1. Create a project

> **Project ID for GPhoto: `gphoto-517408`** - every link below is already pre-filled with it.

Open **https://console.cloud.google.com/projectcreate** and create a project, for example GPhoto.
Copy the **Project ID** (it looks like gphoto-123456).

### 2. Enable the Google Drive API

Open **https://console.cloud.google.com/apis/library/drive.googleapis.com?project=gphoto-517408**
and click **Enable**.

### 3. Configure the OAuth consent screen

Open **https://console.cloud.google.com/apis/credentials/consent?project=gphoto-517408**

| Field | Value |
|---|---|
| User type | **External** |
| App name | GPhoto |
| User support email | your e-mail |
| Developer contact | your e-mail |
| Scopes | https://www.googleapis.com/auth/drive.readonly and https://www.googleapis.com/auth/drive.file |
| Test users | add your own Google account |

> Keep the consent screen in **Testing** mode and add yourself as a test user, or publish the
> app if you want other accounts to sign in.

### 4. Create the OAuth client

Open **https://console.cloud.google.com/apis/credentials/oauthclient?project=gphoto-517408**

* **Application type**: **Desktop app** (Android installed apps use the same client type)
* **Name**: GPhoto Android

Copy the **Client ID** (xxxxxxxx.apps.googleusercontent.com) and the **Client secret**.

### 5. Register the redirect URI

Add this exact URI as an **Authorized redirect URI**:

```
gphoto://callback
```

### 6. Give the client to GPhoto

Either

* paste the client ID into **GPhoto - Settings - Google OAuth client - Save client ID** (stored locally on the device), or
* add it to the repository as a secret so CI builds a ready-to-use APK:

```
Settings - Secrets and variables - Actions - New repository secret
  GOOGLE_CLIENT_ID     = xxxxxxxx.apps.googleusercontent.com
  GOOGLE_CLIENT_SECRET = xxxxxxxxxxxxxxxxxxxxxxxx
```

or build locally with the values compiled into the binary:

```
GPHOTO_CLIENT_ID=xxxxxxxx.apps.googleusercontent.com \
GPHOTO_CLIENT_SECRET=xxxxxxxxxxxxxxxx \
npx tauri android build --apk --target aarch64
```

> The client is **never committed**. It travels from the environment variable into the binary
> (`option_env!` in `src-tauri/src/config.rs`), so the git history stays clean and GitHub Push
> Protection never blocks a release.

> The OAuth flow uses access_type=offline and prompt=consent, so Google returns a refresh token.
> GPhoto stores it in SQLite and renews the access token automatically - the user signs in once.

---

## Build the APK yourself

**Prerequisites**

| Tool | Version |
|---|---|
| Node.js | 20+ |
| Rust | stable with the aarch64-linux-android target |
| JDK | 17 |
| Android SDK | platform 37, build-tools 37, NDK 26.1.10909125 |

**Steps**

```
git clone https://github.com/ryujin-hue/GPhoto.git
cd GPhoto
npm ci

# 1. custom launcher icon (SVG -> PNG -> all densities)
npx tauri icon assets/app-icon.png

# 2. generate the Android project and apply the GPhoto patches
npx tauri android init
node scripts/patch-android.mjs

# 3. build
npx tauri android build --apk --target aarch64
```

The APK lands in src-tauri/gen/android/app/build/outputs/apk/.

---

## CI/CD, auto-versioning and releases

.github/workflows/build-apk.yml runs on every push to main:

1. **Auto-version** - scripts/bump-version.mjs derives the next semantic version from the
   conventional commit message (feat: becomes minor, fix: becomes patch, breaking becomes major)
   and writes it to package.json, src-tauri/Cargo.toml, src-tauri/Cargo.lock and
   src-tauri/tauri.conf.json. The commit is tagged vX.Y.Z and pushed.
2. **Icons** - npx tauri icon assets/app-icon.png regenerates every density.
3. **Android project** - tauri android init plus scripts/patch-android.mjs (permissions, deep
   link, FileProvider, custom Kotlin plugin, OLED adaptive icon).
4. **Build** - tauri android build --apk --target aarch64.
5. **Release** - the APK is attached to a GitHub Release with generated notes.

Manual runs are possible from the **Actions** tab - *Run workflow* - choosing patch, minor,
major or an explicit x.y.z.

---

## Download the APK

* **Releases**: https://github.com/ryujin-hue/GPhoto/releases/latest
* **All versions**: https://github.com/ryujin-hue/GPhoto/releases
* **Actions artifacts**: https://github.com/ryujin-hue/GPhoto/actions

Install it by opening the APK on your phone and allowing *install unknown apps*.
GPhoto can also update itself: **Settings - Check for Updates - Download and install**.

---

## Permissions

| Permission | Why |
|---|---|
| READ_MEDIA_IMAGES | Read the photos stored on the device (Android 13+). |
| READ_EXTERNAL_STORAGE | Read the photos stored on the device (Android 12 and older). |
| REQUEST_INSTALL_PACKAGES | Hand the downloaded update APK to the Android package installer. |
| INTERNET | Talk to Google Drive and the GitHub Releases API. |

The media permission is requested on first launch and can be granted later in
**Settings - Storage permissions - Grant access** (or *App settings*).

---

## The icon

assets/app-icon.svg is a geometric **G** built from a camera aperture: a white ring with a
44 degree opening, an indigo to cyan crossbar, six iris blades and a lens highlight on an OLED
dark #0B0D12 field. It is rendered to a 1024x1024 PNG and expanded into every Android density
(mdpi to xxxhdpi) plus the adaptive icon foreground by npx tauri icon.

Regenerate it with:

```
python3 scripts/gen_icon.py        # assets/app-icon.svg + app-icon.png
npx tauri icon assets/app-icon.png  # icons/ + Android mipmaps
```

---

## One command setup

Once you have the **Client ID** (and optionally the **Client secret**) from the Google Cloud
console, one command injects them, bumps the patch version and produces a signed APK:

```
node scripts/setup-oauth.mjs 1234567890-abc.apps.googleusercontent.com G-xxxxxxxx
```

The result lands in `dist-apk/GPhoto-vX.Y.Z.apk`. The values are handed to the compiler
through the `GPHOTO_CLIENT_ID` / `GPHOTO_CLIENT_SECRET` environment variables and baked
into the binary, so the installed app signs in to Drive straight away - and no credential
is ever written into a tracked file.

**Or configure it on the device** - open the app and paste the client ID *and* the client
secret into **Settings - Google OAuth client - Save client**. Both are stored in the local
SQLite database and never leave the phone.

---

## Signing the release APK

Android refuses to install an unsigned APK, so the release build needs a keystore.

**Local build**

```
keytool -genkeypair -v -keystore src-tauri/keystore/gphoto.jks -alias gphoto \
  -keyalg RSA -keysize 2048 -validity 10000 -storepass <YOUR_PASSWORD> -keypass <YOUR_PASSWORD> \
  -dname "CN=GPhoto, O=GPhoto"

# keep the password out of the shell history and out of git
printf '{"keystore":"gphoto.jks","alias":"gphoto","storePassword":"%s","keyPassword":"%s"}\n' \
  "$PASSWORD" "$PASSWORD" > src-tauri/keystore/signing.json

node scripts/patch-android.mjs
npx tauri android build --apk --target aarch64
```

`scripts/patch-android.mjs` wires the keystore into `build.gradle.kts` automatically and
falls back to an unsigned APK when no keystore is present.

> **The release key is never committed.** `src-tauri/keystore/` is git-ignored and GitHub Push
> Protection rejects a push that contains a `.jks`/`.keystore` file. Keep the key offline and
> distribute it to CI only through the repository secrets below. Losing it means every future
> release has to be installed from scratch, because Android refuses updates signed with a
> different key.

**GitHub Actions**

Add these repository secrets so CI signs the published APK:

| Secret | Value |
|---|---|
| `KEYSTORE_BASE64` | `base64 -w 0 src-tauri/keystore/gphoto.jks` |
| `KEYSTORE_PASSWORD` | the store password |
| `KEY_ALIAS` | `gphoto` |
| `KEY_PASSWORD` | the key password |

Without them the workflow publishes a **debug** APK instead - installable, but not
upgradeable over a release build.

---

## License

MIT - do whatever you want with it, but keep the icon and the project name for yourself.
