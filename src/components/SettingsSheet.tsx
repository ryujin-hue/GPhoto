import { useEffect, useState } from "react";
import { CloseIcon, RefreshIcon, ShieldIcon } from "@/components/Icons";
import { cn } from "@/lib/format";
import type { AppInfo, PermissionState, UpdateInfo } from "@/types";

interface SettingsSheetProps {
  open: boolean;
  appInfo: AppInfo | null;
  permissions: PermissionState | null;
  update: UpdateInfo | null;
  clientId: string;
  clientSecret: string;
  checking: boolean;
  onClose: () => void;
  onCheckUpdate: () => void;
  onInstallUpdate: () => void;
  onRequestPermission: () => void;
  onOpenSystemSettings: () => void;
  onSaveClientId: (clientId: string, clientSecret: string) => void;
  onOpenRepo: () => void;
  onExportDiagnostics: () => void;
}

export default function SettingsSheet({
  open,
  appInfo,
  permissions,
  update,
  clientId,
  clientSecret,
  checking,
  onClose,
  onCheckUpdate,
  onInstallUpdate,
  onRequestPermission,
  onOpenSystemSettings,
  onSaveClientId,
  onOpenRepo,
  onExportDiagnostics,
}: SettingsSheetProps) {
  const [draftClientId, setDraftClientId] = useState(clientId);
  const [draftSecret, setDraftSecret] = useState("");

  useEffect(() => {
    setDraftClientId(clientId);
    setDraftSecret("");
  }, [clientId, open]);

  if (!open) return null;

  const hasMediaAccess = Boolean(
    permissions && (permissions.readMediaImages || permissions.readExternalStorage),
  );

  return (
    <div className="fixed inset-0 z-50 flex items-end justify-center">
      <button
        type="button"
        aria-label="Close"
        onClick={onClose}
        className="absolute inset-0 animate-fade-in bg-black/70 backdrop-blur-[3px]"
      />

      <section className="gphoto-safe-bottom relative max-h-[88%] w-full max-w-lg animate-slide-up overflow-hidden rounded-t-[28px] border-t border-white/10 bg-[#0B0D12]">
        <div className="flex items-center justify-between px-5 pb-1 pt-3">
          <div className="mx-auto h-1 w-10 rounded-full bg-white/20" />
        </div>

        <div className="flex items-center justify-between px-5 pb-2 pt-2">
          <h2 className="text-[19px] font-semibold text-white">Settings</h2>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close"
            className="flex h-9 w-9 items-center justify-center rounded-full bg-[#1C1C1E] text-white active:scale-95"
          >
            <CloseIcon className="h-[18px] w-[18px]" />
          </button>
        </div>

        <div className="gphoto-scrollbar max-h-[74vh] overflow-y-auto px-5 pb-8">
          <div className="gphoto-card mt-2 rounded-2xl p-4">
            <p className="text-[13px] font-semibold text-white">{appInfo?.name ?? "GPhoto"}</p>
            <dl className="mt-2 space-y-1.5 text-[12px]">
              <div className="flex justify-between">
                <dt className="text-[#8E8E93]">Version</dt>
                <dd className="font-medium text-white">v{appInfo?.version ?? "-"}</dd>
              </div>
              <div className="flex justify-between">
                <dt className="text-[#8E8E93]">Package</dt>
                <dd className="font-medium text-white">{appInfo?.identifier ?? "-"}</dd>
              </div>
              <div className="flex justify-between">
                <dt className="text-[#8E8E93]">Platform</dt>
                <dd className="font-medium text-white">{appInfo?.platform ?? "-"}</dd>
              </div>
            </dl>
          </div>

          <div className="mt-4">
            <h3 className="text-[12px] font-semibold uppercase tracking-[0.14em] text-[#8E8E93]">
              Diagnostics
            </h3>
            <div className="gphoto-card mt-2.5 rounded-2xl p-4">
              <p className="text-[11.5px] leading-relaxed text-[#8E8E93]">
                Export startup checkpoints and technical errors to share with support. No photos are included.
              </p>
              <button
                type="button"
                onClick={onExportDiagnostics}
                className="mt-3 w-full rounded-xl bg-[#1C1C1E] py-3 text-[13px] font-semibold text-white active:scale-[0.98]"
              >
                Export startup diagnostics
              </button>
            </div>
          </div>

          <div className="mt-4">
            <h3 className="text-[12px] font-semibold uppercase tracking-[0.14em] text-[#8E8E93]">
              Updates
            </h3>
            <div className="gphoto-card mt-2.5 rounded-2xl p-4">
              <button
                type="button"
                onClick={onCheckUpdate}
                disabled={checking}
                className="flex w-full items-center justify-center gap-2 rounded-xl bg-[#1C1C1E] py-3 text-[13px] font-semibold text-white transition active:scale-[0.98] disabled:opacity-60"
              >
                <RefreshIcon className={cn("h-[17px] w-[17px]", checking && "animate-spin")} />
                {checking ? "Checking..." : "Check for Updates"}
              </button>

              {update ? (
                <div className="mt-3 text-[12px] leading-relaxed text-[#8E8E93]">
                  {update.updateAvailable ? (
                    <>
                      <p className="font-semibold text-white">
                        Version {update.latestVersion} is available
                      </p>
                      <p className="mt-1">Published {update.publishedAt || "recently"}</p>
                      <button
                        type="button"
                        onClick={onInstallUpdate}
                        className="mt-3 w-full rounded-xl bg-gradient-to-r from-[#6366F1] to-[#22D3EE] py-2.5 text-[13px] font-semibold text-black active:scale-[0.98]"
                      >
                        Download and install
                      </button>
                    </>
                  ) : (
                    <p className="text-[#8E8E93]">
                      GPhoto is up to date (v{update.currentVersion}).
                    </p>
                  )}
                </div>
              ) : null}
            </div>
          </div>

          <div className="mt-4">
            <h3 className="text-[12px] font-semibold uppercase tracking-[0.14em] text-[#8E8E93]">
              Storage permissions
            </h3>
            <div className="gphoto-card mt-2.5 rounded-2xl p-4">
              <div className="flex items-center gap-3">
                <div
                  className={cn(
                    "flex h-9 w-9 items-center justify-center rounded-full",
                    hasMediaAccess ? "bg-[#22D3EE]/15 text-[#22D3EE]" : "bg-[#6366F1]/15 text-[#6366F1]",
                  )}
                >
                  <ShieldIcon className="h-[18px] w-[18px]" />
                </div>
                <div className="flex-1">
                  <p className="text-[13px] font-medium text-white">
                    {hasMediaAccess ? "Media access granted" : "Media access needed"}
                  </p>
                  <p className="text-[11px] text-[#8E8E93]">
                    {hasMediaAccess
                      ? "Device photos can be scanned."
                      : "Allow photo access to show local images."}
                  </p>
                </div>
              </div>
              <div className="mt-3 flex gap-2">
                <button
                  type="button"
                  onClick={onRequestPermission}
                  className="flex-1 rounded-xl bg-[#1C1C1E] py-2.5 text-[12.5px] font-semibold text-white active:scale-[0.98]"
                >
                  Grant access
                </button>
                <button
                  type="button"
                  onClick={onOpenSystemSettings}
                  className="flex-1 rounded-xl bg-[#1C1C1E] py-2.5 text-[12.5px] font-semibold text-white active:scale-[0.98]"
                >
                  App settings
                </button>
              </div>
            </div>
          </div>

          <div className="mt-4">
            <h3 className="text-[12px] font-semibold uppercase tracking-[0.14em] text-[#8E8E93]">
              Google OAuth client
            </h3>
            <div className="gphoto-card mt-2.5 rounded-2xl p-4">
              <p className="text-[11.5px] leading-relaxed text-[#8E8E93]">
                Paste the OAuth client ID and secret from the Google Cloud console. Both are
                stored locally on this device.
              </p>
              <input
                value={draftClientId}
                onChange={(event) => setDraftClientId(event.target.value)}
                placeholder="xxxx.apps.googleusercontent.com"
                spellCheck={false}
                autoCapitalize="none"
                autoCorrect="off"
                className="mt-3 w-full rounded-xl border border-white/10 bg-black/60 px-3 py-2.5 text-[12.5px] text-white outline-none placeholder:text-[#4A4A4E] focus:border-[#6366F1]"
              />
              <input
                value={draftSecret}
                onChange={(event) => setDraftSecret(event.target.value)}
                placeholder={clientSecret ? "Saved - type a new secret to replace it" : "G-xxxxxxxx client secret"}
                spellCheck={false}
                autoCapitalize="none"
                autoCorrect="off"
                type="password"
                className="mt-2 w-full rounded-xl border border-white/10 bg-black/60 px-3 py-2.5 text-[12.5px] text-white outline-none placeholder:text-[#4A4A4E] focus:border-[#6366F1]"
              />
              <button
                type="button"
                onClick={() => onSaveClientId(draftClientId, draftSecret)}
                className="mt-2.5 w-full rounded-xl bg-[#1C1C1E] py-2.5 text-[12.5px] font-semibold text-white active:scale-[0.98]"
              >
                Save client
              </button>
            </div>
          </div>

          <button
            type="button"
            onClick={onOpenRepo}
            className="mt-5 w-full rounded-2xl border border-white/10 bg-transparent py-3 text-[13px] font-medium text-[#8E8E93] active:scale-[0.98]"
          >
            View releases on GitHub
          </button>
        </div>
      </section>
    </div>
  );
}
