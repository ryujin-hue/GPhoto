import { useEffect, useRef, useState } from "react";
import { DriveIcon, PhoneIcon } from "@/components/Icons";
import { gridThumbSrc } from "@/lib/thumbnails";
import type { Photo } from "@/types";

interface PhotoThumbProps {
  photo: Photo;
  className?: string;
  fit?: "cover" | "contain";
}

/**
 * Renders a photo preview for grid and calendar tiles.
 *
 * The first load happens when the tile scrolls near the viewport
 * (IntersectionObserver), through one shared queue that limits parallel
 * fetches. Drive previews arrive as a local file URL from the Rust cache.
 */
export default function PhotoThumb({ photo, className, fit = "cover" }: PhotoThumbProps) {
  const holder = useRef<HTMLDivElement | null>(null);
  const [visible, setVisible] = useState(false);
  const [src, setSrc] = useState<string | null>(photo.thumbnailData ?? null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setSrc(photo.thumbnailData ?? null);
    setFailed(false);
  }, [photo.id, photo.thumbnailData]);

  useEffect(() => {
    if (typeof IntersectionObserver === "undefined") {
      setVisible(true);
      return;
    }
    const element = holder.current;
    if (!element) {
      setVisible(true);
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          setVisible(true);
          observer.disconnect();
        }
      },
      { rootMargin: "320px 0px" },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [photo.id]);

  useEffect(() => {
    if (!visible || src) return;
    let cancelled = false;
    void gridThumbSrc(photo)
      .then((value) => {
        if (cancelled) return;
        if (value) setSrc(value);
        else setFailed(true);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [visible, photo, src]);

  return (
    <div
      ref={holder}
      className={"relative h-full w-full overflow-hidden " + (className ?? "")}
    >
      {src ? (
        <img
          src={src}
          alt={photo.name}
          loading="lazy"
          decoding="async"
          draggable={false}
          className={
            "h-full w-full " + (fit === "cover" ? "object-cover" : "object-contain")
          }
        />
      ) : failed ? (
        <div className="flex h-full w-full items-center justify-center bg-[#161618]">
          {photo.source === "device" ? (
            <PhoneIcon className="h-5 w-5 text-[#3A3A3C]" />
          ) : (
            <DriveIcon className="h-5 w-5 text-[#3A3A3C]" />
          )}
        </div>
      ) : (
        <div className="h-full w-full animate-pulse rounded-2xl bg-[#161618]" />
      )}
    </div>
  );
}
