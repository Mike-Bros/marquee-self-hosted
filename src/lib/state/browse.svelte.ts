import type { CatalogueTitle } from "../api";

class BrowsePool {
  titles = $state<CatalogueTitle[]>([]);

  remember(items: CatalogueTitle[]): void {
    const seen = new Set(this.titles.map((title) => title.id));
    const next = [...this.titles];
    for (const item of items) {
      if (seen.has(item.id)) continue;
      seen.add(item.id);
      next.push(item);
    }
    this.titles = next.slice(-120);
  }

  reset(): void {
    this.titles = [];
  }
}

export const browsePool = new BrowsePool();
