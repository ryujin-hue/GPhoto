import type { Account } from "@/types";
import { CloseIcon, DriveIcon, PhoneIcon, PlusIcon } from "@/components/Icons";
import { cn, formatBytes, initials } from "@/lib/format";

export type AccountFilter = "all" | "device" | number;

interface AccountDrawerProps {
  open: boolean;
  accounts: Account[];
  activeFilter: AccountFilter;
  onFilterChange: (filter: AccountFilter) => void;
  onClose: () => void;
  onAddAccount: () => void;
  onDisconnect: (account: Account) => void;
  busy: boolean;
}

function QuotaBar({ used, total }: { used: number; total: number }) {
  const percent = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
  return (
    <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-white/10">
      <div
        className="h-full rounded-full bg-gradient-to-r from-[#6366F1] to-[#22D3EE]"
        style={{ width: percent + "%" }}
      />
    </div>
  );
}

export default function AccountDrawer({
  open,
  accounts,
  activeFilter,
  onFilterChange,
  onClose,
  onAddAccount,
  onDisconnect,
  busy,
}: AccountDrawerProps) {
  if (!open) return null;

  const totalQuota = accounts.reduce((sum, a) => sum + (a.quotaTotal || 0), 0);
  const totalUsed = accounts.reduce((sum, a) => sum + (a.quotaUsed || 0), 0);
  const totalFree = Math.max(totalQuota - totalUsed, 0);
  const percent = totalQuota > 0 ? Math.min(100, (totalUsed / totalQuota) * 100) : 0;

  return (
    <div className="fixed inset-0 z-50 flex justify-end">
      <button
        type="button"
        aria-label="Close"
        onClick={onClose}
        className="absolute inset-0 animate-fade-in bg-black/65 backdrop-blur-[2px]"
      />

      <aside className="relative flex h-full w-[86%] max-w-sm animate-slide-in flex-col border-l border-white/10 bg-[#0B0D12]">
        <div className="gphoto-safe-top flex items-center justify-between px-5 pb-2 pt-5">
          <div>
            <h2 className="text-[19px] font-semibold text-white">Google Drive</h2>
            <p className="text-[12px] text-[#8E8E93]">
              {accounts.length === 0
                ? "No account connected"
                : accounts.length + (accounts.length === 1 ? " account" : " accounts")}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close"
            className="flex h-9 w-9 items-center justify-center rounded-full bg-[#1C1C1E] text-white active:scale-95"
          >
            <CloseIcon className="h-[18px] w-[18px]" />
          </button>
        </div>

        <div className="gphoto-scrollbar flex-1 overflow-y-auto px-5 pb-8">
          <section className="gphoto-card mt-3 rounded-2xl p-4">
            <div className="flex items-baseline justify-between">
              <span className="text-[12px] font-medium uppercase tracking-[0.12em] text-[#8E8E93]">
                Combined storage
              </span>
              <span className="text-[12px] text-[#8E8E93]">
                {formatBytes(totalUsed)} / {formatBytes(totalQuota)}
              </span>
            </div>
            <div className="mt-3 h-2.5 w-full overflow-hidden rounded-full bg-white/10">
              <div
                className="h-full rounded-full bg-gradient-to-r from-[#6366F1] via-[#4EA8F5] to-[#22D3EE]"
                style={{ width: percent + "%" }}
              />
            </div>
            <p className="mt-2.5 text-[13px] font-medium text-white">
              {formatBytes(totalFree)} free across {accounts.length || 0} account
              {accounts.length === 1 ? "" : "s"}
            </p>
          </section>

          <section className="mt-5">
            <h3 className="text-[12px] font-semibold uppercase tracking-[0.14em] text-[#8E8E93]">
              Filters
            </h3>
            <div className="mt-2.5 flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => onFilterChange("all")}
                className={cn(
                  "gphoto-chip rounded-full px-3 py-1.5 text-[12px] font-medium transition",
                  activeFilter === "all" ? "bg-white text-black" : "text-white",
                )}
              >
                All photos
              </button>
              <button
                type="button"
                onClick={() => onFilterChange("device")}
                className={cn(
                  "gphoto-chip flex items-center gap-1.5 rounded-full px-3 py-1.5 text-[12px] font-medium transition",
                  activeFilter === "device" ? "bg-white text-black" : "text-white",
                )}
              >
                <PhoneIcon className="h-[13px] w-[13px]" />
                Device
              </button>
              {accounts.map((account) => (
                <button
                  key={account.id}
                  type="button"
                  onClick={() => onFilterChange(account.id)}
                  className={cn(
                    "gphoto-chip flex items-center gap-1.5 rounded-full px-3 py-1.5 text-[12px] font-medium transition",
                    activeFilter === account.id ? "bg-white text-black" : "text-white",
                  )}
                >
                  <DriveIcon className="h-[13px] w-[13px]" />
                  {initials(account.email)}
                </button>
              ))}
            </div>
          </section>

          <section className="mt-5">
            <h3 className="text-[12px] font-semibold uppercase tracking-[0.14em] text-[#8E8E93]">
              Connected accounts
            </h3>

            {accounts.length === 0 ? (
              <p className="mt-3 text-[13px] leading-relaxed text-[#8E8E93]">
                Connect a Google account to pool its 15 GB of Drive storage into one unified
                gallery.
              </p>
            ) : (
              <ul className="mt-3 space-y-3">
                {accounts.map((account) => (
                  <li key={account.id} className="gphoto-card rounded-2xl p-3.5">
                    <div className="flex items-center gap-3">
                      <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-[#6366F1] to-[#22D3EE] text-[12px] font-bold text-black">
                        {initials(account.email)}
                      </div>
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-[13px] font-semibold text-white">
                          {account.email}
                        </p>
                        <p className="text-[11px] text-[#8E8E93]">
                          {formatBytes(Math.max(account.quotaTotal - account.quotaUsed, 0))} free
                          {" - "}
                          {formatBytes(account.quotaUsed)} used
                        </p>
                      </div>
                      <button
                        type="button"
                        onClick={() => onDisconnect(account)}
                        className="shrink-0 rounded-full bg-[#1C1C1E] px-2.5 py-1 text-[11px] font-medium text-[#8E8E93] transition active:scale-95"
                      >
                        Remove
                      </button>
                    </div>
                    <QuotaBar used={account.quotaUsed} total={account.quotaTotal} />
                  </li>
                ))}
              </ul>
            )}
          </section>

          <button
            type="button"
            onClick={onAddAccount}
            disabled={busy}
            className="mt-5 flex w-full items-center justify-center gap-2 rounded-2xl bg-gradient-to-r from-[#6366F1] to-[#22D3EE] py-3.5 text-[14px] font-semibold text-black transition active:scale-[0.98] disabled:opacity-60"
          >
            <PlusIcon className="h-[18px] w-[18px]" />
            {busy ? "Connecting..." : "Add Google Account"}
          </button>
        </div>
      </aside>
    </div>
  );
}
