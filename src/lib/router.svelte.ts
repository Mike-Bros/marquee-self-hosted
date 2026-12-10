export type Route =
  | { name: "home" }
  | { name: "movies" }
  | { name: "shows" }
  | { name: "anime" }
  | { name: "my-list" }
  | { name: "history" }
  | { name: "calendar" }
  | { name: "jellyfin" }
  | { name: "jellyfin-item"; serverId: string; itemId: string }
  | { name: "plex" }
  | { name: "plex-item"; serverId: string; itemId: string }
  | { name: "extensions" }
  | { name: "settings" }
  | { name: "help" }
  | { name: "search"; query: string }
  | { name: "detail"; id: string; focus?: "watch" }
  | { name: "watch"; id: string }
  | { name: "not-found"; path: string };

export type RouteName = Route["name"];

function decode(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

function normalizeHash(hash: string): string {
  const raw = hash.replace(/^#/, "");
  if (!raw) return "/home";
  return raw.startsWith("/") ? raw : `/${raw}`;
}

function parseRoute(hash: string): Route {
  const normalized = normalizeHash(hash);
  const [pathPart = "/home", queryPart = ""] = normalized.split("?");
  const path = pathPart.replace(/\/+$/, "") || "/home";
  const segments = path.split("/").filter(Boolean);
  const first = segments[0];
  const query = new URLSearchParams(queryPart);

  switch (first) {
    case undefined:
    case "home":
      return { name: "home" };
    case "movies":
      return { name: "movies" };
    case "shows":
      return { name: "shows" };
    case "anime":
      return { name: "anime" };
    case "my-list":
      return { name: "my-list" };
    case "history":
      return { name: "history" };
    case "calendar":
      return { name: "calendar" };
    case "jellyfin": {
      const serverId = segments[1];
      const itemId = segments[2];
      if (!serverId || !itemId) return { name: "jellyfin" };
      return {
        name: "jellyfin-item",
        serverId: decode(serverId),
        itemId: decode(itemId),
      };
    }
    case "plex": {
      const serverId = segments[1];
      const itemId = segments[2];
      if (!serverId || !itemId) return { name: "plex" };
      return {
        name: "plex-item",
        serverId: decode(serverId),
        itemId: decode(itemId),
      };
    }
    case "extensions":
      return { name: "extensions" };
    case "settings":
      return { name: "settings" };
    case "help":
      return { name: "help" };
    case "search":
      return { name: "search", query: query.get("q") ?? "" };
    case "detail": {
      const id = segments[1];
      if (!id) return { name: "not-found", path };
      return {
        name: "detail",
        id: decode(id),
        ...(query.get("watch") === "1"
          ? { focus: "watch" as const }
          : {}),
      };
    }
    case "watch": {
      const id = segments[1];
      if (!id) return { name: "not-found", path };
      return { name: "watch", id: decode(id) };
    }
    default:
      return { name: "not-found", path };
  }
}

function toHash(path: string): string {
  if (path.startsWith("#")) return path;
  return path.startsWith("/") ? `#${path}` : `#/${path}`;
}

class Router {
  route = $state<Route>(parseRoute(window.location.hash));
  private stack: string[] = [normalizeHash(window.location.hash)];

  start(): () => void {
    const onHashChange = () => {
      const next = normalizeHash(window.location.hash);
      if (next !== this.stack[this.stack.length - 1]) {
        this.stack.push(next);
      }
      this.route = parseRoute(window.location.hash);
    };
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }

  navigate(path: string): void {
    const next = toHash(path);
    if (window.location.hash === next) {
      this.route = parseRoute(next);
      return;
    }
    window.location.hash = next;
  }

  back(fallback = "/home"): void {
    if (this.stack.length > 1) {
      this.stack.pop();
      const previous = this.stack[this.stack.length - 1] ?? fallback;
      window.location.hash = `#${previous}`;
      return;
    }
    this.navigate(fallback);
  }

  get path(): string {
    return normalizeHash(window.location.hash);
  }
}

export const router = new Router();
