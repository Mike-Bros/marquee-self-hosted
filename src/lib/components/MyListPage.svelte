<script lang="ts">
  import { onMount } from "svelte";
  import { titleById } from "../data/demo";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import type { CatalogueTitle } from "../api";
  import AttributionFooter from "./AttributionFooter.svelte";
  import DataNotice from "./DataNotice.svelte";
  import PageEmpty from "./PageEmpty.svelte";
  import PosterCard from "./PosterCard.svelte";
  import SkeletonRail from "./SkeletonRail.svelte";

  onMount(() => {
    void app.refreshLibrary();
  });

  const demoItems = $derived(
    app.myList.flatMap((id) => {
      const title = titleById(id);
      return title ? [title] : [];
    }),
  );
  const liveItems = $derived(
    app.libraryEntries.flatMap((entry): CatalogueTitle[] =>
      entry.title ? [entry.title] : [],
    ),
  );
  const items = $derived(app.demo ? demoItems : liveItems);
  const loading = $derived(
    !app.demo && (app.libraryState === "loading" || app.libraryState === "idle"),
  );
  const failed = $derived(!app.demo && app.libraryState === "error");
</script>

<div class="page">
  <header class="list-head">
    <div>
      <p class="eyebrow">Library</p>
      <h1 class="page-title">My List</h1>
      <p class="subtitle">
        Saved for later. {items.length} {items.length === 1 ? "title" : "titles"}
        {app.demo ? "in this demo list." : "on this device."}
      </p>
    </div>
  </header>

  {#if failed}
    <DataNotice
      title="My List could not load"
      body={app.libraryError}
      actionLabel="Try again"
      onAction={() => void app.refreshLibrary(true)}
    />
  {/if}

  {#if loading}
    <p class="sr-only" role="status">Loading My List</p>
    <div class="skeleton-wrap"><SkeletonRail variant="poster" count={6} /></div>
  {:else if items.length === 0 && !failed}
    <PageEmpty
      icon="bookmark"
      title="Your list is empty"
      body={app.demo
        ? "Add films or series from Home with the My List pill. The list stays in memory for this demo."
        : "Add films or series from Home or Search with the My List pill. The list is saved on this device."}
      primaryLabel="Browse Home"
      onPrimary={() => router.navigate("/home")}
      secondaryLabel="Open search"
      onSecondary={() => {
        app.paletteOpen = true;
      }}
    />
  {:else if items.length > 0}
    <div class="shelf">
      {#each items as title (title.id)}
        <PosterCard {title} />
      {/each}
    </div>
    <p class="note">
      Removing a title updates Home, Up next and the sidebar count right away.
    </p>
  {/if}

  <AttributionFooter flush />
</div>

<style>
  .list-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 20px;
    margin-bottom: 24px;
  }

  .subtitle {
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .shelf {
    display: flex;
    flex-wrap: wrap;
    gap: 26px 16px;
    align-items: flex-start;
    margin-top: 20px;
  }

  .skeleton-wrap {
    margin-top: 20px;
  }

  .note {
    margin-top: 22px;
    color: var(--muted);
    font-size: 13px;
  }

  @media (max-width: 1180px) {
    .page-title {
      font-size: 48px;
    }
  }
</style>
