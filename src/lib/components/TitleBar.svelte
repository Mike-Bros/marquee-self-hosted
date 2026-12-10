<script lang="ts">
  import { titleById } from "../data/demo";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import Icon from "./Icon.svelte";
  import WindowControls from "./WindowControls.svelte";

  const route = $derived(router.route);
  const detailTitle = $derived(
    route.name === "detail" ? titleById(route.id)?.title : undefined,
  );
  const pageLabel = $derived.by(() => {
    switch (route.name) {
      case "home":
        return "Home";
      case "movies":
        return "Movies";
      case "shows":
        return "Shows";
      case "anime":
        return "Anime";
      case "my-list":
        return "My List";
      case "history":
        return "History";
      case "settings":
        return "Settings";
      case "help":
        return "Help";
      case "search":
        return "Search";
      case "detail":
        return detailTitle ?? "Title";
      case "not-found":
        return "Not found";
      default:
        return "Marquee";
    }
  });

  function goBack(): void {
    router.back("/home");
  }
</script>

<header class="titlebar" data-tauri-drag-region>
  {#if route.name === "detail" || route.name === "not-found"}
    <button class="back" onclick={goBack} aria-label="Go back" title="Back">
      <Icon name="arrow-left" size={16} />
      <span>Back</span>
      {#if detailTitle}
        <span class="back-title">{detailTitle}</span>
      {/if}
    </button>
  {:else}
    <span class="crumb">{pageLabel}</span>
  {/if}

  <button
    class="search-pill"
    onclick={() => {
      app.paletteOpen = true;
    }}
    aria-label="Search titles and actions. Press Control K."
    title="Search (Ctrl K)"
  >
    <Icon name="search" size={16} />
    <span class="search-label">Search movies, shows, anime</span>
    <kbd>Ctrl K</kbd>
  </button>

  <WindowControls />
</header>

<style>
  .titlebar {
    position: absolute;
    inset: 0 0 auto;
    z-index: 40;
    display: flex;
    align-items: center;
    gap: 12px;
    height: var(--titlebar-h);
    padding: 0 6px 0 20px;
    background: linear-gradient(rgb(8 5 2 / 0.55), transparent);
    backdrop-filter: blur(16px);
    user-select: none;
  }

  .crumb {
    min-width: 0;
    max-width: 260px;
    overflow: hidden;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    max-width: 380px;
    padding: 5px 8px;
    border-radius: 8px;
    color: var(--ink-2);
    font-size: 13px;
    transition: background-color 150ms ease-out;
  }

  .back:hover {
    background: rgb(247 239 227 / 0.07);
  }

  .back-title {
    overflow: hidden;
    color: var(--ink);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .search-pill {
    display: flex;
    flex: 0 1 300px;
    align-items: center;
    gap: 9px;
    min-width: 150px;
    height: 34px;
    margin-left: auto;
    padding: 0 8px 0 11px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: rgb(12 9 6 / 0.55);
    color: var(--muted);
    font-size: 13px;
    text-align: left;
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .search-pill:hover {
    border-color: var(--ink-2);
    color: var(--ink-2);
  }

  .search-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  kbd {
    flex: none;
    margin-left: auto;
    padding: 1px 6px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    background: rgb(247 239 227 / 0.08);
    color: var(--ink-2);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
  }

  @media (max-width: 1180px) {
    .search-label {
      display: none;
    }

    .search-pill {
      flex-basis: 150px;
    }
  }
</style>
