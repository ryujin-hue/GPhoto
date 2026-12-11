import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { fullPhotoSrc } from "@/lib/thumbnails";
import {
  CloseIcon,
  CloudUploadIcon,
  DownloadIcon,
  DriveIcon,
  PhoneIcon,
  ShareIcon,
  TrashIcon,
} from "@/components/Icons";
import { cn } from "@/lib/format";
import type { Photo } from "@/types";

interface LightboxProps {
  photo: Photo | null;
  onClose: () => void;
  onPrev: () => void;
  onNext: () => void;
  onBackup: () => void;
  onDownload: () => void;
  onShare: () => void;
  onDelete: () => void;
  busy: boolean;
}

interface Point {
  x: number;
  y: number;
}

export default function Lightbox({
  photo,
  onClose,
  onPrev,
  onNext,
  onBackup,
  onDownload,
  onShare,
  onDelete,
  busy,
}: LightboxProps) {
  const [scale, setScale] = useState(1);
  const [offset, setOffset] = useState<Point>({ x: 0, y: 0 });
  const pointers = useRef<Map<number, Point>>(new Map());
  const startDistance = useRef<number | null>(null);
  const startScale = useRef(1);
  const swipeStart = useRef<Point | null>(null);
  const lastTap = useRef(0);
  const [src, setSrc] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    setScale(1);
    setOffset({ x: 0, y: 0 });
  }, [photo?.id]);

  // The lightbox is the only place that loads the full-resolution image.
  useEffect(() => {
    if (!photo) return;
    let cancelled = false;
    setSrc(null);
    setLoading(true);
    void fullPhotoSrc(photo)
      .then((value) => {
        if (!cancelled) setSrc(value);
      })
      .catch(() => undefined)
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [photo?.id]);

  useEffect(() => {
    if (!photo) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
      if (event.key === "ArrowLeft") onPrev();
      if (event.key === "ArrowRight") onNext();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [photo, onClose, onPrev, onNext]);

  const distance = () => {
    const points = Array.from(pointers.current.values());
    if (points.length < 2) return 0;
    const dx = points[0].x - points[1].x;
    const dy = points[0].y - points[1].y;
    return Math.sqrt(dx * dx + dy * dy);
  };

  const onPointerDown = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (pointers.current.size === 2) {
      startDistance.current = distance();
      startScale.current = scale;
    } else if (pointers.current.size === 1) {
      swipeStart.current = { x: event.clientX, y: event.clientY };
    }
    (event.target as HTMLElement).setPointerCapture?.(event.pointerId);
  }, [scale]);

  const onPointerMove = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    if (!pointers.current.has(event.pointerId)) return;
    pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });

    if (pointers.current.size >= 2 && startDistance.current) {
      const next = startScale.current * (distance() / startDistance.current);
      setScale(Math.min(4, Math.max(1, next)));
      return;
    }

    if (pointers.current.size === 1 && scale > 1 && swipeStart.current) {
      setOffset({
        x: offset.x + (event.clientX - swipeStart.current.x),
        y: offset.y + (event.clientY - swipeStart.current.y),
      });
      swipeStart.current = { x: event.clientX, y: event.clientY };
    }
  }, [offset, scale]);

  const onPointerUp = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    pointers.current.delete(event.pointerId);
    if (pointers.current.size < 2) {
      startDistance.current = null;
    }

    if (pointers.current.size === 0 && swipeStart.current && scale === 1) {
      const dx = event.clientX - swipeStart.current.x;
      const dy = event.clientY - swipeStart.current.y;
      if (Math.abs(dx) > 70 && Math.abs(dx) > Math.abs(dy) * 1.4) {
        if (dx < 0) onNext();
        else onPrev();
      }
      swipeStart.current = null;
    }
  }, [onNext, onPrev, scale]);

  const onDoubleClick = useCallback(() => {
    const now = Date.now();
    if (now - lastTap.current < 300) {
      setScale((current) => (current > 1 ? 1 : 2.5));
      if (scale > 1) setOffset({ x: 0, y: 0 });
      lastTap.current = 0;
    } else {
      lastTap.current = now;
    }
  }, [scale]);

  if (!photo) return null;

  const isDevice = photo.source === "device";

  return (
    <div className="fixed inset-0 z-50 bg-black">
      <div
        className="absolute inset-0 flex items-center justify-center overflow-hidden"
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        onDoubleClick={onDoubleClick}
      >
        <div
          className="flex h-full w-full items-center justify-center"
          style={{
            transform:
              "translate(" + offset.x + "px, " + offset.y + "px) scale(" + scale + ")",
            transition: pointers.current.size ? "none" : "transform 160ms ease-out",
          }}
        >
          {src ? (
            <img
              src={src}
              alt={photo.name}
              draggable={false}
              className="max-h-full max-w-full object-contain"
            />
          ) : loading ? (
            <div className="h-40 w-40 animate-pulse rounded-2xl bg-[#161618]" />
          ) : (
            <div className="flex h-40 w-40 items-center justify-center rounded-2xl bg-[#161618]">
              {isDevice ? (
                <PhoneIcon className="h-7 w-7 text-[#3A3A3C]" />
              ) : (
                <DriveIcon className="h-7 w-7 text-[#3A3A3C]" />
              )}
            </div>
          )}
        </div>
      </div>

      <div className="gphoto-safe-top pointer-events-none absolute inset-x-0 top-0 flex items-start justify-between bg-gradient-to-b from-black/85 to-transparent px-4 pb-8 pt-4">
        <div className="pointer-events-auto min-w-0">
          <div className="flex items-center gap-2">
            <span
              className={cn(
                "flex items-center gap-1.5 rounded-full bg-white/10 px-2.5 py-1 text-[11px] font-semibold backdrop-blur-md",
                isDevice ? "text-[#8E8E93]" : "text-[#22D3EE]",
              )}
            >
              {isDevice ? (
                <PhoneIcon className="h-[12px] w-[12px]" />
              ) : (
                <DriveIcon className="h-[12px] w-[12px]" />
              )}
              {isDevice ? "Device" : "Drive: " + (photo.accountEmail ?? "")}
            </span>
          </div>
          <p className="mt-2 truncate text-[13px] font-medium text-white">{photo.name}</p>
        </div>
        <button
          type="button"
          onClick={onClose}
          aria-label="Close"
          className="pointer-events-auto flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-white/10 text-white backdrop-blur-md active:scale-95"
        >
          <CloseIcon className="h-[19px] w-[19px]" />
        </button>
      </div>

      <div className="gphoto-safe-bottom pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/90 to-transparent px-5 pb-6 pt-12">
        <div className="pointer-events-auto flex items-center justify-around rounded-2xl border border-white/10 bg-[#1C1C1E]/80 py-3 backdrop-blur-md">
          <button
            type="button"
            onClick={onBackup}
            disabled={busy || !isDevice}
            className="flex flex-col items-center gap-1 px-3 text-[10.5px] font-medium text-white disabled:opacity-40"
          >
            <CloudUploadIcon className="h-[20px] w-[20px] text-[#22D3EE]" />
            Backup
          </button>
          <button
            type="button"
            onClick={onDownload}
            disabled={busy}
            className="flex flex-col items-center gap-1 px-3 text-[10.5px] font-medium text-white disabled:opacity-40"
          >
            <DownloadIcon className="h-[20px] w-[20px]" />
            Download
          </button>
          <button
            type="button"
            onClick={onShare}
            disabled={busy}
            className="flex flex-col items-center gap-1 px-3 text-[10.5px] font-medium text-white disabled:opacity-40"
          >
            <ShareIcon className="h-[20px] w-[20px]" />
            Share
          </button>
          <button
            type="button"
            onClick={onDelete}
            disabled={busy}
            className="flex flex-col items-center gap-1 px-3 text-[10.5px] font-medium text-white disabled:opacity-40"
          >
            <TrashIcon className="h-[20px] w-[20px] text-[#FF453A]" />
            Delete
          </button>
        </div>
      </div>
    </div>
  );
}
