import {
  continueList,
  describeApiError,
  isOfflineError,
  toCatalogueContinueEntry,
  type CatalogueContinueEntry,
} from "../api";
import { app } from "./app.svelte";

class ContinueStore {
  status = $state<"idle" | "loading" | "ready" | "error">("idle");
  entries = $state<CatalogueContinueEntry[]>([]);
  error = $state("");
  offline = $state(false);
  stale = $state(false);
  demo = $state(true);
  private seq = 0;
  private pending: Promise<void> | null = null;

  async load(force = false): Promise<void> {
    await app.initRuntime();
    if (this.pending && !force) return this.pending;
    const promise = this.run();
    this.pending = promise;
    void promise.finally(() => {
      if (this.pending === promise) this.pending = null;
    });
    return promise;
  }

  reset(): void {
    this.seq += 1;
    this.pending = null;
    this.status = "idle";
    this.entries = [];
    this.error = "";
    this.offline = false;
    this.stale = false;
  }

  private async run(): Promise<void> {
    const seq = ++this.seq;
    this.status = "loading";
    this.error = "";
    this.offline = false;
    try {
      const entries = await continueList(
        { includeCompleted: false, limit: 20 },
        app.demo,
      );
      if (seq !== this.seq) return;
      this.entries = entries.map(toCatalogueContinueEntry);
      this.demo = app.demo;
      this.stale = false;
      this.status = "ready";
    } catch (error) {
      if (seq !== this.seq) return;
      this.error = describeApiError(error);
      this.offline = isOfflineError(error);
      this.status = "error";
    }
  }
}

export const continueWatching = new ContinueStore();
