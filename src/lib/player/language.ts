export type PreferredLanguage = "english" | "spanish";

const ALIASES: Record<PreferredLanguage, readonly string[]> = {
  english: ["en", "eng", "english"],
  spanish: ["es", "spa", "spanish"],
};

/**
 * Language tags arrive as codes ("en-US", "eng") or names ("English"). Only
 * the leading word counts, so "enough" is not English.
 */
export function languageMatches(
  tag: string,
  language: PreferredLanguage,
): boolean {
  const primary = /^[a-z]+/i.exec(tag.trim())?.[0]?.toLowerCase();
  return primary !== undefined && ALIASES[language].includes(primary);
}

export interface AudioTrackLike {
  language?: string | null;
  lang?: string | null;
  name?: string | null;
}

/**
 * The audio track to start with. A manual language choice wins. Otherwise an
 * English track is preferred, which covers episodes that default to a dub or
 * the wrong language. Returns null when nothing matches, so the engine keeps
 * its own default.
 */
export function preferredAudioIndex(
  tracks: readonly AudioTrackLike[],
  choice: string | null,
): number | null {
  if (tracks.length === 0) return null;
  const tagOf = (track: AudioTrackLike): string =>
    track.language ?? track.lang ?? "";
  if (choice !== null) {
    const chosen = tracks.findIndex((track) => tagOf(track) === choice);
    if (chosen >= 0) return chosen;
  }
  const english = tracks.findIndex((track) =>
    languageMatches(tagOf(track), "english"),
  );
  return english >= 0 ? english : null;
}
