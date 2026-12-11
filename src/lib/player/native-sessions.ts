import { playerNativeClose, type PlaybackPlan } from "../api";

// The server names a native HLS session in its playlist path:
// /native/<32 lowercase hex>/master.m3u8.
const NATIVE_PLAYLIST_PATH = /^\/native\/([0-9a-f]{32})\/master\.m3u8$/;

/**
 * The server native session id a playback URL points at, or null for any
 * other URL (a browser file, a media server transcode or an extension link).
 */
export function nativePlaylistSessionId(
  url: string | null | undefined,
): string | null {
  if (!url) return null;
  let path: string;
  try {
    path = new URL(url, "http://localhost").pathname;
  } catch {
    return null;
  }
  return NATIVE_PLAYLIST_PATH.exec(path)?.[1] ?? null;
}

/**
 * The native HLS sessions one player page has open. The server keeps an
 * encoder process, and one of the caller's stream slots, for every open
 * session, so the page closes them through player_native_close instead of
 * leaving the idle reaper to do it 120 seconds later.
 *
 * A replaced plan keeps its sessions until the next stream actually plays:
 * a failed switch restores the previous plan, which needs its sessions open.
 */
export class NativeSessionTracker {
  private open = new Set<string>();
  private currentPlan = new Set<string>();

  /** Remember every session the plan points at. */
  setPlan(plan: PlaybackPlan | null): void {
    const next = new Set<string>();
    if (plan) {
      for (const variant of plan.variants) {
        const sessionId = nativePlaylistSessionId(variant.url);
        if (sessionId) next.add(sessionId);
      }
      const sessionId = nativePlaylistSessionId(plan.url);
      if (sessionId) next.add(sessionId);
    }
    this.currentPlan = next;
    for (const sessionId of next) this.open.add(sessionId);
  }

  /** A stream from the current plan started: the plans it replaced are done. */
  keepCurrentPlan(): void {
    for (const sessionId of [...this.open]) {
      if (!this.currentPlan.has(sessionId)) this.close(sessionId);
    }
  }

  /** Close one session. Unknown and repeated ids are ignored. */
  close(sessionId: string | null | undefined): void {
    if (!sessionId || !this.open.delete(sessionId)) return;
    this.currentPlan.delete(sessionId);
    void playerNativeClose(sessionId).catch(() => undefined);
  }

  /** Close every session this page opened, for a teardown or a hidden page. */
  closeAll(): void {
    for (const sessionId of [...this.open]) this.close(sessionId);
  }

  hasOpen(): boolean {
    return this.open.size > 0;
  }
}
