// Pure update helpers. The Tauri updater plugin owns the network request, the
// signature check and the installer. These keep progress math and release copy
// readable in the page and in the browser preview.

import type { DownloadEvent } from "@tauri-apps/plugin-updater";

import type { UpdateFeedProbe } from "./api";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "current"
  | "available"
  | "downloading"
  | "ready"
  | "installing"
  | "installed"
  | "error";

export type DownloadProgress = {
  received: number;
  total: number | null;
  finished: boolean;
};

export const UPDATE_FEED_MISSING =
  "The update feed could not be read. Check the connection and try again.";

export function initialDownloadProgress(): DownloadProgress {
  return { received: 0, total: null, finished: false };
}

// The updater reports a missing feed as a fetch or JSON error. Both mean the
// same thing here: the configured endpoint has no release for this build.
export function missingReleaseFeed(error: unknown): boolean {
  const text = (error instanceof Error ? error.message : String(error)).toLowerCase();
  return (
    text.includes("valid release json") ||
    text.includes("could not fetch") ||
    text.includes("404") ||
    text.includes("not found")
  );
}

// One durable line for the feed probe. Hosts are allowed; paths, queries,
// headers beyond the two the probe returns, and the body are not, so no URL is
// ever formatted here.
export function describeFeedProbe(probe: UpdateFeedProbe): string {
  if (probe.error) {
    return `Feed probe failed (${probe.error}) after ${probe.elapsedMs} ms.`;
  }
  const parts: string[] = [];
  if (probe.finalHost && probe.finalHost !== probe.endpointHost) {
    parts.push(`${probe.endpointHost} -> ${probe.finalHost}`);
  }
  parts.push(`HTTP ${probe.status ?? "?"}`);
  if (probe.retryAfterSec !== null) parts.push(`Retry-After ${probe.retryAfterSec} s`);
  if (probe.contentType) parts.push(probe.contentType);
  const bytes = formatBytes(probe.bodyBytes);
  parts.push(probe.bodyTruncated ? `${bytes} (truncated)` : bytes);
  if (probe.bodySha256) parts.push(`sha256 ${probe.bodySha256.slice(0, 12)}`);
  parts.push(`${probe.elapsedMs} ms`);
  return `Feed probe: ${parts.join(" · ")}`;
}

export function formatReleaseDate(value?: string): string {
  if (!value) return "";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
  }).format(date);
}

export function releaseNotesExcerpt(body?: string, limit = 280): string {
  const text = (body ?? "")
    .replace(/<[^>]*>/g, " ")
    .replace(/&[a-z]+;/gi, " ")
    .replace(/[*#_`>]/g, "")
    .replace(/\s+/g, " ")
    .trim();
  if (text.length <= limit) return text;
  return `${text.slice(0, limit).trimEnd()}...`;
}

export function trackDownload(
  state: DownloadProgress,
  event: DownloadEvent,
): DownloadProgress {
  if (event.event === "Started") {
    const total = event.data.contentLength;
    return {
      received: 0,
      total: total !== undefined && total > 0 ? total : null,
      finished: false,
    };
  }
  if (event.event === "Progress") {
    return { ...state, received: state.received + Math.max(0, event.data.chunkLength) };
  }
  return { ...state, finished: true };
}

export function downloadPercent(state: DownloadProgress): number | null {
  if (state.finished) return 100;
  if (state.total === null || state.total <= 0) return null;
  return Math.min(100, Math.max(0, Math.round((state.received / state.total) * 100)));
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function downloadLabel(state: DownloadProgress): string {
  const received = formatBytes(state.received);
  if (state.finished) return `Downloaded ${received}.`;
  if (state.total === null || state.total <= 0) return `Downloading ${received}.`;
  const percent = downloadPercent(state);
  return `Downloading ${received} of ${formatBytes(state.total)} (${percent}%).`;
}
