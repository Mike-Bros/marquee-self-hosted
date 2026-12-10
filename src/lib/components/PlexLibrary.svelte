<script lang="ts">
  import { onMount } from "svelte";
  import {
    describeApiError,
    mediaServerBrowse,
    type MediaItem,
    type MediaServerSummary,
  } from "../api";
  import { providerById } from "../data/demo";
  import { hasBackend } from "../ipc";
  import {
    formatLastSeen,
    hostFromUrl,
    mediaItemHref,
    mediaItemToTitle,
  } from "../jellyfin";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";
  import PageEmpty from "./PageEmpty.svelte";
  import PosterCard from "./PosterCard.svelte";
  import ProviderMark from "./ProviderMark.svelte";
  import SkeletonRail from "./SkeletonRail.svelte";

  let serverId = $state("");
  let libraries = $state<MediaItem[]>([]);
  let selectedLibraryId = $state("");
  let items = $state<MediaItem[]>([]);
  let status = $state<"idle" | "loading" | "ready" | "error">("idle");
  let error = $state("");
  let loadingMore = $state(false);
  let page = $state(1);
  let hasNext = $state(false);
  let total = $state(0);
  let query = $state("");
  let search = $state("");
  let seq = 0;
  let seenEpoch = 0;

  const plex = providerById("plex");
  const backend = hasBackend();
  const connectedServers = $derived(
    app.mediaServers.filter(
      (entry) => entry.kind === "plex" && entry.tokenPresent,
    ),
  );
  const server = $derived<MediaServerSummary | undefined>(
    connectedServers.find((entry) => entry.id === serverId) ?? connectedServers[0],
  );
  const selectedLibrary = $derived(
    libraries.find((library) => library.itemId === selectedLibraryId),
  );
  const libraryKind = $derived(selectedLibrary?.libraryType ?? "");
  const libraryCounts = $derived.by(() => {
    if (!server) return "";
    const parts: string[] = [];
    if (server.movieLibraries !== null) {
      parts.push(
        `${server.movieLibraries} ${server.movieLibraries === 1 ? "movie library" : "movie libraries"}`,
      );
    }
    if (server.showLibraries !== null) {
      parts.push(
        `${server.showLibraries} ${server.showLibraries === 1 ? "show library" : "show libraries"}`,
      );
    }
    return parts.join(" · ");
  });

  onMount(async () => {
    await app.initRuntime();
    seenEpoch = app.plexEpoch;
    void ensure();
  });

  $effect(() => {
    const epoch = app.plexEpoch;
    if (epoch === seenEpoch) return;
    seenEpoch = epoch;
    search = "";
    query = "";
    void ensure(true);
  });

  async function ensure(force = false): Promise<void> {
    const next =
      connectedServers.find((entry) => entry.id === serverId) ?? connectedServers[0];
    if (!next) {
      status = "idle";
      libraries = [];
      items = [];
      return;
    }
    if (!force && status === "loading") return;
    serverId = next.id;
    const run = ++seq;
    status = "loading";
    error = "";
    try {
      const payload = await mediaServerBrowse({
        serverId: next.id,
        page: 1,
        perPage: 40,
      });
      if (run !== seq) return;
      libraries = payload.items.filter(
        (item) =>
          item.kind === "view" &&
          (item.libraryType === "movie" || item.libraryType === "show"),
      );
      const library =
        libraries.find((item) => item.itemId === selectedLibraryId) ??
        libraries.find((item) => item.libraryType === "movie") ??
        libraries[0];
      if (!library) {
        items = [];
        total = 0;
        hasNext = false;
        page = 1;
        status = "ready";
        return;
      }
      selectedLibraryId = library.itemId;
      await loadLibrary(next.id, library.itemId, false, run);
    } catch (cause) {
      if (run !== seq) return;
      error = describeApiError(cause);
      status = "error";
    }
  }

  async function loadLibrary(
    forServer: string,
    libraryId: string,
    append: boolean,
    run = seq,
  ): Promise<void> {
    if (!append) {
      status = "loading";
      items = [];
    } else {
      loadingMore = true;
    }
    try {
      const payload = await mediaServerBrowse({
        serverId: forServer,
        parentId: libraryId,
        page: append ? page + 1 : 1,
        perPage: 40,
      });
      if (run !== seq) return;
      items = append ? [...items, ...payload.items] : payload.items;
      total = payload.total;
      hasNext = payload.hasNext;
      page = payload.page;
      status = "ready";
      error = "";
    } catch (cause) {
      if (run !== seq) return;
      error = describeApiError(cause);
      status = items.length > 0 ? "ready" : "error";
    } finally {
      if (run === seq) loadingMore = false;
    }
  }

  async function loadSearchPage(
    forServer: string,
    term: string,
    append: boolean,
    run = seq,
  ): Promise<void> {
    if (!append) {
      status = "loading";
      items = [];
    } else {
      loadingMore = true;
    }
    try {
      const payload = await mediaServerBrowse({
        serverId: forServer,
        query: term,
        page: append ? page + 1 : 1,
        perPage: 40,
      });
      if (run !== seq) return;
      items = append ? [...items, ...payload.items] : payload.items;
      total = payload.total;
      hasNext = payload.hasNext;
      page = payload.page;
      status = "ready";
      error = "";
    } catch (cause) {
      if (run !== seq) return;
      error = describeApiError(cause);
      status = items.length > 0 ? "ready" : "error";
    } finally {
      if (run === seq) loadingMore = false;
    }
  }

  async function runSearch(term: string): Promise<void> {
    const next = server;
    const value = term.trim();
    if (!next) return;
    if (!value) {
      clearSearch();
      return;
    }
    search = value;
    query = value;
    await loadSearchPage(next.id, value, false, ++seq);
  }

  function clearSearch(): void {
    search = "";
    query = "";
    if (!server) {
      void ensure(true);
      return;
    }
    if (selectedLibraryId) {
      const run = ++seq;
      void loadLibrary(server.id, selectedLibraryId, false, run);
    } else {
      void ensure(true);
    }
  }

  function selectLibrary(libraryId: string): void {
    if (!server || libraryId === selectedLibraryId) return;
    search = "";
    query = "";
    selectedLibraryId = libraryId;
    const run = ++seq;
    void loadLibrary(server.id, libraryId, false, run);
  }

  function selectServer(id: string): void {
    if (id === serverId) return;
    serverId = id;
    selectedLibraryId = "";
    search = "";
    query = "";
    void ensure(true);
  }

  function retry(): void {
    void refresh();
  }

  async function refresh(): Promise<void> {
    await app.refreshMediaServers();
    if (search) {
      await runSearch(search);
      return;
    }
    await ensure(true);
  }

  function loadMore(): void {
    if (!server || loadingMore) return;
    if (search) {
      void loadSearchPage(server.id, search, true);
      return;
    }
    if (!selectedLibraryId) return;
    void loadLibrary(server.id, selectedLibraryId, true);
  }

  function openSettings(): void {
    router.navigate("/settings");
  }
</script>

{#if !app.plexConnected}
  <section class="setup" aria-labelledby="plex-setup-title">
    <div class="setup-head">
      <span class="setup-mark">
        <ProviderMark provider={plex} height={26} showLocalName={false} />
      </span>
      <span class="setup-badge">Local server</span>
    </div>
    <p class="eyebrow">Plex</p>
    <h2 id="plex-setup-title">Connect your Plex server</h2>
    <p class="setup-copy">
      Add the server address and a Plex token in Settings. Marquee reads your
      movie and show libraries, posters and episode stills from your own server,
      and plays browser-compatible direct streams in the Marquee player.
    </p>
    <div class="setup-actions">
      <button class="button-paper" onclick={openSettings}>
        <Icon name="settings" size={17} />
        Open Settings
      </button>
      <button class="button-line" onclick={retry}>
        <Icon name="refresh" size={15} />
        Check again
      </button>
    </div>
    <p class="setup-note">
      The token is stored by Marquee and never in the database, a URL or a
      log line. A private LAN address needs your explicit permission before
      Marquee connects.
    </p>
    {#if !backend}
      <p class="setup-note preview-note">
        Browser preview. Use the Plex panel in Settings to switch between setup,
        a sample library and an empty library. No Plex server is contacted.
      </p>
    {/if}
  </section>
{:else if status === "error" && items.length === 0}
  <DataNotice
    title="Plex could not load"
    body={`${error} Check that the server is running and the stored token still has access.`}
    actionLabel="Try again"
    onAction={retry}
    secondaryLabel="Manage server"
    onSecondary={openSettings}
    tone="warning"
  />
{:else}
  <div class="server-bar">
    <div class="server-id">
      <span class="server-mark">
        <ProviderMark provider={plex} height={20} showLocalName={false} />
      </span>
      <div class="server-copy">
        <b>{server?.name ?? "Plex"}</b>
        <span>
          Plex {server?.version ?? "server"}
          {#if libraryCounts} · {libraryCounts}{/if}
          · Last seen {formatLastSeen(server?.lastSeenAt ?? null)}
        </span>
      </div>
    </div>
    <div class="server-tools">
      {#if connectedServers.length > 1}
        <label class="server-select">
          <span class="sr-only">Plex server</span>
          <select value={serverId} onchange={(event) => selectServer(event.currentTarget.value)}>
            {#each connectedServers as entry (entry.id)}
              <option value={entry.id}>{entry.name}</option>
            {/each}
          </select>
        </label>
      {/if}
      <button class="button-line" onclick={retry} disabled={status === "loading"}>
        <Icon name="refresh" size={15} />
        {status === "loading" ? "Refreshing..." : "Refresh"}
      </button>
      <button class="button-line" onclick={openSettings}>
        <Icon name="settings" size={15} />
        Manage
      </button>
    </div>
  </div>

  {#if !backend}
    <div class="notice-wrap">
      <DataNotice
        title="Preview data"
        body="This is a sample Plex library. No Plex server is contacted in the browser preview. Connect a real server in the desktop app to browse your own files."
        tone="info"
      />
    </div>
  {/if}

  {#if backend}
    <form
      class="search-bar"
      onsubmit={(event) => {
        event.preventDefault();
        void runSearch(query);
      }}
    >
      <Icon name="search" size={17} />
      <input
        type="search"
        bind:value={query}
        placeholder="Search this Plex server"
        aria-label="Search this Plex server"
        spellcheck="false"
        disabled={status === "loading"}
      />
      {#if search}
        <button type="button" class="button-line" onclick={clearSearch}>
          Clear
        </button>
      {:else}
        <button
          type="submit"
          class="button-line"
          disabled={!query.trim() || status === "loading"}
        >
          Search
        </button>
      {/if}
    </form>
  {/if}

  {#if libraries.length > 0}
    <div class="libraries" role="group" aria-label="Plex libraries">
      {#each libraries as library (library.id)}
        <button
          class:active={library.itemId === selectedLibraryId}
          aria-pressed={library.itemId === selectedLibraryId}
          onclick={() => selectLibrary(library.itemId)}
        >
          <Icon name={library.libraryType === "show" ? "tv" : "film"} size={15} />
          <span>{library.title}</span>
        </button>
      {/each}
    </div>
  {/if}

  <p class="library-meta">
    {#if search}
      Search results for <b>{search}</b>
      {#if total > 0} · <span class="num">{total}</span> results{/if}
      {#if server} · {hostFromUrl(server.baseUrl)}{/if}
    {:else if selectedLibrary}
      {selectedLibrary.title}
      {#if total > 0} · <span class="num">{total}</span> items{/if}
      {#if server} · {hostFromUrl(server.baseUrl)}{/if}
    {:else if server}
      {hostFromUrl(server.baseUrl)}
    {/if}
  </p>

  {#if status === "loading" && items.length === 0}
    <p class="sr-only" role="status">Loading the Plex library</p>
    <div class="skeleton-wrap"><SkeletonRail variant="poster" count={8} /></div>
  {:else if items.length === 0}
    <PageEmpty
      icon={search ? "search" : "server"}
      title={search
        ? "No Plex results"
        : libraryKind === "show"
          ? "No shows in this Plex library"
          : "This Plex library is empty"}
      body={search
        ? `No titles matched "${search}" on this server. Try another title or clear the search.`
        : selectedLibrary
          ? `Marquee found no ${libraryKind === "show" ? "series" : "films"} in ${selectedLibrary.title}. Add media to Plex or choose another library.`
          : "Marquee found no movie or show libraries on this Plex server. Check the Plex libraries and try again."}
      primaryLabel={search ? "Clear search" : "Refresh"}
      onPrimary={search ? clearSearch : retry}
      secondaryLabel="Manage server"
      onSecondary={openSettings}
    />
  {:else}
    <div class="shelf" aria-live="polite">
      {#each items as item (item.id)}
        <PosterCard
          title={mediaItemToTitle(item)}
          href={mediaItemHref(item)}
          badge="Plex"
          showList={false}
          progressPercent={item.playedPercent ?? undefined}
        />
      {/each}
    </div>

    <div class="pager">
      <span class="num">Page {page}</span>
      {#if hasNext}
        <button class="button-line" onclick={loadMore} disabled={loadingMore}>
          {loadingMore ? "Loading..." : "Load more"}
          <Icon name="chevron-right" size={15} />
        </button>
      {:else}
        <span class="end">End of the shelf.</span>
      {/if}
    </div>
  {/if}
{/if}

<style>
  .setup {
    position: relative;
    overflow: hidden;
    padding: 30px 32px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background:
      radial-gradient(80% 130% at 4% 0, rgb(229 160 13 / 0.12), transparent 60%),
      radial-gradient(90% 120% at 100% 100%, rgb(180 83 9 / 0.1), transparent 62%),
      var(--panel);
  }

  .setup-head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 16px;
  }

  .setup-mark {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: var(--bg-2);
  }

  .setup-badge {
    padding: 2px 9px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .setup h2 {
    margin-top: 6px;
    font-family: var(--font-display);
    font-size: 32px;
    font-weight: 600;
    line-height: 1.1;
  }

  .setup-copy {
    max-width: 620px;
    margin-top: 8px;
    color: var(--ink-2);
    font-size: 15px;
    line-height: 1.65;
  }

  .setup-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 20px;
  }

  .setup-note {
    max-width: 660px;
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }

  .setup-note.preview-note {
    margin-top: 8px;
    padding-top: 0;
    border-top: 0;
  }

  .server-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    padding: 14px 16px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background: var(--panel);
  }

  .server-id {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .server-mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 40px;
    height: 40px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--bg-2);
  }

  .server-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .server-copy b {
    overflow: hidden;
    font-size: 15px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .server-copy span {
    color: var(--muted);
    font-size: 13px;
  }

  .server-tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    margin-left: auto;
  }

  .server-tools .button-line {
    min-height: 34px;
    padding: 6px 12px;
  }

  .server-tools .button-line:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .server-select select {
    height: 34px;
    max-width: 220px;
    padding: 0 10px;
    border: 1px solid var(--line-strong);
    border-radius: 9px;
    background: var(--raised);
    color: var(--ink);
    font-size: 13px;
  }

  .notice-wrap {
    margin-top: 16px;
  }

  .search-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 14px;
    padding: 5px 7px 5px 14px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--panel);
    color: var(--muted);
    transition: border-color 150ms ease-out;
  }

  .search-bar:focus-within {
    border-color: var(--line-strong);
  }

  .search-bar input {
    flex: 1;
    min-width: 0;
    padding: 8px 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
  }

  .search-bar input:focus {
    outline: none;
  }

  .search-bar input::placeholder {
    color: var(--muted);
  }

  .search-bar .button-line {
    min-height: 32px;
    padding: 5px 11px;
  }

  .libraries {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 18px;
  }

  .libraries button {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-height: 34px;
    padding: 6px 13px;
    border: 1px solid var(--line);
    border-radius: 9px;
    color: var(--muted);
    font-size: 13px;
    font-weight: 600;
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .libraries button:hover,
  .libraries button.active {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .libraries button.active {
    background: rgb(247 239 227 / 0.04);
  }

  .library-meta {
    margin-top: 16px;
    color: var(--muted);
    font-size: 13px;
  }

  .shelf {
    display: flex;
    flex-wrap: wrap;
    gap: 26px 16px;
    align-items: flex-start;
    margin-top: 18px;
  }

  .skeleton-wrap {
    margin-top: 18px;
  }

  .pager {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-top: 26px;
    color: var(--muted);
    font-size: 13px;
  }

  .pager .button-line {
    margin-left: auto;
  }

  .end {
    margin-left: auto;
  }

  @media (max-width: 900px) {
    .server-tools {
      width: 100%;
      margin-left: 0;
    }
  }
</style>
