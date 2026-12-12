import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  Account,
  AppInfo,
  BackupSummary,
  PermissionState,
  Photo,
  UpdateInfo,
} from "@/types";

export const call = <T,>(command: string, args?: Record<string, unknown>): Promise<T> =>
  invoke<T>(command, args);

export const appInfo = () => call<AppInfo>("app_info");

export interface GphotoConfig {
  clientId: string;
  clientSecret: string;
  redirectUri: string;
  scopes: string[];
  githubRepo: string;
}

export const getConfig = () => call<GphotoConfig>("get_config");

export const setConfig = (clientId: string, clientSecret?: string) =>
  call<GphotoConfig>("set_config", {
    clientId,
    clientSecret: clientSecret && clientSecret.length > 0 ? clientSecret : null,
  });

export const listAccounts = () => call<Account[]>("list_accounts");

export const refreshQuotas = () => call<Account[]>("refresh_quotas");

export interface OauthStart {
  url: string;
  state: string;
}

export const oauthStart = () => call<OauthStart>("oauth_start");

export const oauthComplete = (code: string, stateValue: string) =>
  call<Account>("oauth_complete", { code, stateValue });

export const disconnectAccount = (accountId: number) =>
  call<void>("disconnect_account", { accountId });

export const listPhotos = () => call<Photo[]>("list_photos");

export const scanDevicePhotos = () => call<Photo[]>("scan_device_photos");

export const syncDrivePhotos = () => call<Photo[]>("sync_drive_photos");

export const deviceThumbnail = (path: string) =>
  call<string | null>("device_thumbnail", { path });

export const driveThumbnail = (fileId: string) =>
  call<string>("drive_thumbnail", { fileId });

export const deletePhoto = (
  photo: Photo,
): Promise<void> =>
  call<void>("delete_photo", {
    id: photo.id,
    source: photo.source,
    localPath: photo.localPath,
    driveFileId: photo.driveFileId,
    accountId: photo.accountId,
  });

export const backupAll = (paths?: string[]) =>
  call<BackupSummary>("backup_all", { paths: paths ?? null });

export const downloadPhoto = (id: string) => call<string>("download_photo", { id });

export const sharePhoto = (id: string) => call<void>("share_photo", { id });

export const checkForUpdate = () => call<UpdateInfo>("check_for_update");

export const downloadUpdate = (url: string, fileName: string) =>
  call<string>("download_update", { url, fileName });

/**
 * Installs a downloaded APK. On Android the native Kotlin plugin hands the
 * file to the package installer, on desktop the APK is opened with the
 * default program.
 */
export async function installUpdate(path: string): Promise<void> {
  try {
    await androidPlugin("install_apk", { path });
  } catch {
    await call<void>("install_update", { path });
  }
}

export async function permissionState(): Promise<PermissionState> {
  try {
    return await androidPlugin<PermissionState>("permission_state");
  } catch {
    return await call<PermissionState>("permission_state");
  }
}

export async function requestMediaPermission(): Promise<PermissionState> {
  try {
    return await androidPlugin<PermissionState>("request_media_permissions");
  } catch {
    return await call<PermissionState>("request_media_permission");
  }
}

export async function openAppSettings(): Promise<void> {
  try {
    await androidPlugin("open_app_settings");
  } catch {
    await call<void>("open_app_settings");
  }
}

/**
 * Android only. The native Kotlin plugin handles the runtime permission
 * prompt and the package installer; on desktop these calls are unavailable.
 */
export const androidPlugin = <T,>(command: string, args?: Record<string, unknown>) =>
  invoke<T>("plugin:gphoto|" + command, args);


export const openExternal = (url: string) => openUrl(url);

export const onDownloadProgress = (
  handler: (progress: { downloaded: number; total: number; percent: number }) => void,
): Promise<UnlistenFn> =>
  listen<{ downloaded: number; total: number; percent: number }>("update://progress", (event) =>
    handler(event.payload),
  );

/** Reads the app-private startup log for an explicit share action. */
export const readStartupDiagnostics = () => call<string>("read_startup_diagnostics");

/** Shares diagnostic text using Android's native Sharesheet. */
export const shareStartupDiagnostics = (content: string) =>
  androidPlugin<void>("share_diagnostic_log", { content });
