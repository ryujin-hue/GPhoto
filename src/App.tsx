import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrent, onOpenUrl } from "@tauri-apps/plugin-deep-link";

import AccountDrawer, { type AccountFilter } from "@/components/AccountDrawer";
import BackupView from "@/components/BackupView";
import BottomNav from "@/components/BottomNav";
import CalendarView from "@/components/CalendarView";
import Header from "@/components/Header";
import Lightbox from "@/components/Lightbox";
import PhotoGrid from "@/components/PhotoGrid";
import SettingsSheet from "@/components/SettingsSheet";
import UpdateBanner from "@/components/UpdateBanner";
import { RefreshIcon } from "@/components/Icons";
import * as api from "@/lib/ipc";
import type {
  Account,
  AppInfo,
  BackupSummary,
  PermissionState,
  Photo,
  TabKey,
  UpdateInfo,
} from "@/types";

const REPO_URL = "https://github.com/ryujin-hue/GPhoto";

export default function App() {
  const [tab, setTab] = useState<TabKey>("home");
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [filter, setFilter] = useState<AccountFilter>("all");
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [lightboxIndex, setLightboxIndex] = useState<number | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [downloaded, setDownloaded] = useState(0);
  const [permissions, setPermissions] = useState<PermissionState | null>(null);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [clientId, setClientId] = useState("");
  const [clientSecret, setClientSecret] = useState("");
  const [backupEnabled, setBackupEnabled] = useState(true);
  const [backupBusy, setBackupBusy] = useState(false);
  const [summary, setSummary] = useState<BackupSummary | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [connectBusy, setConnectBusy] = useState(false);

  const toastTimer = useRef<number | null>(null);
  const notify = useCallback((message: string) => {
    setToast(message);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 3200);
  }, []);

  // ------------------------------------------------------------- bootstrap

  const refreshPhotos = useCallback(async () => {
    setSyncing(true);
    try {
      const [device, drive] = await Promise.all([
        api.scanDevicePhotos().catch(() => [] as Photo[]),
        api.syncDrivePhotos().catch(() => [] as Photo[]),
      ]);
      const merged = [...device, ...drive];
      const seen = new Set<string>();
      const unique = merged.filter((photo) => {
        if (seen.has(photo.id)) return false;
        seen.add(photo.id);
        return true;
      });
      unique.sort((a, b) => b.modifiedAt - a.modifiedAt);
      setPhotos(unique);
    } finally {
      setSyncing(false);
    }
  }, []);

  const completeOAuth = useCallback(
    async (url: string) => {
      try {
        const parsed = new URL(url);
        const error = parsed.searchParams.get("error");
        if (error) {
          notify("Google sign-in was cancelled");
          return;
        }
        const code = parsed.searchParams.get("code");
        const stateValue = parsed.searchParams.get("state");
        if (!code) return;
        const account = await api.oauthComplete(code, stateValue ?? "");
        setAccounts(await api.listAccounts());
        notify(account.email + " connected");
        void refreshPhotos();
      } catch (err) {
        notify(String(err));
      } finally {
        setConnectBusy(false);
      }
    },
    [notify, refreshPhotos],
  );

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    let cancelled = false;

    const boot = async () => {
      const [info, accountList, cached, perm, cfg] = await Promise.all([
        api.appInfo().catch(() => null),
        api.listAccounts().catch(() => [] as Account[]),
        api.listPhotos().catch(() => [] as Photo[]),
        api.permissionState().catch(() => null),
        api.getConfig().catch(() => null),
      ]);
      if (cancelled) return;
      if (info) setAppInfo(info);
      if (accountList) setAccounts(accountList);
      if (cached) setPhotos(cached);
      if (perm) setPermissions(perm);
      if (cfg) {
        setClientId(cfg.clientId ?? "");
        setClientSecret(cfg.clientSecret ?? "");
      }

      try {
        const stored = window.localStorage.getItem("gphoto.smartBackup");
        if (stored !== null) setBackupEnabled(stored === "1");
      } catch {
        /* ignore */
      }

      // Deep links: the browser sends the user back to gphoto://callback
      try {
        unlisten = await onOpenUrl((urls) => {
          for (const url of urls) void completeOAuth(url);
        });
        const current = await getCurrent();
        if (current) {
          for (const url of current) void completeOAuth(url);
        }
      } catch {
        /* deep link plugin unavailable on this platform */
      }

      void api
        .checkForUpdate()
        .then((info) => setUpdate(info))
        .catch(() => undefined);

      if (!perm || (!perm.readMediaImages && !perm.readExternalStorage)) {
        void requestPermission();
      }
      void refreshPhotos();
    };

    void boot();

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // ------------------------------------------------------------- actions

  const requestPermission = useCallback(async () => {
    const state = await api.requestMediaPermission().catch(() => null);
    if (!state) return;
    setPermissions(state);
    if (state.readMediaImages || state.readExternalStorage) {
      notify("Media access granted");
      void refreshPhotos();
    }
  }, [notify, refreshPhotos]);

  const openSystemSettings = useCallback(async () => {
    await api.openAppSettings().catch(() => undefined);
  }, []);

  const addAccount = useCallback(async () => {
    setConnectBusy(true);
    try {
      const start = await api.oauthStart();
      await api.openExternal(start.url);
      notify(
        'Sign-in opened in Chrome. If Google says "Access blocked", add gphoto://callback to the OAuth client redirect URIs.',
      );
    } catch (err) {
      setConnectBusy(false);
      notify(String(err));
    }
  }, [notify]);

  const disconnect = useCallback(
    async (account: Account) => {
      if (!window.confirm("Disconnect " + account.email + "?")) return;
      try {
        await api.disconnectAccount(account.id);
        setAccounts(await api.listAccounts());
        notify(account.email + " disconnected");
        void refreshPhotos();
      } catch (err) {
        notify(String(err));
      }
    },
    [notify, refreshPhotos],
  );

  const checkUpdate = useCallback(async () => {
    setCheckingUpdate(true);
    try {
      const info = await api.checkForUpdate();
      setUpdate(info);
      notify(
        info.updateAvailable
          ? "Update available: v" + info.latestVersion
          : "GPhoto is up to date",
      );
    } catch (err) {
      notify(String(err));
    } finally {
      setCheckingUpdate(false);
    }
  }, [notify]);

  const installUpdate = useCallback(async () => {
    if (!update || !update.updateAvailable) return;
    setInstalling(true);
    setDownloaded(0);
    try {
      const unlisten = await api.onDownloadProgress((progress) => {
        setDownloaded(progress.percent);
      });
      const path = await api.downloadUpdate(update.assetUrl, update.assetName || "gphoto.apk");
      unlisten();

      await api.installUpdate(path);
      notify("Downloaded " + Math.round(downloaded) + "% - opening the installer");
    } catch (err) {
      notify(String(err));
    } finally {
      setInstalling(false);
    }
  }, [appInfo, downloaded, notify, update]);

  const runBackup = useCallback(async () => {
    setBackupBusy(true);
    try {
      const result = await api.backupAll();
      setSummary(result);
      notify(
        result.uploaded + " uploaded, " + result.alreadyBackedUp + " already backed up",
      );
      void refreshPhotos();
    } catch (err) {
      notify(String(err));
    } finally {
      setBackupBusy(false);
    }
  }, [notify, refreshPhotos]);

  const removePhoto = useCallback(
    async (photo: Photo) => {
      if (!window.confirm("Delete " + photo.name + "?")) return;
      try {
        await api.deletePhoto(photo);
        setLightboxIndex(null);
        notify("Deleted " + photo.name);
        void refreshPhotos();
      } catch (err) {
        notify(String(err));
      }
    },
    [notify, refreshPhotos],
  );

  const downloadPhoto = useCallback(
    async (photo: Photo) => {
      try {
        const path = await api.downloadPhoto(photo.id);
        notify("Saved to " + path);
      } catch (err) {
        notify(String(err));
      }
    },
    [notify],
  );

  const sharePhoto = useCallback(
    async (photo: Photo) => {
      try {
        await api.sharePhoto(photo.id);
      } catch (err) {
        notify(String(err));
      }
    },
    [notify],
  );

  const backupPhoto = useCallback(
    async (photo: Photo) => {
      try {
        const result = await api.backupAll(photo.localPath ? [photo.localPath] : []);
        setSummary(result);
        notify(result.uploaded > 0 ? "Backed up to Drive" : result.results[0]?.message ?? "Nothing to back up");
        void refreshPhotos();
      } catch (err) {
        notify(String(err));
      }
    },
    [notify, refreshPhotos],
  );

  const exportDiagnostics = useCallback(async () => {
    try {
      const content = await api.readStartupDiagnostics();
      if (!content.trim()) {
        notify("No startup diagnostics have been recorded yet");
        return;
      }
      await api.shareStartupDiagnostics(content);
    } catch (err) {
      notify(String(err));
    }
  }, [notify]);

  const saveClientId = useCallback(
    async (value: string, secret: string) => {
      try {
        const config = await api.setConfig(value, secret);
        setClientId(config.clientId ?? value);
        setClientSecret(config.clientSecret ?? "");
        notify("Google OAuth client saved");
      } catch (err) {
        notify(String(err));
      }
    },
    [notify],
  );

  // ------------------------------------------------------------- derived

  const visiblePhotos = useMemo(() => {
    if (filter === "all") return photos;
    if (filter === "device") return photos.filter((photo) => photo.source === "device");
    return photos.filter((photo) => photo.accountId === filter);
  }, [photos, filter]);

  const lightboxPhoto =
    lightboxIndex !== null ? visiblePhotos[lightboxIndex] ?? null : null;

  const driveCount = useMemo(
    () => photos.filter((photo) => photo.source === "drive").length,
    [photos],
  );
  const deviceCount = useMemo(
    () => photos.filter((photo) => photo.source === "device").length,
    [photos],
  );
  const photoCount = driveCount + deviceCount;

  const openAt = (index: number) => setLightboxIndex(index);

  const openPhotoById = (photo: Photo) => {
    const index = visiblePhotos.findIndex((item) => item.id === photo.id);
    setLightboxIndex(index >= 0 ? index : null);
  };

  return (
    <div className="flex h-full w-full flex-col overflow-hidden bg-black">
      <Header
        accountCount={accounts.length}
        badge={syncing ? "syncing" : photoCount + " photos"}
        onOpenAccounts={() => setDrawerOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      <UpdateBanner update={update} onInstall={() => void installUpdate()} />

      <main className="gphoto-scrollbar flex-1 overflow-y-auto">
        {tab === "home" ? (
          <PhotoGrid photos={visiblePhotos} onOpen={openAt} />
        ) : tab === "calendar" ? (
          <CalendarView photos={visiblePhotos} onOpenPhoto={openPhotoById} />
        ) : (
          <BackupView
            photos={visiblePhotos}
            accounts={accounts}
            enabled={backupEnabled}
            busy={backupBusy}
            summary={summary}
            onToggle={(value) => {
              setBackupEnabled(value);
              try {
                window.localStorage.setItem("gphoto.smartBackup", value ? "1" : "0");
              } catch {
                /* ignore */
              }
            }}
            onBackup={() => void runBackup()}
          />
        )}
      </main>

      <BottomNav active={tab} onChange={setTab} />

      {toast ? (
        <div className="pointer-events-none fixed inset-x-0 bottom-[104px] z-[60] flex justify-center px-6">
          <div className="rounded-full border border-white/10 bg-[#1C1C1E]/95 px-4 py-2.5 text-[12.5px] font-medium text-white shadow-pill backdrop-blur-md">
            {toast}
          </div>
        </div>
      ) : null}

      <AccountDrawer
        open={drawerOpen}
        accounts={accounts}
        activeFilter={filter}
        busy={connectBusy}
        onFilterChange={(next) => {
          setFilter(next);
          setDrawerOpen(false);
        }}
        onClose={() => setDrawerOpen(false)}
        onAddAccount={() => void addAccount()}
        onDisconnect={(account) => void disconnect(account)}
      />

      <SettingsSheet
        open={settingsOpen}
        appInfo={appInfo}
        permissions={permissions}
        update={update}
        clientId={clientId}
        clientSecret={clientSecret}
        checking={checkingUpdate}
        onClose={() => setSettingsOpen(false)}
        onCheckUpdate={() => void checkUpdate()}
        onInstallUpdate={() => void installUpdate()}
        onRequestPermission={() => void requestPermission()}
        onOpenSystemSettings={() => void openSystemSettings()}
        onSaveClientId={(value, secret) => void saveClientId(value, secret)}
        onOpenRepo={() => void api.openExternal(REPO_URL + "/releases")}
        onExportDiagnostics={() => void exportDiagnostics()}
      />

      <Lightbox
        photo={lightboxPhoto}
        busy={installing}
        onClose={() => setLightboxIndex(null)}
        onPrev={() =>
          setLightboxIndex((current) =>
            current === null ? null : (current - 1 + visiblePhotos.length) % visiblePhotos.length,
          )
        }
        onNext={() =>
          setLightboxIndex((current) =>
            current === null ? null : (current + 1) % visiblePhotos.length,
          )
        }
        onBackup={() => lightboxPhoto && void backupPhoto(lightboxPhoto)}
        onDownload={() => lightboxPhoto && void downloadPhoto(lightboxPhoto)}
        onShare={() => lightboxPhoto && void sharePhoto(lightboxPhoto)}
        onDelete={() => lightboxPhoto && void removePhoto(lightboxPhoto)}
      />

      {installing ? (
        <div className="fixed inset-0 z-[70] flex items-center justify-center bg-black/70">
          <div className="w-64 rounded-2xl border border-white/10 bg-[#161618] p-5 text-center">
            <RefreshIcon className="mx-auto h-6 w-6 animate-spin text-[#22D3EE]" />
            <p className="mt-3 text-[13px] font-semibold text-white">Downloading update</p>
            <p className="mt-1 text-[12px] text-[#8E8E93]">{Math.round(downloaded)}%</p>
            <div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-white/10">
              <div
                className="h-full rounded-full bg-gradient-to-r from-[#6366F1] to-[#22D3EE]"
                style={{ width: Math.min(100, downloaded) + "%" }}
              />
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
