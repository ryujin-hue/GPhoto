import { useState } from "react";
import { RefreshIcon } from "@/components/Icons";
import { formatBytes } from "@/lib/format";
import type { UpdateInfo } from "@/types";

interface UpdateBannerProps {
  update: UpdateInfo | null;
  onInstall: () => void;
}

export default function UpdateBanner({ update, onInstall }: UpdateBannerProps) {
  const [dismissed, setDismissed] = useState(false);

  if (!update || !update.updateAvailable || dismissed) return null;

  return (
    <div className="mx-4 mb-3 overflow-hidden rounded-2xl border border-white/10 bg-gradient-to-br from-[#1B1D3A] to-[#101820] px-4 py-3">
      <div className="flex items-center gap-3">
        <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-[#6366F1] to-[#22D3EE]">
          <RefreshIcon className="h-[18px] w-[18px] text-black" />
        </div>
        <div className="min-w-0 flex-1">
          <p className="text-[13px] font-semibold text-white">
            Update available - v{update.latestVersion}
          </p>
          <p className="truncate text-[11px] text-[#8E8E93]">
            Current v{update.currentVersion}
            {update.assetSize ? " - " + formatBytes(update.assetSize) : ""}
          </p>
        </div>
        <button
          type="button"
          onClick={onInstall}
          className="shrink-0 rounded-full bg-white px-3.5 py-1.5 text-[12px] font-semibold text-black transition active:scale-95"
        >
          Update
        </button>
        <button
          type="button"
          onClick={() => setDismissed(true)}
          aria-label="Dismiss"
          className="shrink-0 text-[13px] text-[#8E8E93]"
        >
          Later
        </button>
      </div>
    </div>
  );
}
