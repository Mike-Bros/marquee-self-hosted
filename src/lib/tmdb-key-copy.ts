import type { TmdbKeyResult } from "./api";

/**
 * Honest TMDB key copy. The server result is the only state these helpers
 * read: `demoMode` says whether any usable key remains, `keyPresent` says
 * whether one is available, and `keyKind` names its shape. Nothing here
 * assumes that a cleared caller key means the demo catalogue, because a
 * deployment default can still serve live data.
 */

/** Copy after a Save. A validated key leaves demo mode. */
export function saveKeyMessage(result: TmdbKeyResult): string {
  return result.demoMode
    ? "The key was saved, but TMDB is not usable yet. Check the key and try Test."
    : "Key saved. Live data is now on.";
}

/** Copy after a Clear. */
export function clearKeyMessage(result: TmdbKeyResult): string {
  return result.demoMode
    ? "Key cleared. Using the demo catalogue."
    : "Key cleared. Live TMDB data stays available from the deployment key.";
}

/** One announcement for both Save and Clear. */
export function keyResultAnnouncement(result: TmdbKeyResult): string {
  if (result.demoMode) return "Using the demo catalogue.";
  if (result.keyPresent) return "Live TMDB data is available.";
  return "TMDB key is not set.";
}
