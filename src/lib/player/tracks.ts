import type { NativeTrack } from "../api";

/**
 * Two tracks can share a label. The first keeps it; later ones add the
 * language and their place in the group. Audio names its channel layout
 * first, so most collisions disappear before the suffix is needed.
 */
export function disambiguateTrackLabels(
  tracks: readonly NativeTrack[],
): string[] {
  const seen = new Map<string, number>();
  return tracks.map((track) => {
    const base = trackBaseLabel(track);
    const count = (seen.get(base) ?? 0) + 1;
    seen.set(base, count);
    if (count === 1) return base;
    const language = track.language.trim();
    return language && language !== "und"
      ? `${base} (${language}-${count})`
      : `${base} (${count})`;
  });
}

function trackBaseLabel(track: NativeTrack): string {
  const label = track.label.trim();
  if (track.kind === "audio" && track.channels) {
    return label ? `${label} ${track.channels}` : track.channels;
  }
  if (label) return label;
  return track.kind === "audio" ? "Audio" : "Subtitle";
}
