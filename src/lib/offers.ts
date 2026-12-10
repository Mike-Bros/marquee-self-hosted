import {
  toCatalogueProvider,
  type ApiOffer,
  type ApiPrice,
  type CatalogueDetail,
} from "./api";
import { providers as demoProviders } from "./data/demo";
import type {
  AvailabilityType,
  MediaKind,
  Provider,
  ProviderId,
  Title,
} from "./types";

export type OfferLinkKind = "search" | "watch-page";
export type OfferGroupKey = "included" | "free" | "rent" | "buy";

type TitleSubject = Pick<Title, "title" | "tmdbId" | "kind">;

export interface OfferTarget {
  provider: Provider;
  label: string;
  kind: OfferLinkKind;
  url: string;
  providerNamed: boolean;
  demo: boolean;
}

export interface WatchTile {
  id: string;
  provider: Provider;
  group: OfferGroupKey;
  typeLabel: string;
  offer?: ApiOffer;
  target: OfferTarget | null;
  priceLabel?: string;
  quality?: string;
  demo: boolean;
  disabledNote?: string;
}

export interface WatchGroup {
  key: OfferGroupKey;
  label: string;
  tiles: WatchTile[];
}

const PROVIDER_IDS: readonly ProviderId[] = [
  "netflix",
  "prime-video",
  "disney-plus",
  "max",
  "hulu",
  "paramount-plus",
  "apple-tv-plus",
  "peacock",
  "crunchyroll",
  "jellyfin",
  "plex",
];

const PROVIDER_ID_SET = new Set<string>(PROVIDER_IDS);
const PROVIDER_BY_ID = new Map<string, Provider>(
  demoProviders.map((provider) => [provider.id, provider]),
);

interface SearchConfig {
  template: (query: string) => string;
  pathPrefix: string;
}

const SEARCH_CONFIG: Partial<Record<ProviderId, SearchConfig>> = {
  netflix: {
    template: (query) => `https://www.netflix.com/search?q=${encodeURIComponent(query)}`,
    pathPrefix: "/search",
  },
  "prime-video": {
    template: (query) =>
      `https://www.primevideo.com/search?phrase=${encodeURIComponent(query)}`,
    pathPrefix: "/search",
  },
  max: {
    template: (query) => `https://play.max.com/search?q=${encodeURIComponent(query)}`,
    pathPrefix: "/search",
  },
  hulu: {
    template: (query) => `https://www.hulu.com/search?q=${encodeURIComponent(query)}`,
    pathPrefix: "/search",
  },
  "paramount-plus": {
    template: (query) =>
      `https://www.paramountplus.com/search/?q=${encodeURIComponent(query)}`,
    pathPrefix: "/search/",
  },
  "apple-tv-plus": {
    template: (query) => `https://tv.apple.com/search?term=${encodeURIComponent(query)}`,
    pathPrefix: "/search",
  },
  peacock: {
    template: (query) => `https://www.peacocktv.com/search?q=${encodeURIComponent(query)}`,
    pathPrefix: "/search",
  },
  crunchyroll: {
    template: (query) =>
      `https://www.crunchyroll.com/search?q=${encodeURIComponent(query)}`,
    pathPrefix: "/search",
  },
};

const PROVIDER_DOMAINS: Partial<Record<ProviderId, readonly string[]>> = {
  netflix: ["netflix.com"],
  "prime-video": ["primevideo.com"],
  "disney-plus": ["disneyplus.com"],
  max: ["max.com"],
  hulu: ["hulu.com"],
  "paramount-plus": ["paramountplus.com"],
  "apple-tv-plus": ["tv.apple.com"],
  peacock: ["peacocktv.com"],
  crunchyroll: ["crunchyroll.com"],
};

const FALLBACK_DOMAINS = ["justwatch.com", "themoviedb.org"] as const;

const GROUP_ORDER: OfferGroupKey[] = ["included", "free", "rent", "buy"];

const GROUP_LABELS: Record<OfferGroupKey, string> = {
  included: "Included",
  free: "Free",
  rent: "Rent",
  buy: "Buy",
};

const CANONICAL_NAMES: Partial<Record<ProviderId, string>> = {
  max: "Max",
};

export function providerDisplayName(provider: Provider): string {
  return CANONICAL_NAMES[provider.id] ?? provider.name;
}

export function providerSearchUrl(
  providerId: ProviderId,
  title: string,
): string | null {
  const config = SEARCH_CONFIG[providerId];
  return config ? config.template(title.trim()) : null;
}

export function buildJustWatchSearchUrl(title: string, region: string): string {
  const code = /^[a-z]{2}$/i.test(region.trim()) ? region.trim().toLowerCase() : "us";
  return `https://www.justwatch.com/${code}/search?q=${encodeURIComponent(title)}`;
}

export function buildTmdbWatchUrl(
  tmdbId: number,
  kind: MediaKind,
  region: string,
): string | null {
  if (!Number.isFinite(tmdbId) || tmdbId <= 0) return null;
  const code = /^[a-z]{2}$/i.test(region.trim())
    ? region.trim().toUpperCase()
    : "US";
  const media = kind === "film" ? "movie" : "tv";
  return `https://www.themoviedb.org/${media}/${tmdbId}/watch?locale=${code}`;
}

export function hostOf(raw: string): string | null {
  try {
    return normalizeHost(new URL(raw).hostname);
  } catch {
    return null;
  }
}

export function isAllowedOfferUrl(raw: string): boolean {
  let url: URL;
  try {
    url = new URL(raw);
  } catch {
    return false;
  }
  if (url.protocol !== "https:") return false;
  if (url.username.length > 0 || url.password.length > 0) return false;
  if (url.port.length > 0 && url.port !== "443") return false;

  const host = normalizeHost(url.hostname);
  if (isLocalOrPrivateHost(host)) return false;
  return isAllowedOfferHost(host);
}

export function isProviderSearchUrl(providerId: ProviderId, raw: string): boolean {
  const config = SEARCH_CONFIG[providerId];
  if (!config) return false;
  let url: URL;
  try {
    url = new URL(raw);
  } catch {
    return false;
  }
  const host = normalizeHost(url.hostname);
  return (
    isProviderHost(providerId, host) && pathMatches(url.pathname, config.pathPrefix)
  );
}

export function resolveProviderTarget(
  providerId: ProviderId,
  subject: TitleSubject,
  region: string,
  offerLink?: string | null,
): OfferTarget | null {
  const provider = providerForId(providerId);
  return provider ? handoffTarget(provider, subject, region, offerLink) : null;
}

export function resolveTitleHandoff(
  title: Title,
  region: string,
  subscribed: readonly ProviderId[],
): OfferTarget | null {
  const providerId = bestProviderIdFor(title, subscribed);
  return providerId
    ? resolveProviderTarget(providerId, title, region)
    : null;
}

export function resolveOfferTarget(
  offer: ApiOffer,
  subject: TitleSubject,
  region: string,
  demo: boolean,
): OfferTarget | null {
  const provider = toCatalogueProvider(offer.provider);
  if (!provider || provider.local) return null;

  if (demo || offer.source === "demo") {
    return watchTarget(
      provider,
      buildJustWatchSearchUrl(subject.title, region),
      true,
    );
  }

  const search = providerSearchUrl(provider.id, subject.title);
  if (search) {
    return searchTarget(provider, search);
  }

  if (offer.deepLink && isAllowedOfferUrl(offer.deepLink)) {
    return watchTarget(provider, offer.deepLink, false);
  }

  return watchTarget(provider, fallbackWatchUrl(subject, region), false);
}

export function groupWatchOffers(
  detail: Pick<
    CatalogueDetail,
    "title" | "tmdbId" | "kind" | "demo" | "offers" | "availability"
  >,
  region: string,
): WatchGroup[] {
  const groups = new Map<OfferGroupKey, WatchTile[]>();
  const seen = new Set<string>();

  for (const offer of detail.offers) {
    const provider = toCatalogueProvider(offer.provider);
    if (!provider) continue;
    const group = groupForMonetization(offer.monetization);
    if (!group) continue;

    const key = `${provider.id}:${group}:${offer.monetization}:${
      offer.price?.amountCents ?? ""
    }:${offer.quality ?? ""}`;
    if (seen.has(key)) continue;
    seen.add(key);

    const target = resolveOfferTarget(offer, detail, region, detail.demo);
    const tile: WatchTile = {
      id: key,
      provider,
      group,
      typeLabel: offerTypeLabel(offer),
      offer,
      target,
      priceLabel: priceLabel(offer.price),
      quality: offer.quality ?? undefined,
      demo: detail.demo || offer.source === "demo",
      disabledNote: target ? undefined : disabledNoteFor(provider),
    };
    pushTile(groups, group, tile);
  }

  if (groups.size === 0) {
    for (const item of detail.availability) {
      const provider = providerForId(item.providerId);
      if (!provider) continue;
      const group = groupForAvailability(item.type);
      if (!group) continue;

      const key = `${provider.id}:${group}:${item.type}`;
      if (seen.has(key)) continue;
      seen.add(key);

      const target = availabilityTarget(
        provider,
        detail,
        region,
        detail.demo,
      );
      const tile: WatchTile = {
        id: key,
        provider,
        group,
        typeLabel: availabilityTypeLabel(item.type),
        target,
        demo: detail.demo,
        disabledNote: target ? undefined : disabledNoteFor(provider),
      };
      pushTile(groups, group, tile);
    }
  }

  return GROUP_ORDER.flatMap((key) => {
    const tiles = groups.get(key);
    return tiles && tiles.length > 0
      ? [{ key, label: GROUP_LABELS[key], tiles }]
      : [];
  });
}

export function firstActionableTile(
  groups: WatchGroup[],
  subscribed: readonly ProviderId[] = [],
): WatchTile | null {
  const actionable = groups
    .flatMap((group) => group.tiles)
    .filter((tile) => tile.target !== null);
  return (
    actionable.find(
      (tile) =>
        tile.group === "included" && subscribed.includes(tile.provider.id),
    ) ??
    actionable[0] ??
    null
  );
}

export function watchTileLabel(tile: WatchTile, title: string): string {
  if (tile.target) {
    const price = tile.priceLabel ? `, ${tile.priceLabel}` : "";
    const demo = tile.demo ? " Demo availability." : "";
    return `${tile.target.label} for ${title}. ${tile.typeLabel}${price}. Opens in your browser.${demo}`;
  }
  return `${tile.provider.name} for ${title}. ${tile.typeLabel}. ${
    tile.disabledNote ?? "No browser link yet."
  }`;
}

function handoffTarget(
  provider: Provider,
  subject: TitleSubject,
  region: string,
  offerLink?: string | null,
): OfferTarget | null {
  if (provider.local) return null;

  const search = providerSearchUrl(provider.id, subject.title);
  if (search) return searchTarget(provider, search);

  if (offerLink && isAllowedOfferUrl(offerLink)) {
    return watchTarget(provider, offerLink, false);
  }

  return watchTarget(provider, fallbackWatchUrl(subject, region), false);
}

function availabilityTarget(
  provider: Provider,
  subject: TitleSubject,
  region: string,
  demo: boolean,
): OfferTarget | null {
  if (provider.local) return null;
  if (demo) {
    return watchTarget(
      provider,
      buildJustWatchSearchUrl(subject.title, region),
      true,
    );
  }
  return handoffTarget(provider, subject, region);
}

function fallbackWatchUrl(subject: TitleSubject, region: string): string {
  return (
    buildTmdbWatchUrl(subject.tmdbId, subject.kind, region) ??
    buildJustWatchSearchUrl(subject.title, region)
  );
}

function searchTarget(provider: Provider, url: string): OfferTarget {
  return {
    provider,
    label: `Search on ${providerDisplayName(provider)}`,
    kind: "search",
    url,
    providerNamed: true,
    demo: false,
  };
}

function watchTarget(
  provider: Provider,
  url: string,
  demo: boolean,
): OfferTarget {
  const host = hostOf(url) ?? "";
  return {
    provider,
    label: watchPageLabel(provider, host),
    kind: "watch-page",
    url,
    providerNamed: isProviderHost(provider.id, host),
    demo,
  };
}

function watchPageLabel(provider: Provider, host: string): string {
  if (hostMatches(host, "justwatch.com")) return "Open JustWatch";
  if (hostMatches(host, "themoviedb.org")) return "Open watch page";
  return `Open on ${providerDisplayName(provider)}`;
}

function bestProviderIdFor(
  title: Title,
  subscribed: readonly ProviderId[],
): ProviderId | null {
  const stream =
    title.availability.find(
      (item) =>
        item.type === "stream" && subscribed.includes(item.providerId),
    ) ??
    title.availability.find((item) => item.type === "stream") ??
    title.availability.find((item) => item.type === "rent") ??
    title.availability.find((item) => item.type === "buy");

  if (stream) return stream.providerId;

  return (
    title.providers.find((providerId) => {
      const provider = providerForId(providerId);
      return provider !== null && !provider.local;
    }) ?? null
  );
}

function providerForId(providerId: string): Provider | null {
  if (!PROVIDER_ID_SET.has(providerId)) return null;
  return PROVIDER_BY_ID.get(providerId) ?? null;
}

function groupForMonetization(
  monetization: ApiOffer["monetization"],
): OfferGroupKey | null {
  switch (monetization) {
    case "flatrate":
    case "addon":
      return "included";
    case "free":
    case "ads":
      return "free";
    case "rent":
      return "rent";
    case "buy":
      return "buy";
    default:
      return null;
  }
}

function groupForAvailability(type: AvailabilityType): OfferGroupKey | null {
  switch (type) {
    case "stream":
    case "local":
      return "included";
    case "rent":
      return "rent";
    case "buy":
      return "buy";
    default:
      return null;
  }
}

function offerTypeLabel(offer: ApiOffer): string {
  switch (offer.monetization) {
    case "flatrate":
      return "Included";
    case "free":
      return "Free";
    case "ads":
      return "Free with ads";
    case "rent":
      return "Rent";
    case "buy":
      return "Buy";
    case "addon":
      return "Add-on";
    default:
      return "Available";
  }
}

function availabilityTypeLabel(type: AvailabilityType): string {
  switch (type) {
    case "stream":
      return "Included";
    case "rent":
      return "Rent";
    case "buy":
      return "Buy";
    case "local":
      return "Local server";
    default:
      return "Available";
  }
}

function disabledNoteFor(provider: Provider): string {
  return provider.local
    ? "Open this title from your Jellyfin library to play it."
    : "No browser link yet.";
}

function priceLabel(price: ApiPrice | null): string | undefined {
  if (!price || price.amountCents < 0) return undefined;
  try {
    return new Intl.NumberFormat("en-US", {
      style: "currency",
      currency: price.currency,
    }).format(price.amountCents / 100);
  } catch {
    return `${(price.amountCents / 100).toFixed(2)} ${price.currency}`;
  }
}

function pushTile(
  groups: Map<OfferGroupKey, WatchTile[]>,
  group: OfferGroupKey,
  tile: WatchTile,
): void {
  const tiles = groups.get(group) ?? [];
  tiles.push(tile);
  groups.set(group, tiles);
}

function normalizeHost(host: string): string {
  return host.trim().toLowerCase().replace(/\.$/, "");
}

function hostMatches(host: string, domain: string): boolean {
  const normalized = normalizeHost(host);
  return normalized === domain || normalized.endsWith(`.${domain}`);
}

function isAllowedOfferHost(host: string): boolean {
  for (const domains of Object.values(PROVIDER_DOMAINS)) {
    if (domains?.some((domain) => hostMatches(host, domain))) return true;
  }
  return FALLBACK_DOMAINS.some((domain) => hostMatches(host, domain));
}

function isProviderHost(providerId: ProviderId, host: string): boolean {
  const domains = PROVIDER_DOMAINS[providerId];
  return domains?.some((domain) => hostMatches(host, domain)) ?? false;
}

function pathMatches(path: string, prefix: string): boolean {
  if (path === prefix) return true;
  if (prefix.endsWith("/")) return path.startsWith(prefix);
  return path.startsWith(`${prefix}/`);
}

function isLocalOrPrivateHost(rawHost: string): boolean {
  const host = normalizeHost(rawHost);
  if (
    host === "localhost" ||
    host.endsWith(".localhost") ||
    host === "local" ||
    host.endsWith(".local")
  ) {
    return true;
  }
  if (host === "[::1]" || host === "::1") return true;
  if (/^127\./.test(host)) return true;
  if (/^10\./.test(host)) return true;
  if (/^192\.168\./.test(host)) return true;
  if (/^169\.254\./.test(host)) return true;
  if (/^172\.(1[6-9]|2\d|3[01])\./.test(host)) return true;
  if (/^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\./.test(host)) return true;
  return false;
}
