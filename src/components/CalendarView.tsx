import { useMemo, useState } from "react";
import { ChevronLeft, ChevronRight } from "@/components/Icons";
import PhotoThumb from "@/components/PhotoThumb";
import { cn, fullDateLabel, monthLabel, photosPerDay } from "@/lib/format";
import type { Photo } from "@/types";

interface CalendarViewProps {
  photos: Photo[];
  onOpenPhoto: (photo: Photo) => void;
}

const WEEKDAYS = ["S", "M", "T", "W", "T", "F", "S"];

export default function CalendarView({ photos, onOpenPhoto }: CalendarViewProps) {
  const now = new Date();
  const [cursor, setCursor] = useState(
    () => new Date(now.getFullYear(), now.getMonth(), 1),
  );
  const [selected, setSelected] = useState<string | null>(null);

  const year = cursor.getFullYear();
  const month = cursor.getMonth();
  const perDay = useMemo(() => photosPerDay(photos), [photos]);

  const cells = useMemo(() => {
    const firstWeekday = new Date(year, month, 1).getDay();
    const daysInMonth = new Date(year, month + 1, 0).getDate();
    const list: Array<number | null> = [];
    for (let i = 0; i < firstWeekday; i += 1) list.push(null);
    for (let day = 1; day <= daysInMonth; day += 1) list.push(day);
    while (list.length % 7 !== 0) list.push(null);
    return list;
  }, [year, month]);

  const shift = (delta: number) => {
    setCursor(new Date(year, month + delta, 1));
    setSelected(null);
  };

  const photoCount = useMemo(() => {
    let count = 0;
    for (const photo of photos) {
      const date = new Date(photo.modifiedAt * 1000);
      if (date.getFullYear() === year && date.getMonth() === month) count += 1;
    }
    return count;
  }, [photos, year, month]);

  return (
    <div className="px-4 pb-32">
      <div className="mb-4 flex items-center justify-between">
        <div>
          <h2 className="text-[17px] font-semibold text-white">{monthLabel(cursor)}</h2>
          <p className="text-[12px] text-[#8E8E93]">
            {photoCount} photo{photoCount === 1 ? "" : "s"}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => shift(-1)}
            aria-label="Previous month"
            className="flex h-9 w-9 items-center justify-center rounded-full bg-[#1C1C1E] text-white active:scale-95"
          >
            <ChevronLeft className="h-[18px] w-[18px]" />
          </button>
          <button
            type="button"
            onClick={() => {
              setCursor(new Date(now.getFullYear(), now.getMonth(), 1));
              setSelected(null);
            }}
            className="rounded-full bg-[#1C1C1E] px-3.5 py-2 text-[12px] font-semibold text-white active:scale-95"
          >
            Today
          </button>
          <button
            type="button"
            onClick={() => shift(1)}
            aria-label="Next month"
            className="flex h-9 w-9 items-center justify-center rounded-full bg-[#1C1C1E] text-white active:scale-95"
          >
            <ChevronRight className="h-[18px] w-[18px]" />
          </button>
        </div>
      </div>

      <div className="mb-1.5 grid grid-cols-7 gap-1.5">
        {WEEKDAYS.map((label, index) => (
          <div
            key={label + index}
            className="py-1 text-center text-[11px] font-semibold uppercase tracking-wide text-[#8E8E93]"
          >
            {label}
          </div>
        ))}
      </div>

      <div className="grid grid-cols-7 gap-1.5">
        {cells.map((day, index) => {
          if (day === null) {
            return <div key={"empty-" + index} className="aspect-square" />;
          }
          const key =
            year +
            "-" +
            String(month + 1).padStart(2, "0") +
            "-" +
            String(day).padStart(2, "0");
          const photo = perDay.get(key);
          const isSelected = selected === key;
          const isToday =
            day === now.getDate() &&
            month === now.getMonth() &&
            year === now.getFullYear();

          return (
            <button
              key={key}
              type="button"
              onClick={() => setSelected(key)}
              onDoubleClick={() => photo && onOpenPhoto(photo)}
              className={cn(
                "relative aspect-square overflow-hidden rounded-xl transition",
                photo ? "bg-[#161618]" : "border border-white/10 bg-transparent",
                isSelected && "shadow-glow ring-1 ring-[#6366F1]",
                isToday && !isSelected && "ring-1 ring-white/25",
              )}
            >
              {photo ? (
                <>
                  <PhotoThumb photo={photo} />
                  <span className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/80 to-transparent px-1 pb-[3px] pt-3 text-[11px] font-semibold text-white">
                    {day}
                  </span>
                </>
              ) : (
                <span
                  className={cn(
                    "absolute inset-x-0 bottom-0 pb-[3px] text-[11px] font-medium",
                    isToday ? "text-white" : "text-[#4A4A4E]",
                  )}
                >
                  {day}
                </span>
              )}
            </button>
          );
        })}
      </div>

      {selected ? (
        <div className="mt-5 flex items-center justify-between rounded-2xl bg-[#161618] px-4 py-3">
          <div>
            <p className="text-[13px] font-semibold text-white">
              {fullDateLabel(new Date(year, month, Number(selected.slice(-2))))}
            </p>
            <p className="text-[11.5px] text-[#8E8E93]">
              {perDay.get(selected)
                ? "Tap Open to view this day"
                : "No photos on this day"}
            </p>
          </div>
          {perDay.get(selected) ? (
            <button
              type="button"
              onClick={() => {
                const photo = perDay.get(selected);
                if (photo) onOpenPhoto(photo);
              }}
              className="rounded-full bg-white px-3.5 py-1.5 text-[12px] font-semibold text-black active:scale-95"
            >
              Open
            </button>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
