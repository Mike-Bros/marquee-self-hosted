import type { PlaybackPlan } from "../api";

export const PLAYBACK_FILM_ID = "builtin:night-of-the-living-dead-1968";
export const PLAYBACK_FILM_PAGE =
  "https://archive.org/details/night-of-the-living-dead-1968_202508";
export const PLAYBACK_FILM_LICENSE =
  "https://creativecommons.org/publicdomain/mark/1.0/";

const FILM_STILL =
  "https://archive.org/download/night-of-the-living-dead-1968_202508/night-of-the-living-dead-1968_202508.thumbs/Night%20of%20the%20Living%20Dead%201968_000475.jpg";

const BUILTIN_PLANS: Record<string, PlaybackPlan> = {
  [PLAYBACK_FILM_ID]: {
    titleId: PLAYBACK_FILM_ID,
    title: "Night of the Living Dead",
    year: 1968,
    url: "https://archive.org/download/night-of-the-living-dead-1968_202508/Night%20of%20the%20Living%20Dead%201968.mp4",
    kind: "mp4",
    variants: [
      {
        id: "original",
        label: "Original",
        url: "https://archive.org/download/night-of-the-living-dead-1968_202508/Night%20of%20the%20Living%20Dead%201968.mp4",
        kind: "mp4",
        decoder: "web",
      },
    ],
    defaultVariantId: "original",
    durationSec: 5717,
    poster: FILM_STILL,
    subtitles: [],
    headers: [],
    licenseLabel: "Public domain in the United States · Public Domain Mark 1.0",
    licenseUrl: PLAYBACK_FILM_LICENSE,
    sourcePage: PLAYBACK_FILM_PAGE,
    sourceName: "Internet Archive",
  },
  "builtin:sintel-trailer": {
    titleId: "builtin:sintel-trailer",
    title: "Sintel trailer",
    year: 2010,
    url: "https://media.w3.org/2010/05/sintel/trailer.mp4",
    kind: "mp4",
    variants: [
      {
        id: "original",
        label: "Original",
        url: "https://media.w3.org/2010/05/sintel/trailer.mp4",
        kind: "mp4",
        decoder: "web",
      },
    ],
    defaultVariantId: "original",
    durationSec: 52,
    poster: "",
    subtitles: [],
    headers: [],
    licenseLabel: "CC BY 3.0 · Blender Foundation",
    licenseUrl: "https://creativecommons.org/licenses/by/3.0/",
    sourcePage: "https://media.w3.org/2010/05/sintel/",
    sourceName: "W3C media examples",
  },
  "builtin:flower": {
    titleId: "builtin:flower",
    title: "Flower",
    year: 0,
    url: "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4",
    kind: "mp4",
    variants: [
      {
        id: "original",
        label: "Original",
        url: "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4",
        kind: "mp4",
        decoder: "web",
      },
    ],
    defaultVariantId: "original",
    durationSec: 30,
    poster: "",
    subtitles: [],
    headers: [],
    licenseLabel: "CC0 1.0 · MDN Web Docs",
    licenseUrl: "https://creativecommons.org/publicdomain/zero/1.0/",
    sourcePage: "https://developer.mozilla.org/en-US/docs/Web/HTML/Element/video",
    sourceName: "MDN Web Docs",
  },
};

export function builtinPlaybackPlan(titleId: string): PlaybackPlan | undefined {
  return BUILTIN_PLANS[titleId];
}

export function isBuiltinPlayableTitle(titleId: string): boolean {
  return titleId in BUILTIN_PLANS;
}

/** Titles that belong in the catalogue. The samples are test sources only. */
export function isCataloguePlayableTitle(titleId: string): boolean {
  return titleId === PLAYBACK_FILM_ID;
}

export function watchPath(titleId: string): string {
  return `/watch/${encodeURIComponent(titleId)}`;
}

export function filmStillUrl(): string {
  return FILM_STILL;
}
