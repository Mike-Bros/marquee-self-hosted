import {
  calendarRange,
  describeApiError,
  isOfflineError,
  toCatalogueCalendarEntry,
  type CatalogueCalendarEntry,
} from "../api";
import { app } from "./app.svelte";

class CalendarStore {
  status = $state<"idle" | "loading" | "ready" | "error">("idle");
  entries = $state<CatalogueCalendarEntry[]>([]);
  error = $state("");
  offline = $state(false);
  stale = $state(false);
  demo = $state(true);
  source = $state("");
  fromDate = $state("");
  toDate = $state("");
  windowStart = $state(0);
  windowEnd = $state(0);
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
    this.fromDate = "";
    this.toDate = "";
  }

  private async run(): Promise<void> {
    const seq = ++this.seq;
    this.status = "loading";
    this.error = "";
    this.offline = false;
    try {
      const payload = await calendarRange({
        days: 7,
        timezoneOffsetMinutes: -new Date().getTimezoneOffset(),
        region: app.region,
      });
      if (seq !== this.seq) return;
      this.entries = payload.entries.map(toCatalogueCalendarEntry);
      this.demo = payload.demo;
      this.stale = payload.stale;
      this.source = payload.source;
      this.fromDate = payload.fromDate;
      this.toDate = payload.toDate;
      this.windowStart = payload.windowStart;
      this.windowEnd = payload.windowEnd;
      this.status = "ready";
    } catch (error) {
      if (seq !== this.seq) return;
      this.error = describeApiError(error);
      this.offline = isOfflineError(error);
      this.status = "error";
    }
  }
}

export const calendar = new CalendarStore();
