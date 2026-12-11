import { CalendarIcon, HomeIcon, SparklesIcon } from "@/components/Icons";
import { cn } from "@/lib/format";
import type { TabKey } from "@/types";

interface BottomNavProps {
  active: TabKey;
  onChange: (tab: TabKey) => void;
}

const ITEMS: Array<{
  key: TabKey;
  label: string;
  icon: (props: { className?: string }) => JSX.Element;
}> = [
  { key: "home", label: "Home", icon: HomeIcon },
  { key: "calendar", label: "Calendar", icon: CalendarIcon },
  { key: "backup", label: "Smart Backup", icon: SparklesIcon },
];

export default function BottomNav({ active, onChange }: BottomNavProps) {
  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-0 z-40 flex justify-center pb-[calc(env(safe-area-inset-bottom)+18px)]">
      <nav className="pointer-events-auto flex items-center gap-1 rounded-full border border-white/10 bg-[#1C1C1E]/85 px-2 py-2 shadow-pill backdrop-blur-md">
        {ITEMS.map((item) => {
          const Icon = item.icon;
          const isActive = item.key === active;
          return (
            <button
              key={item.key}
              type="button"
              onClick={() => onChange(item.key)}
              aria-label={item.label}
              aria-current={isActive}
              className={cn(
                "flex h-11 w-14 items-center justify-center rounded-full transition-all duration-200",
                isActive
                  ? "bg-white/10 text-white shadow-glow"
                  : "text-[#8E8E93] active:scale-95",
              )}
            >
              <Icon className={cn("h-[22px] w-[22px]", isActive && "drop-shadow-[0_0_6px_rgba(99,102,241,0.8)]")} />
            </button>
          );
        })}
      </nav>
    </div>
  );
}
