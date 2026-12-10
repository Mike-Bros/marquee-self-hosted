import {
  describeApiError,
  mediaServerBrowse,
  type MediaItem,
  type MediaServerSummary,
} from "../api";
import { app } from "./app.svelte";

class JellyfinHomeStore {
  status = $state<"idle" | "loading" | "ready" | "empty" | "error">("idle");
  items = $state<MediaItem[]>([]);
  server = $state<MediaServerSummary | null>(null);
  error = $state("");
  private seq = 0;

  async load(): Promise<void> {
    const run = ++this.seq;
    await app.initRuntime();
    if (run !== this.seq) return;
    const server = app.jellyfinServer;
    this.server = server ?? null;
    if (!server) {
      this.reset();
      return;
    }
    this.status = "loading";
    this.error = "";
    try {
      const views = await mediaServerBrowse({ serverId: server.id, page: 1, perPage: 20 });
      if (run !== this.seq) return;
      const libraries = views.items.filter((item) => item.kind === "view").slice(0, 2);
      const pages = await Promise.all(
        libraries.map((library) =>
          mediaServerBrowse({
            serverId: server.id,
            parentId: library.itemId,
            page: 1,
            perPage: 8,
          }),
        ),
      );
      if (run !== this.seq) return;
      const seen = new Set<string>();
      const items: MediaItem[] = [];
      for (const page of pages) {
        for (const item of page.items) {
          if (seen.has(item.id)) continue;
          if (item.kind !== "movie" && item.kind !== "series") continue;
          seen.add(item.id);
          items.push(item);
        }
      }
      this.items = items.slice(0, 12);
      this.status = this.items.length > 0 ? "ready" : "empty";
    } catch (error) {
      if (run !== this.seq) return;
      this.error = describeApiError(error);
      this.status = "error";
    }
  }

  reset(): void {
    this.seq += 1;
    this.status = "idle";
    this.items = [];
    this.error = "";
  }
}

export const jellyfinHome = new JellyfinHomeStore();
