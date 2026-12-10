/**
 * Honest quality labels for source playback.
 *
 * A P-Stream row carries one free-form label from its pack. It may name a
 * resolution ("1080P"), a resolution pair ("1056x800"), a mirror ("Nebula") or
 * nothing at all. This module reads a quality only when the label states one.
 * It never invents one. The preference order mirrors Rust
 * `pick_default_variant`.
 */

export type QualityPreference = "auto" | "4k" | "1080p" | "720p" | "480p";

export interface QualityToken {
  /** Short badge form: 4K, 1080P, 800P, 720P or 480P. */
  label: string;
  /** Nominal height in pixels. */
  height: number;
}

export interface SourceQualityRow {
  streamIndex: number;
  kind: string;
  qualityLabel?: string;
  verifyState?: "checking" | "alive" | "unknown" | "dead";
}

function tokenForHeight(height: number): QualityToken | null {
  if (height < 144 || height > 4320) return null;
  return {
    label: height >= 2160 ? "4K" : `${height}P`,
    height,
  };
}

/**
 * The resolution a label states, or null when it states none. A pack may name
 * 4K, a height with a p suffix, or a width by height pair. All three are read;
 * a mirror name is not.
 */
export function qualityToken(
  label: string | null | undefined,
): QualityToken | null {
  const text = label?.trim();
  if (!text) return null;
  if (/(^|[^a-z0-9])4k([^a-z0-9]|$)/i.test(text)) {
    return { label: "4K", height: 2160 };
  }
  const pair = /(\d{3,4})\s*[x×]\s*(\d{3,4})/i.exec(text);
  if (pair) {
    const token = tokenForHeight(Number(pair[2]));
    if (token) return token;
  }
  const labelled = /(^|[^0-9])(\d{3,4})\s*p\b/i.exec(text);
  if (labelled) {
    return tokenForHeight(Number(labelled[2]));
  }
  return null;
}

export function sourceVerifyRank(
  state: SourceQualityRow["verifyState"],
): number {
  if (state === "alive") return 0;
  if (state === "checking") return 1;
  if (state === "unknown") return 2;
  return 3;
}

function heightOf(row: SourceQualityRow): number {
  return qualityToken(row.qualityLabel)?.height ?? 0;
}

function ceilingFor(quality: QualityPreference): number {
  if (quality === "4k") return Number.POSITIVE_INFINITY;
  if (quality === "720p") return 720;
  if (quality === "480p") return 480;
  return 1080;
}

/**
 * The row a saved quality preference points at. A manual pick wins whenever
 * that row is still listed. Otherwise this mirrors Rust `pick_default_variant`:
 * the best row at or below the ceiling, else the smallest row above it, else
 * the first row.
 */
export function preferredSourceRow<T extends SourceQualityRow>(
  rows: readonly T[],
  quality: QualityPreference,
  manualStreamIndex: number | null = null,
): T | null {
  if (manualStreamIndex !== null) {
    const manual = rows.find((row) => row.streamIndex === manualStreamIndex);
    if (manual) return manual;
  }
  if (rows.length === 0) return null;
  if (quality === "4k") {
    return rows.reduce((best, row) =>
      heightOf(row) > heightOf(best) ? row : best,
    );
  }
  const ceiling = ceilingFor(quality);
  const atOrBelow = rows.filter((row) => {
    const height = heightOf(row);
    return height > 0 && height <= ceiling;
  });
  if (atOrBelow.length > 0) {
    return atOrBelow.reduce((best, row) =>
      heightOf(row) > heightOf(best) ? row : best,
    );
  }
  const above = rows.filter((row) => heightOf(row) > 0);
  if (above.length > 0) {
    return above.reduce((best, row) =>
      heightOf(row) < heightOf(best) ? row : best,
    );
  }
  return rows[0] ?? null;
}

/**
 * Alive rows first, then the saved quality preference, then pack order. Dead
 * rows are hidden by the caller. A row with no stated quality sits between a
 * known row under the ceiling and a known row over it.
 */
export function orderSourceRows<T extends SourceQualityRow>(
  rows: readonly T[],
  quality: QualityPreference,
): T[] {
  const ceiling = ceilingFor(quality);
  const score = (row: T): number => {
    const height = heightOf(row);
    if (height === 0) return 0;
    if (height <= ceiling) return 2 + height / 100000;
    // Nothing fits the ceiling: the smallest row above it is the preference.
    return 1 - height / 100000;
  };
  return [...rows].sort(
    (left, right) =>
      sourceVerifyRank(left.verifyState) -
        sourceVerifyRank(right.verifyState) ||
      score(right) - score(left) ||
      left.streamIndex - right.streamIndex,
  );
}

/** The short badge for the playing row. Never a source name, never a bare Q. */
export function sourceQualityBadge(row: SourceQualityRow | null): string {
  const token = qualityToken(row?.qualityLabel);
  if (token) return token.label;
  if (row) return row.kind.toUpperCase();
  return "AUTO";
}

/** Row title: the extension once, then the pack label. */
export function sourceRowTitle(
  extensionName: string,
  row: SourceQualityRow,
): string {
  const name = extensionName.trim();
  const raw = row.qualityLabel?.trim() ?? "";
  if (!raw) {
    return name ? `${name} ${row.kind.toUpperCase()}` : row.kind.toUpperCase();
  }
  if (!name || raw.toLowerCase().includes(name.toLowerCase())) return raw;
  return `${name} ${raw}`;
}

/** Plain answer for a list that has nothing to choose between. */
export function sourceQualityHint(rows: readonly SourceQualityRow[]): string {
  if (rows.length === 0) return "";
  const variants = qualityVariants(rows);
  if (variants.length === 1) {
    return "This source has one quality.";
  }
  return "";
}

// The picker learns the catalogue kind from Rust's resolve answer. Keep it by
// title id so the player's fallback uses the same order as the picker.
const animeTitles = new Set<string>();

export function rememberAnimeTitle(titleId: string, anime: boolean): void {
  if (anime) animeTitles.add(titleId);
  else animeTitles.delete(titleId);
}

export function animeTitleFor(titleId: string): boolean {
  return animeTitles.has(titleId);
}

/** Package ids, not names. The same ids Rust uses for source ranking. */
export const DEFAULT_PREFERRED_SOURCE_IDS = [
  "app.marquee.vixsrc",
  "app.marquee.aether",
] as const;
export const ANIME_PREFERRED_SOURCE_IDS = [
  "app.marquee.anikoto",
  "app.marquee.hianime",
] as const;

export function packageRank(id: string, anime: boolean): number {
  const preferred: readonly string[] = anime
    ? ANIME_PREFERRED_SOURCE_IDS
    : DEFAULT_PREFERRED_SOURCE_IDS;
  const at = preferred.indexOf(id);
  return at >= 0 ? at : preferred.length;
}

export interface AutoplayRow extends SourceQualityRow {
  extensionId: string;
  needsProxy?: boolean;
}

type VerifyState = NonNullable<SourceQualityRow["verifyState"]>;

/** Mirrors Rust `AutoplayCandidate::dubious_rank`. */
export function dubiousRank(row: AutoplayRow, anime: boolean): 0 | 1 | 2 {
  if (row.verifyState === "dead") return 2;
  if (
    row.needsProxy === true &&
    row.verifyState === "unknown" &&
    packageRank(row.extensionId, anime) >= 2
  ) {
    return 1;
  }
  return 0;
}

/**
 * Autoplay chooses a package before a row. Anime leads with AniKoto and
 * HiAnime; shows and films keep VixSrc then Aether. Inside one package an
 * alive row beats an unanswered row, and a saved quality breaks the tie.
 * Link-only and unchecked proxied rows stay listed but are tried last.
 */
export function pickAutoplayRow<T extends AutoplayRow>(
  rows: readonly T[],
  anime: boolean,
  quality: QualityPreference,
): T | null {
  const states: VerifyState[] = ["alive", "unknown", "checking"];
  for (let rank = 0; rank <= 2; rank += 1) {
    const packages: string[] = [];
    for (const row of rows) {
      if (dubiousRank(row, anime) !== rank) continue;
      if (!packages.includes(row.extensionId)) packages.push(row.extensionId);
    }
    const order = new Map(packages.map((id, index) => [id, index]));
    packages.sort(
      (left, right) =>
        packageRank(left, anime) - packageRank(right, anime) ||
        (order.get(left) ?? 0) - (order.get(right) ?? 0),
    );
    for (const id of packages) {
      for (const state of states) {
        const bucket = rows.filter(
          (row) =>
            row.extensionId === id &&
            row.verifyState === state &&
            dubiousRank(row, anime) === rank,
        );
        if (bucket.length === 0) continue;
        const picked = preferredSourceRow(bucket, quality);
        if (picked) return picked;
      }
    }
  }
  return null;
}

export interface QualityVariant<T extends SourceQualityRow> {
  /** An honest height or the row kind. Never a server or mirror name. */
  label: string;
  rows: T[];
  representative: T;
}

/**
 * Collapse source rows into quality options for the gear menu. A pack whose
 * stated heights all agree gets one honest option: its server names never
 * become fake quality levels. Rows without a stated height join that one
 * option; only a pack with genuinely different heights shows several.
 */
export function qualityVariants<T extends SourceQualityRow>(
  rows: readonly T[],
): QualityVariant<T>[] {
  if (rows.length === 0) return [];
  const stated = new Map<string, T[]>();
  const untitled: T[] = [];
  for (const row of rows) {
    const token = qualityToken(row.qualityLabel);
    if (!token) {
      untitled.push(row);
      continue;
    }
    const list = stated.get(token.label) ?? [];
    list.push(row);
    stated.set(token.label, list);
  }
  if (stated.size <= 1) {
    const label = [...stated.keys()][0] ?? (rows[0]?.kind.toUpperCase() || "HLS");
    return [
      {
        label,
        rows: [...rows],
        representative: rows[0] as T,
      },
    ];
  }
  const variants: QualityVariant<T>[] = [...stated.entries()].map(
    ([label, list]) => ({ label, rows: list, representative: list[0] as T }),
  );
  if (untitled.length > 0) {
    const label = untitled[0]?.kind.toUpperCase() || "HLS";
    variants.push({
      label,
      rows: untitled,
      representative: untitled[0] as T,
    });
  }
  return variants;
}

/** The short title for a gear row: a height or the kind, never a server. */
export function qualityRowLabel(row: SourceQualityRow): string {
  return qualityToken(row.qualityLabel)?.label ?? row.kind.toUpperCase();
}

/** Subtitle identity is language and label, never a quality or caption URL. */
export function subtitleIdentity(track: {
  language: string;
  label: string;
}): string {
  return `${track.language.trim().toLowerCase()}|${track.label.trim()}`;
}

/** Carry a picked subtitle by identity when a quality change rebuilds tracks. */
export function carrySubtitleId<T extends { id: string; language: string; label: string }>(
  previous: readonly T[],
  next: readonly T[],
  selectedId: string,
): string | null {
  if (selectedId === "off") return "off";
  const chosen = previous.find((track) => track.id === selectedId);
  if (!chosen) return null;
  const identity = subtitleIdentity(chosen);
  return (
    next.find((track) => subtitleIdentity(track) === identity)?.id ?? null
  );
}
