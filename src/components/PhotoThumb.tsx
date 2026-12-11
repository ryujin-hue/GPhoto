import { useEffect, useState } from "react";
import { deviceThumbnail } from "@/lib/ipc";
import type { Photo } from "@/types";

const cache = new Map<string, string>();

interface PhotoThumbProps {
  photo: Photo;
  className?: string;
  fit?: "cover" | "contain";
}

/**
 * Renders the photo preview. Device photos are decoded lazily by the Rust
 * backend and cached in memory, Drive photos use the Drive thumbnail link.
 */
export default function PhotoThumb({ photo, className, fit = "cover" }: PhotoThumbProps) {
  const [src, setSrc] = useState<string | null>(
    photo.thumbnailData ?? photo.thumbnailUrl ?? null,
  );

  useEffect(() => {
    let cancelled = false;
    if (src) return;

    const run = async () => {
      if (photo.source === "device" && photo.localPath) {
        const cached = cache.get(photo.localPath);
        if (cached) {
          if (!cancelled) setSrc(cached);
          return;
        }
        const data = await deviceThumbnail(photo.localPath).catch(() => null);
        if (data) {
          cache.set(photo.localPath, data);
          if (!cancelled) setSrc(data);
        }
      }
    };

    void run();
    return () => {
      cancelled = true;
    };
  }, [photo, src]);

  if (!src) {
    return <div className={"h-full w-full bg-[#161618] " + (className ?? "")} />;
  }

  return (
    <img
      src={src}
      alt={photo.name}
      loading="lazy"
      decoding="async"
      className={
        "h-full w-full " + (fit === "cover" ? "object-cover" : "object-contain") + " " + (className ?? "")
      }
    />
  );
}
