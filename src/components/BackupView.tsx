import { useMemo } from "react";
import { CloudUploadIcon, DriveIcon, SparklesIcon } from "@/components/Icons";
import { cn, formatBytes, initials } from "@/lib/format";
import type { Account, BackupSummary, Photo } from "@/types";

interface BackupViewProps {
  photos: Photo[];
  accounts: Account[];
  enabled: boolean;
  busy: boolean;
  summary: BackupSummary | null;
  onToggle: (value: boolean) => void;
  onBackup: () => void;
}

export default function BackupView({
  photos,
  accounts,
  enabled,
  busy,
  summary,
  onToggle,
  onBackup,
}: BackupViewProps) {
  const devicePhotos = useMemo(
    () => photos.filter((photo) => photo.source === "device"),
    [photos],
  );

  const target = useMemo(() => {
    let best: Account | null = null;
    for (const account of accounts) {
      const free = account.quotaTotal - account.quotaUsed;
      if (!best || free > best.quotaTotal - best.quotaUsed) best = account;
    }
    return best;
  }, [accounts]);

  const pending = Math.max(devicePhotos.length - (summary?.alreadyBackedUp ?? 0), 0);

  return (
    <div className="px-4 pb-32">
      <div className="mb-4 flex items-center gap-2.5">
        <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-[#6366F1] to-[#22D3EE]">
          <SparklesIcon className="h-[18px] w-[18px] text-black" />
        </div>
        <div>
          <h2 className="text-[17px] font-semibold text-white">Smart Backup</h2>
          <p className="text-[12px] text-[#8E8E93]">
            Device photos pushed to your freest Google account
          </p>
        </div>
      </div>

      <section className="gphoto-card rounded-2xl p-4">
        <div className="flex items-center justify-between">
          <div className="pr-4">
            <p className="text-[14px] font-semibold text-white">Automatic backup</p>
            <p className="mt-0.5 text-[12px] leading-relaxed text-[#8E8E93]">
              Uploads new device photos to the account with the most free space.
            </p>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={enabled}
            onClick={() => onToggle(!enabled)}
            className={cn(
              "relative h-[30px] w-[50px] shrink-0 rounded-full transition-colors",
              enabled ? "bg-gradient-to-r from-[#6366F1] to-[#22D3EE]" : "bg-[#2C2C2E]",
            )}
          >
            <span
              className={cn(
                "absolute top-[3px] h-6 w-6 rounded-full bg-white shadow transition-all",
                enabled ? "left-[23px]" : "left-[3px]",
              )}
            />
          </button>
        </div>

        <div className="mt-4 flex items-center gap-3 rounded-xl bg-black/40 p-3">
          {target ? (
            <>
              <div className="flex h-9 w-9 items-center justify-center rounded-full bg-gradient-to-br from-[#6366F1] to-[#22D3EE] text-[12px] font-bold text-black">
                {initials(target.email)}
              </div>
              <div className="min-w-0 flex-1">
                <p className="truncate text-[13px] font-semibold text-white">{target.email}</p>
                <p className="text-[11px] text-[#8E8E93]">
                  {formatBytes(Math.max(target.quotaTotal - target.quotaUsed, 0))} free - target
                  account
                </p>
              </div>
              <DriveIcon className="h-[18px] w-[18px] text-[#22D3EE]" />
            </>
          ) : (
            <p className="flex-1 text-[12.5px] text-[#8E8E93]">
              Connect a Google account to enable Smart Backup.
            </p>
          )}
        </div>

        <div className="mt-4 grid grid-cols-3 gap-2">
          <div className="rounded-xl bg-black/40 px-3 py-2.5">
            <p className="text-[17px] font-bold text-white">{devicePhotos.length}</p>
            <p className="text-[10.5px] uppercase tracking-wide text-[#8E8E93]">On device</p>
          </div>
          <div className="rounded-xl bg-black/40 px-3 py-2.5">
            <p className="text-[17px] font-bold text-white">{summary?.uploaded ?? 0}</p>
            <p className="text-[10.5px] uppercase tracking-wide text-[#8E8E93]">Backed up</p>
          </div>
          <div className="rounded-xl bg-black/40 px-3 py-2.5">
            <p className="text-[17px] font-bold text-white">{pending}</p>
            <p className="text-[10.5px] uppercase tracking-wide text-[#8E8E93]">Pending</p>
          </div>
        </div>

        <button
          type="button"
          onClick={onBackup}
          disabled={busy || accounts.length === 0}
          className="mt-4 flex w-full items-center justify-center gap-2 rounded-xl bg-gradient-to-r from-[#6366F1] to-[#22D3EE] py-3.5 text-[14px] font-semibold text-black transition active:scale-[0.98] disabled:opacity-50"
        >
          <CloudUploadIcon className="h-[18px] w-[18px]" />
          {busy ? "Backing up..." : "Back up now"}
        </button>
      </section>

      {summary && summary.results.length > 0 ? (
        <section className="mt-4">
          <h3 className="mb-2.5 px-0.5 text-[12px] font-semibold uppercase tracking-[0.14em] text-[#8E8E93]">
            Last run
          </h3>
          <ul className="space-y-2">
            {summary.results.slice(0, 12).map((result) => (
              <li
                key={result.localPath}
                className="flex items-center justify-between rounded-xl bg-[#161618] px-3.5 py-2.5"
              >
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[12.5px] font-medium text-white">{result.fileName}</p>
                  <p className="text-[11px] text-[#8E8E93]">{result.message}</p>
                </div>
                <span
                  className={cn(
                    "ml-3 shrink-0 rounded-full px-2 py-0.5 text-[10.5px] font-semibold",
                    result.skipped
                      ? "bg-white/10 text-[#8E8E93]"
                      : result.message === "Backed up"
                        ? "bg-[#22D3EE]/15 text-[#22D3EE]"
                        : "bg-[#6366F1]/15 text-[#6366F1]",
                  )}
                >
                  {result.skipped ? "Done" : result.message === "Backed up" ? "Uploaded" : "Failed"}
                </span>
              </li>
            ))}
          </ul>
          {summary.results.length > 12 ? (
            <p className="mt-2 px-1 text-[11.5px] text-[#8E8E93]">
              + {summary.results.length - 12} more
            </p>
          ) : null}
        </section>
      ) : null}
    </div>
  );
}
