export type PhotoSource = "device" | "drive";

export interface Account {
  id: number;
  email: string;
  googleAccountId: string;
  quotaTotal: number;
  quotaUsed: number;
  expiresAt: number;
  connectedAt: number;
  renewable: boolean;
}

export interface Photo {
  id: string;
  source: PhotoSource;
  name: string;
  accountId: number | null;
  accountEmail: string | null;
  driveFileId: string | null;
  localPath: string | null;
  mimeType: string | null;
  size: number;
  modifiedAt: number;
  thumbnailUrl: string | null;
  thumbnailData: string | null;
  width: number | null;
  height: number | null;
}

export interface StorageInfo {
  total: number;
  used: number;
  free: number;
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string;
  releaseNotes: string;
  publishedAt: string;
  assetName: string;
  assetUrl: string;
  assetSize: number;
  prerelease: boolean;
}

export interface AppInfo {
  name: string;
  version: string;
  identifier: string;
  platform: string;
}

export interface PermissionState {
  readMediaImages: boolean;
  readExternalStorage: boolean;
  canRequest: boolean;
  permanentlyDenied: boolean;
}

export interface BackupResult {
  localPath: string;
  fileName: string;
  accountEmail: string;
  driveFileId: string;
  skipped: boolean;
  message: string;
}

export interface BackupSummary {
  targetEmail: string | null;
  totalLocal: number;
  alreadyBackedUp: number;
  uploaded: number;
  failed: number;
  freeSpace: number;
  results: BackupResult[];
}

export interface DownloadProgress {
  downloaded: number;
  total: number;
  percent: number;
}

export type TabKey = "home" | "calendar" | "backup";
