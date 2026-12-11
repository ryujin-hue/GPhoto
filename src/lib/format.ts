import type { Photo } from "@/types";

const DAY = 86400000;

export function formatBytes(bytes: number, digits = 1): string {
  if (!bytes || bytes < 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, index);
  return value.toFixed(index === 0 ? 0 : digits) + " " + units[index];
}

export function formatQuota(bytes: number): string {
  return formatBytes(bytes, 0);
}

const WEEKDAYS = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
];

const MONTHS = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

export function monthLabel(date: Date): string {
  return MONTHS[date.getMonth()] + " " + date.getFullYear();
}

export function fullDateLabel(date: Date): string {
  return date.getDate() + " " + MONTHS[date.getMonth()] + " " + date.getFullYear();
}

export function dayKey(timestamp: number): string {
  const date = new Date(timestamp * 1000);
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return date.getFullYear() + "-" + month + "-" + day;
}

/** "Today", "Yesterday", "Friday", "12 March 2025" */
export function groupLabel(timestamp: number): string {
  const date = new Date(timestamp * 1000);
  const today = new Date();
  const startOfToday = new Date(today.getFullYear(), today.getMonth(), today.getDate()).getTime();
  const startOfDate = new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
  const diffDays = Math.round((startOfToday - startOfDate) / DAY);

  if (diffDays === 0) return "Today";
  if (diffDays === 1) return "Yesterday";
  if (diffDays < 7) return WEEKDAYS[date.getDay()];
  if (date.getFullYear() === today.getFullYear()) {
    return date.getDate() + " " + MONTHS[date.getMonth()];
  }
  return date.getDate() + " " + MONTHS[date.getMonth()] + " " + date.getFullYear();
}

export interface PhotoGroup {
  label: string;
  photos: Photo[];
}

export function groupPhotos(photos: Photo[]): PhotoGroup[] {
  const groups: PhotoGroup[] = [];
  let current: PhotoGroup | null = null;
  let currentKey = "";
  for (const photo of photos) {
    const key = groupLabel(photo.modifiedAt);
    if (!current || key !== currentKey) {
      current = { label: key, photos: [] };
      groups.push(current);
      currentKey = key;
    }
    current.photos.push(photo);
  }
  return groups;
}

export function photosPerDay(photos: Photo[]): Map<string, Photo> {
  const map = new Map<string, Photo>();
  for (const photo of photos) {
    const key = dayKey(photo.modifiedAt);
    if (!map.has(key)) map.set(key, photo);
  }
  return map;
}

export function initials(email: string): string {
  const name = email.split("@")[0] ?? "";
  const parts = name.split(/[._-]/).filter(Boolean);
  if (parts.length >= 2) {
    return (parts[0][0] + parts[1][0]).toUpperCase();
  }
  return name.slice(0, 2).toUpperCase() || "G";
}

/** Joins class names, skipping falsy values. */
export function cn(...values: Array<string | false | null | undefined>): string {
  return values.filter(Boolean).join(" ");
}
