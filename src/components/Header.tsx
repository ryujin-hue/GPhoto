import { CloudIcon, GearIcon } from "@/components/Icons";

interface HeaderProps {
  onOpenAccounts: () => void;
  onOpenSettings: () => void;
  accountCount: number;
  badge?: string | null;
}

export default function Header({
  onOpenAccounts,
  onOpenSettings,
  accountCount,
  badge,
}: HeaderProps) {
  return (
    <header className="gphoto-safe-top sticky top-0 z-30 bg-black/85 backdrop-blur-xl">
      <div className="flex items-center justify-between px-5 pb-3 pt-4">
        <div className="flex items-baseline gap-2">
          <h1 className="text-[26px] font-bold leading-none tracking-tight text-white">
            GPhoto
          </h1>
          {badge ? (
            <span className="text-[11px] font-medium uppercase tracking-[0.14em] text-[#8E8E93]">
              {badge}
            </span>
          ) : null}
        </div>

        <div className="flex items-center gap-2.5">
          <button
            type="button"
            onClick={onOpenAccounts}
            aria-label="Google accounts and storage"
            className="relative flex h-10 w-10 items-center justify-center rounded-full bg-[#1C1C1E] text-white transition active:scale-95"
          >
            <CloudIcon className="h-[21px] w-[21px]" />
            {accountCount > 0 ? (
              <span className="absolute -right-0.5 -top-0.5 flex h-[17px] min-w-[17px] items-center justify-center rounded-full bg-gradient-to-br from-[#6366F1] to-[#22D3EE] px-1 text-[10px] font-bold text-black">
                {accountCount}
              </span>
            ) : null}
          </button>

          <button
            type="button"
            onClick={onOpenSettings}
            aria-label="Settings"
            className="flex h-10 w-10 items-center justify-center rounded-full bg-[#1C1C1E] text-white transition active:scale-95"
          >
            <GearIcon className="h-[21px] w-[21px]" />
          </button>
        </div>
      </div>
    </header>
  );
}
