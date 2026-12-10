export interface SavedPlayback {
  titleId: string;
  positionSec: number;
  durationSec: number;
  completed: boolean;
  updatedAt: number;
}

const STORAGE_KEY = "marquee.player.progress.v1";

function isSavedPlayback(value: unknown): value is SavedPlayback {
  if (typeof value !== "object" || value === null) return false;
  const record = value as Record<string, unknown>;
  return (
    typeof record.titleId === "string" &&
    typeof record.positionSec === "number" &&
    typeof record.durationSec === "number" &&
    typeof record.completed === "boolean" &&
    typeof record.updatedAt === "number"
  );
}

function readAll(): Record<string, SavedPlayback> {
  if (typeof localStorage === "undefined") return {};
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null) return {};
    const result: Record<string, SavedPlayback> = {};
    for (const [key, value] of Object.entries(parsed)) {
      if (isSavedPlayback(value)) result[key] = value;
    }
    return result;
  } catch {
    return {};
  }
}

export function readPlaybackProgress(titleId: string): SavedPlayback | null {
  return readAll()[titleId] ?? null;
}

export function savePlaybackProgress(entry: SavedPlayback): void {
  if (typeof localStorage === "undefined") return;
  const durationSec = Math.max(0, entry.durationSec);
  const current = readAll();
  current[entry.titleId] = {
    ...entry,
    positionSec: durationSec > 0
      ? Math.min(durationSec, Math.max(0, entry.positionSec))
      : Math.max(0, entry.positionSec),
    durationSec,
    updatedAt: Math.floor(Date.now() / 1000),
  };
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(current));
  } catch {
    // Storage can be full or blocked; playback continues without a local save.
  }
}

export function savedPlaybackEntries(): SavedPlayback[] {
  return Object.values(readAll());
}

export function clearPlaybackProgress(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.removeItem(STORAGE_KEY);
  } catch {
    // A blocked store has nothing to clear.
  }
}
