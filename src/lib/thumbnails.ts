import { convertFileSrc } from "@tauri-apps/api/core";

import { deviceThumbnail, driveThumbnail } from "@/lib/ipc";
import type { Photo } from "@/types";

/** Grid tiles stay small; the lightbox asks for a bigger preview. */
export const GRID_THUMB_SIZE = 400;
export const FULL_THUMB_SIZE = 1600;

/** Keeps the WebView and the Rust side calm while the grid scrolls. */
const MAX_PARALLEL = 5;

let active = 0;
const waiting: Array<() => void> = [];

function acquire(): Promise<void> {
  if (active < MAX_PARALLEL) {
    active += 1;
    return Promise.resolve();
  }
  return new Promise((resolve) => waiting.push(resolve));
}

function release(): void {
  const next = waiting.shift();
  if (next) {
    next();
  } else {
    active -= 1;
  }
}

function queued<T>(task: () => Promise<T>): Promise<T> {
  return acquire()
    .then(task)
    .finally(release);
}

const driveCache = new Map<string, string>();
const deviceCache = new Map<string, string>();
const inflight = new Map<string, Promise<string | null>>();

/** Local device preview as a JPEG data URL, cached in memory. */
export function deviceThumbSrc(path: string, size: number): Promise<string | null> {
  const key = path + "@" + size;
  const hit = deviceCache.get(key);
  if (hit) return Promise.resolve(hit);

  return queued(async () => {
    const cached = deviceCache.get(key);
    if (cached) return cached;
    const data = await deviceThumbnail(path, size).catch(() => null);
    if (data) deviceCache.set(key, data);
    return data;
  });
}

/**
 * Drive preview as a `convertFileSrc` URL of the disk-cached thumbnail.
 * Identical requests share one promise so a tile never loads twice.
 */
export function driveThumbSrc(photo: Photo, size: number): Promise<string | null> {
  const fileId = photo.driveFileId;
  if (!fileId) return Promise.resolve(null);

  const key = photo.accountId + ":" + fileId + "@" + size;
  const hit = driveCache.get(key);
  if (hit) return Promise.resolve(hit);

  const pending = inflight.get(key);
  if (pending) return pending;

  const promise = queued(async () => {
    const cached = driveCache.get(key);
    if (cached) return cached;
    const path = await driveThumbnail(fileId, photo.accountId, size).catch(() => null);
    if (!path) return null;
    const src = convertFileSrc(path);
    driveCache.set(key, src);
    return src;
  }).finally(() => {
    inflight.delete(key);
  });

  inflight.set(key, promise);
  return promise;
}

/** Thumbnail source for a 4-column grid tile or a calendar cell. */
export function gridThumbSrc(photo: Photo): Promise<string | null> {
  if (photo.source === "device") {
    return photo.localPath
      ? deviceThumbSrc(photo.localPath, GRID_THUMB_SIZE)
      : Promise.resolve(null);
  }
  return driveThumbSrc(photo, GRID_THUMB_SIZE);
}

/** Full-size preview for the lightbox. Never used for grid tiles. */
export function fullPhotoSrc(photo: Photo): Promise<string | null> {
  if (photo.source === "device") {
    return photo.localPath
      ? deviceThumbSrc(photo.localPath, FULL_THUMB_SIZE)
      : Promise.resolve(null);
  }
  return driveThumbSrc(photo, FULL_THUMB_SIZE);
}
