<script lang="ts">
  import { episodeKey, providerById, titleById, upNextSeeds } from "../data/demo";
  import { pluralize } from "../format";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import Icon from "./Icon.svelte";
  import type { IconName } from "../icons";
  import type { ProviderId } from "../types";
  import type { RouteName } from "../router.svelte";
  import ProviderMark from "./ProviderMark.svelte";

  const route = $derived(router.route);
  const sidebarSources: ProviderId[] = ["netflix", "max"];
  const jellyfin = providerById("jellyfin");
  const plex = providerById("plex");
  const jellyfinActive = $derived(
    route.name === "jellyfin" || route.name === "jellyfin-item",
  );
  const plexActive = $derived(
    route.name === "plex" || route.name === "plex-item",
  );
  const extensionsActive = $derived(route.name === "extensions");
  const otherSources = $derived(
    app.subscribed.length + app.localConnected.length > 0,
  );

  const nextItem = $derived(
    upNextSeeds
      .filter((item) => app.isInMyList(item.titleId))
      .find(
        (item) =>
          item.flag === "next" &&
          !app.watchedEpisodes.includes(
            episodeKey(item.titleId, item.season, item.number),
          ),
      ) ?? upNextSeeds
        .filter((item) => app.isInMyList(item.titleId))
        .find(
          (item) =>
            !app.watchedEpisodes.includes(
              episodeKey(item.titleId, item.season, item.number),
            ),
        ),
  );

  const nextTitle = $derived(
    app.demo
      ? nextItem
        ? titleById(nextItem.titleId)
        : undefined
      : app.libraryEntries.find(
          (entry) => entry.title && entry.progress && entry.title.kind !== "film",
        )?.title,
  );
  const liveProgress = $derived(
    app.demo
      ? undefined
      : app.libraryEntries.find(
          (entry) => entry.title && entry.progress && entry.title.kind !== "film",
        )?.progress,
  );
  const unwatchedInList = $derived(
    app.demo
      ? upNextSeeds.filter(
          (item) =>
            app.isInMyList(item.titleId) &&
            !app.watchedEpisodes.includes(
              episodeKey(item.titleId, item.season, item.number),
            ),
        ).length
      : app.libraryEntries.filter(
          (entry) => entry.title && entry.title.kind === "series",
        ).length,
  );

  function detailKind(): "film" | "series" | "anime" | undefined {
    if (route.name !== "detail") return undefined;
    const title = titleById(route.id);
    if (title) return title.kind;
    if (route.id.includes(":tv:")) return "series";
    if (route.id.includes(":movie:")) return "film";
    return undefined;
  }

  function navActive(name: RouteName): boolean {
    if (route.name === name) return true;
    if (route.name !== "detail") return false;
    const kind = detailKind();
    if (!kind) return false;
    if (name === "movies") return kind === "film";
    if (name === "shows") return kind === "series";
    if (name === "anime") return kind === "anime";
    return false;
  }

  function nav(name: RouteName): void {
    if (name === "detail") return;
    router.navigate(`/${name}`);
  }

  function openSource(id: ProviderId): void {
    if (app.sourceState(id) === "none") {
      router.navigate("/settings");
      return;
    }
    app.setSourceFilter(id);
    router.navigate("/home");
  }

  function openJellyfin(): void {
    router.navigate("/jellyfin");
  }

  function openPlex(): void {
    router.navigate("/plex");
  }

  const browseItems: { name: RouteName; label: string; icon: IconName }[] = [
    { name: "home", label: "Home", icon: "home" },
    { name: "movies", label: "Movies", icon: "film" },
    { name: "shows", label: "Shows", icon: "tv" },
    { name: "anime", label: "Anime", icon: "sparkles" },
  ];
</script>

<aside class="sidebar" aria-label="Primary navigation">
  <a class="brand" href="#/home" aria-label="Marquee home">
    <span class="brand-mark" aria-hidden="true"><Icon name="marquee" size={18} /></span>
    <span class="brand-name">Marquee</span>
  </a>

  <nav class="nav">
    <div class="nav-group">
      <h2 class="nav-label">Browse</h2>
      {#each browseItems as item}
        <button
          class="nav-item"
          class:active={navActive(item.name)}
          aria-current={navActive(item.name) ? "page" : undefined}
          onclick={() => nav(item.name)}
        >
          <Icon name={item.icon} size={20} className="nav-icon" />
          <span>{item.label}</span>
        </button>
      {/each}
    </div>

    <div class="nav-group">
      <h2 class="nav-label">Library</h2>
      <button
        class="nav-item"
        class:active={navActive("my-list")}
        aria-current={navActive("my-list") ? "page" : undefined}
        onclick={() => nav("my-list")}
      >
        <Icon name="bookmark" size={20} className="nav-icon" />
        <span>My List</span>
        <span class="count num">{app.myListCount}</span>
      </button>
      <button
        class="nav-item"
        class:active={navActive("history")}
        aria-current={navActive("history") ? "page" : undefined}
        onclick={() => nav("history")}
      >
        <Icon name="clock" size={20} className="nav-icon" />
        <span>History</span>
      </button>
      <button
        class="nav-item"
        class:active={navActive("calendar")}
        aria-current={navActive("calendar") ? "page" : undefined}
        onclick={() => nav("calendar")}
      >
        <Icon name="calendar" size={20} className="nav-icon" />
        <span>Calendar</span>
      </button>
    </div>

    <div class="nav-group sources">
      <h2 class="nav-label">Sources</h2>
      <button
        class="nav-item source-item"
        class:active={jellyfinActive}
        aria-current={jellyfinActive ? "page" : undefined}
        onclick={openJellyfin}
        title={app.jellyfinConnected
          ? `Open ${app.jellyfinServer?.name ?? "Jellyfin"}`
          : "Setup needed: add a Jellyfin server in Settings"}
      >
        <span class="source-mark">
          <ProviderMark provider={jellyfin} height={16} showLocalName={false} />
        </span>
        <span class="source-name">Jellyfin</span>
        <span
          class="src-state"
          class:off={!app.jellyfinConnected}
          class:setup={!app.jellyfinConnected}
        >
          {app.jellyfinConnected ? "CONNECTED" : "SETUP NEEDED"}
        </span>
      </button>
      <button
        class="nav-item source-item"
        class:active={plexActive}
        aria-current={plexActive ? "page" : undefined}
        onclick={openPlex}
        title={app.plexConnected
          ? `Open ${app.plexServer?.name ?? "Plex"}`
          : "Setup needed: add a Plex server in Settings"}
      >
        <span class="source-mark">
          <ProviderMark provider={plex} height={16} showLocalName={false} />
        </span>
        <span class="source-name">Plex</span>
        <span
          class="src-state"
          class:off={!app.plexConnected}
          class:setup={!app.plexConnected}
        >
          {app.plexConnected ? "CONNECTED" : "SETUP NEEDED"}
        </span>
      </button>
      <button
        class="nav-item source-item"
        class:active={extensionsActive}
        aria-current={extensionsActive ? "page" : undefined}
        onclick={() => router.navigate("/extensions")}
        title="Open the extension host and built-in Public Domain package"
      >
        <span class="source-mark"><Icon name="layers" size={16} /></span>
        <span class="source-name">Extensions</span>
        <span class="src-state">BUILT IN</span>
      </button>
      {#if otherSources}
        {#each sidebarSources as sourceId}
          {@const source = providerById(sourceId)}
          {@const state = app.sourceState(sourceId)}
          <button
            class="nav-item source-item"
            class:active={route.name === "home" && app.activeSource === sourceId}
            aria-pressed={route.name === "home" && app.activeSource === sourceId}
            onclick={() => openSource(sourceId)}
            title={state === "none"
              ? `${source.name} is off. Open Settings.`
              : `Filter Home by ${source.name}`}
          >
            <span class="source-mark">
              {#if source.local}
                <ProviderMark provider={source} height={16} showLocalName={false} />
              {:else}
                <span
                  class="source-letter"
                  style:--source-color={source.brandColor}
                  aria-hidden="true"
                >
                  {source.name.charAt(0)}
                </span>
              {/if}
            </span>
            <span class="source-name">{source.name}</span>
            <span class="src-state" class:off={state === "none"}>
              {state === "subscribed" ? "SUB" : state === "local" ? "LOCAL" : "OFF"}
            </span>
          </button>
        {/each}
        <button class="manage-link" onclick={() => router.navigate("/settings")}>
          <Icon name="settings" size={14} />
          <span>Manage sources</span>
        </button>
      {:else if !app.jellyfinConnected && !app.plexConnected}
        <div class="source-empty">
          <p>No sources yet.</p>
          <button class="manage-link" onclick={() => router.navigate("/settings")}>
            <Icon name="plus" size={14} />
            <span>Choose sources</span>
          </button>
        </div>
      {/if}
    </div>

    <div class="nav-group app-group">
      <button
        class="nav-item"
        class:active={navActive("settings")}
        onclick={() => nav("settings")}
      >
        <Icon name="settings" size={20} className="nav-icon" />
        <span>Settings</span>
      </button>
      <button
        class="nav-item"
        class:active={navActive("help")}
        onclick={() => nav("help")}
      >
        <Icon name="help" size={20} className="nav-icon" />
        <span>Help</span>
      </button>
    </div>
  </nav>

  {#if !app.sidebarPromoDismissed && app.hasSources}
    <section class="side-promo" aria-labelledby="side-promo-title">
      <button
        class="promo-dismiss"
        onclick={() => app.dismissSidebarPromo()}
        aria-label="Dismiss up next card"
        title="Dismiss"
      >
        <Icon name="close" size={14} />
      </button>
      <h2 id="side-promo-title">Up next</h2>
      {#if nextTitle}
        <p>
          <span class="promo-title">{nextTitle.title}</span>
          {#if app.demo && nextItem}
            <span class="num">S{nextItem.season} E{nextItem.number}</span>
          {:else if liveProgress && liveProgress.season !== null && liveProgress.episode !== null}
            <span class="num">S{liveProgress.season} E{liveProgress.episode}</span>
          {/if}
          {#if unwatchedInList > 0}
            <span>· {unwatchedInList} unwatched {pluralize(unwatchedInList, "episode", "episodes")} in My List.</span>
          {:else}
            <span>· ready when you are.</span>
          {/if}
        </p>
      {:else}
        <p>Nothing queued. Add a title from Home to build the next watch.</p>
      {/if}
      <button class="promo-button" onclick={() => router.navigate("/my-list")}>
        Open queue
      </button>
    </section>
  {/if}
</aside>

<style>
  .sidebar {
    display: flex;
    flex: none;
    flex-direction: column;
    width: var(--sidebar-w);
    height: 100vh;
    padding: 20px 14px 16px;
    overflow-y: auto;
    background: var(--sidebar);
    border-right: 1px solid var(--line);
    scrollbar-width: none;
  }

  .sidebar::-webkit-scrollbar {
    display: none;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 2px 10px 18px;
    border-radius: 10px;
  }

  .brand-mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 30px;
    height: 30px;
    border: 1px solid var(--line-strong);
    border-radius: 9px;
    color: var(--ink);
  }

  .brand-name {
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 600;
    letter-spacing: 0.005em;
    color: var(--ink);
  }

  .nav {
    display: flex;
    flex-direction: column;
  }

  .nav-group {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .nav-label {
    padding: 13px 10px 6px;
    color: var(--muted);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.14em;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 38px;
    padding: 8px 10px;
    border-radius: 10px;
    color: var(--ink-2);
    font-size: 15px;
    font-weight: 500;
    text-align: left;
    transition:
      background-color 150ms ease-out,
      color 150ms ease-out;
  }

  .nav-item:hover {
    background: rgb(247 239 227 / 0.05);
    color: var(--ink);
  }

  .nav-item.active {
    background: rgb(247 239 227 / 0.06);
    box-shadow: inset 2px 0 0 var(--ember);
    color: var(--ink);
  }

  .count {
    margin-left: auto;
    padding: 1px 8px;
    border-radius: 20px;
    background: rgb(247 239 227 / 0.1);
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 600;
  }

  .source-item {
    gap: 10px;
    min-height: 36px;
    padding-top: 7px;
    padding-bottom: 7px;
  }

  .source-mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 22px;
    height: 20px;
    --provider-opacity: 0.7;
    --provider-max-width: 18px;
  }

  .source-letter {
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 700;
    line-height: 1;
    opacity: 0.9;
    transition: color 150ms ease-out;
  }

  .source-item:hover .source-letter,
  .source-item.active .source-letter {
    color: var(--source-color);
  }

  .source-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .src-state {
    margin-left: auto;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
  }

  .src-state.off {
    color: #776b5a;
  }

  .src-state.setup {
    color: #d6a15a;
    font-size: 10px;
    letter-spacing: 0.04em;
  }

  .manage-link {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    margin: 5px 10px 0;
    padding: 5px 0;
    color: var(--muted);
    font-size: 13px;
    font-weight: 500;
    text-align: left;
    transition: color 150ms ease-out;
  }

  .manage-link:hover {
    color: var(--ink);
  }

  .source-empty {
    padding: 2px 10px 0;
  }

  .source-empty p {
    color: var(--muted);
    font-size: 13px;
  }

  .source-empty .manage-link {
    margin-left: 0;
    padding: 4px 0;
  }

  .app-group {
    margin-top: 6px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
  }

  .side-promo {
    position: relative;
    margin-top: auto;
    padding: 14px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
  }

  .side-promo h2 {
    padding-right: 24px;
    font-size: 15px;
    font-weight: 600;
  }

  .side-promo p {
    margin: 4px 0 11px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.5;
  }

  .promo-title {
    color: var(--ink-2);
    font-weight: 600;
  }

  .promo-dismiss {
    position: absolute;
    top: 7px;
    right: 7px;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 7px;
    color: var(--muted);
    transition:
      background-color 150ms ease-out,
      color 150ms ease-out;
  }

  .promo-dismiss:hover {
    background: rgb(247 239 227 / 0.08);
    color: var(--ink);
  }

  .promo-button {
    width: 100%;
    padding: 9px;
    border-radius: 10px;
    background: var(--ink);
    color: var(--bg);
    font-size: 13px;
    font-weight: 600;
    transition:
      transform 150ms ease-out,
      background-color 150ms ease-out;
  }

  .promo-button:hover {
    transform: translateY(-1px);
    background: #fffaf2;
  }

  @media (max-height: 760px) {
    .side-promo {
      display: none;
    }
  }
</style>
