import { titleById, trendingIds } from "./data/demo";
import { kindLabel } from "./format";
import type { SearchAction, Title } from "./types";

export interface SearchHit {
  kind: "action" | "title";
  id: string;
  label: string;
  meta: string;
  path: string;
  badge: string;
  title?: Title;
}

export interface SearchResults {
  actions: SearchHit[];
  titles: SearchHit[];
}

export const searchActions: SearchAction[] = [
  {
    id: "go-home",
    label: "Go to Home",
    hint: "Spotlight, continue and trending",
    path: "/home",
    keywords: "home start browse spotlight",
  },
  {
    id: "go-movies",
    label: "Browse films",
    hint: "The film shelf",
    path: "/movies",
    keywords: "movies films browse",
  },
  {
    id: "go-shows",
    label: "Browse series",
    hint: "The series shelf",
    path: "/shows",
    keywords: "shows series tv browse",
  },
  {
    id: "go-anime",
    label: "Browse anime",
    hint: "The anime shelf",
    path: "/anime",
    keywords: "anime animation browse",
  },
  {
    id: "go-my-list",
    label: "Open My List",
    hint: "Saved for later",
    path: "/my-list",
    keywords: "my list saved watchlist library",
  },
  {
    id: "go-history",
    label: "Open History",
    hint: "What you watched",
    path: "/history",
    keywords: "history watched recent",
  },
  {
    id: "go-extensions",
    label: "Open Extensions",
    hint: "The QuickJS host and built-in provider",
    path: "/extensions",
    keywords: "extensions quickjs provider packages catalog",
  },
  {
    id: "go-settings",
    label: "Open Settings",
    hint: "Sources, region and metadata",
    path: "/settings",
    keywords: "settings preferences sources key region",
  },
  {
    id: "go-search",
    label: "Open full search",
    hint: "The search page",
    path: "/search",
    keywords: "search full page results find",
  },
  {
    id: "go-help",
    label: "Open Help",
    hint: "Shortcuts and demo limits",
    path: "/help",
    keywords: "help shortcuts keyboard about",
  },
];

function normalize(value: string): string {
  return value.toLowerCase().trim();
}

export function titleSearchHit(title: Title): SearchHit {
  return {
    kind: "title",
    id: `title-${title.id}`,
    label: title.title,
    meta: `${kindLabel(title.kind)} · ${title.genres[0] ?? "Unknown"}`,
    path: `/detail/${encodeURIComponent(title.id)}`,
    badge: title.year > 0 ? String(title.year) : kindLabel(title.kind),
    title,
  };
}

function actionHit(action: SearchAction): SearchHit {
  return {
    kind: "action",
    id: action.id,
    label: action.label,
    meta: action.hint,
    path: action.path,
    badge: "Action",
  };
}

function actionMatches(action: SearchAction, query: string): boolean {
  const haystack = normalize(`${action.label} ${action.hint} ${action.keywords}`);
  return haystack.includes(query);
}

function titleMatches(title: Title, query: string): boolean {
  const haystack = normalize(
    `${title.title} ${title.year} ${title.genres.join(" ")} ${title.network} ${title.kind}`,
  );
  return haystack.includes(query);
}

function searchTitleKey(value: string): string {
  return value
    .toLowerCase()
    .replace(/[×✕✖]/g, "x")
    .replace(/[^\p{L}\p{N}]+/gu, "");
}

function rankTitles(pool: Title[], query: string): Title[] {
  const trimmed = query.trim();
  if (!trimmed) return pool;

  const words = trimmed.split(/\s+/);
  const last = words[words.length - 1] ?? "";
  const year = /^\d{4}$/.test(last) ? Number(last) : undefined;
  const typedYear =
    year !== undefined && year >= 1870 && year <= 2100 ? year : undefined;
  const withoutYear =
    typedYear === undefined
      ? trimmed
      : trimmed.slice(0, trimmed.length - last.length).trim();
  const wanted = searchTitleKey(withoutYear);
  if (!wanted) return pool;

  const groups = new Map<string, number>();
  const keys = pool.map((title, index) => {
    const key = searchTitleKey(title.title);
    if (!groups.has(key)) groups.set(key, index);
    const rank =
      key === wanted ? 0 : key.startsWith(wanted) ? 1 : key.includes(wanted) ? 2 : 3;
    const yearOrder =
      typedYear !== undefined && title.year !== typedYear ? 1 : 0;
    return {
      rank,
      group: groups.get(key) ?? index,
      yearOrder,
      index,
    };
  });

  const order = keys.map((_, index) => index);
  order.sort((left, right) => {
    const a = keys[left];
    const b = keys[right];
    if (!a || !b) return left - right;
    return (
      a.rank - b.rank ||
      a.group - b.group ||
      a.yearOrder - b.yearOrder ||
      a.index - b.index
    );
  });

  return order.flatMap((index) => {
    const title = pool[index];
    return title ? [title] : [];
  });
}

export function searchLocal(query: string, pool: Title[]): SearchResults {
  const trimmed = normalize(query);
  if (!trimmed) {
    const starters = trendingIds
      .map((id) => titleById(id))
      .filter((title): title is Title => title !== undefined)
      .slice(0, 6)
      .map(titleSearchHit);
    return {
      actions: searchActions.slice(0, 6).map(actionHit),
      titles: starters,
    };
  }

  return {
    actions: searchActions
      .filter((action) => actionMatches(action, trimmed))
      .slice(0, 6)
      .map(actionHit),
    titles: rankTitles(
      pool.filter((title) => titleMatches(title, trimmed)),
      trimmed,
    )
      .slice(0, 8)
      .map(titleSearchHit),
  };
}

export function flattenResults(results: SearchResults): SearchHit[] {
  return [...results.actions, ...results.titles];
}
