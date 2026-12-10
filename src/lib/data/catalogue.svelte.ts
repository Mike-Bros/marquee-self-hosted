import {
  ApiCallError,
  apiErrorCode,
  catalogHome,
  describeApiError,
  toCatalogueTitle,
  type ApiErrorCode,
  type CatalogueTitle,
  type HomePayload,
} from "../api";

export type CatalogueStatus = "idle" | "loading" | "ready" | "error";

export interface CatalogueSection {
  id: string;
  title: string;
  kind: string;
  items: CatalogueTitle[];
  stale: boolean;
}

class CatalogueStore {
  status = $state<CatalogueStatus>("idle");
  sections = $state<CatalogueSection[]>([]);
  titles = $state<CatalogueTitle[]>([]);
  demo = $state(true);
  stale = $state(false);
  region = $state("US");
  generatedAt = $state(0);
  error = $state("");
  errorCode = $state<ApiErrorCode | null>(null);
  retryAfterSec = $state<number | undefined>(undefined);
  offline = $state(false);
  private seq = 0;
  private loaded = false;
  private pending: Promise<void> | null = null;

  async load(force = false): Promise<void> {
    if (this.pending) return this.pending;
    if (this.loaded && !force) return;
    const promise = this.run();
    this.pending = promise;
    void promise.finally(() => {
      if (this.pending === promise) this.pending = null;
    });
    return promise;
  }

  private async run(): Promise<void> {
    const seq = ++this.seq;
    this.status = "loading";
    this.error = "";
    this.errorCode = null;
    this.retryAfterSec = undefined;
    this.offline = false;

    try {
      const payload = await catalogHome();
      if (seq !== this.seq) return;
      this.apply(payload);
      this.loaded = true;
      this.status = "ready";
    } catch (error) {
      if (seq !== this.seq) return;
      this.error = describeApiError(error);
      this.errorCode = apiErrorCode(error);
      this.retryAfterSec =
        error instanceof ApiCallError ? error.retryAfterSec : undefined;
      this.offline = this.errorCode === "NETWORK_OFFLINE";
      this.status = "error";
    }
  }

  reset(): void {
    this.seq += 1;
    this.pending = null;
    this.loaded = false;
    this.status = "idle";
    this.sections = [];
    this.titles = [];
    this.demo = true;
    this.stale = false;
    this.error = "";
    this.errorCode = null;
    this.retryAfterSec = undefined;
    this.offline = false;
  }

  private apply(payload: HomePayload): void {
    const sections: CatalogueSection[] = payload.sections.map((section) => ({
      id: section.id,
      title: section.title,
      kind: section.kind,
      stale: section.stale,
      items: section.items.map(toCatalogueTitle),
    }));
    const seen = new Set<string>();
    const titles: CatalogueTitle[] = [];
    for (const section of sections) {
      for (const item of section.items) {
        if (seen.has(item.id)) continue;
        seen.add(item.id);
        titles.push(item);
      }
    }
    this.sections = sections;
    this.titles = titles;
    this.demo = payload.demo;
    this.stale = payload.stale;
    this.region = payload.region;
    this.generatedAt = payload.generatedAt;
  }
}

export const catalogue = new CatalogueStore();
