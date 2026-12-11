import { DriveIcon, PhoneIcon } from "@/components/Icons";
import PhotoThumb from "@/components/PhotoThumb";
import { cn, groupPhotos } from "@/lib/format";
import type { Photo } from "@/types";

interface PhotoGridProps {
  photos: Photo[];
  onOpen: (index: number) => void;
}

function SourceBadge({ source }: { source: Photo["source"] }) {
  const isDevice = source === "device";
  return (
    <span
      className={cn(
        "absolute bottom-1.5 left-1.5 flex h-[18px] w-[18px] items-center justify-center rounded-full bg-black/55 backdrop-blur-sm",
        isDevice ? "text-[#8E8E93]" : "text-[#22D3EE]",
      )}
    >
      {isDevice ? (
        <PhoneIcon className="h-[11px] w-[11px]" />
      ) : (
        <DriveIcon className="h-[11px] w-[11px]" />
      )}
    </span>
  );
}

export default function PhotoGrid({ photos, onOpen }: PhotoGridProps) {
  if (photos.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center px-8 py-24 text-center">
        <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-[#161618]">
          <PhoneIcon className="h-6 w-6 text-[#3A3A3C]" />
        </div>
        <p className="mt-4 text-[15px] font-semibold text-white">No photos yet</p>
        <p className="mt-1.5 text-[13px] leading-relaxed text-[#8E8E93]">
          Connect a Google Drive account or grant media access to fill your timeline.
        </p>
      </div>
    );
  }

  const groups = groupPhotos(photos);
  let index = -1;

  return (
    <div className="px-4 pb-32">
      {groups.map((group) => (
        <section key={group.label} className="mb-6">
          <h2 className="mb-2.5 px-0.5 text-[13px] font-semibold uppercase tracking-[0.12em] text-[#8E8E93]">
            {group.label}
          </h2>
          <div className="grid grid-cols-4 gap-2">
            {group.photos.map((photo) => {
              index += 1;
              const current = index;
              return (
                <button
                  key={photo.id}
                  type="button"
                  onClick={() => onOpen(current)}
                  className="relative aspect-[3/4] overflow-hidden rounded-2xl bg-[#161618] transition active:scale-[0.97]"
                >
                  <PhotoThumb photo={photo} />
                  <SourceBadge source={photo.source} />
                </button>
              );
            })}
          </div>
        </section>
      ))}
    </div>
  );
}
