/**
 * The detail page unmounts when the player opens. This remembers the season
 * and episode a user picked for a title during the app run, so Back from the
 * player restores the same rows and source query instead of the default
 * next-up season.
 */

export interface DetailSelection {
  season: number;
  episode: number | null;
}

const remembered = new Map<string, DetailSelection>();

/**
 * The source that last played this title. Resume prefers it, then VixSrc,
 * then Aether, then the rest. Like the season memory it lasts one app run:
 * the player's saved progress in the database is the durable record.
 */
const rememberedSources = new Map<string, string>();

export function rememberDetailSelection(
  titleId: string,
  selection: DetailSelection,
): void {
  if (!titleId.trim()) return;
  const season = Math.trunc(selection.season);
  if (!Number.isFinite(season) || season <= 0) return;
  const episode =
    selection.episode !== null && Number.isFinite(selection.episode)
      ? Math.trunc(selection.episode)
      : null;
  remembered.set(titleId, {
    season,
    episode: episode !== null && episode > 0 ? episode : null,
  });
}

export function recallDetailSelection(titleId: string): DetailSelection | null {
  const found = remembered.get(titleId);
  return found ? { ...found } : null;
}

export function forgetDetailSelection(titleId: string): void {
  remembered.delete(titleId);
}

export function rememberResumeSource(titleId: string, sourceLabel: string): void {
  const label = sourceLabel.trim();
  if (!titleId.trim() || !label) return;
  rememberedSources.set(titleId, label);
}

export function recallResumeSource(titleId: string): string | null {
  return rememberedSources.get(titleId) ?? null;
}
