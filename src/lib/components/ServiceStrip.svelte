<script lang="ts">
  import { onMount } from "svelte";
  import { providers, providerById } from "../data/demo";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import Icon from "./Icon.svelte";
  import ProviderMark from "./ProviderMark.svelte";

  let stripEl: HTMLDivElement | undefined = $state();
  let canLeft = $state(false);
  let canRight = $state(false);

  const activeProvider = $derived(
    app.activeSource === "all" ? undefined : providerById(app.activeSource),
  );
  const summary = $derived.by(() => {
    if (!app.hasSources) return "No sources yet";
    const parts: string[] = [];
    parts.push(
      `${app.subscribedCount} subscribed`,
    );
    parts.push(`${app.localCount} connected`);
    return parts.join(" · ");
  });

  function stateLabel(id: (typeof providers)[number]["id"]): string {
    const state = app.sourceState(id);
    return state === "subscribed" ? "Subscribed" : state === "local" ? "Connected local server" : "Not in your sources";
  }

  function update(): void {
    if (!stripEl) return;
    const max = stripEl.scrollWidth - stripEl.clientWidth;
    canLeft = stripEl.scrollLeft > 2;
    canRight = stripEl.scrollLeft < max - 2;
  }

  onMount(() => {
    update();
    const observer = new ResizeObserver(update);
    if (stripEl) observer.observe(stripEl);
    window.addEventListener("resize", update);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", update);
    };
  });
</script>

<section class="strip-section" aria-labelledby="sources-title">
  <div class="strip-head" title="SUB is declared by you. LOCAL is a connected Jellyfin or Plex server.">
    <h2 id="sources-title" class="eyebrow">Sources</h2>
    <p>{summary} <span class="head-note">· filters Home</span></p>
    {#if activeProvider}
      <p class="active-filter">
        Filtering by <strong>{activeProvider.name}</strong>
        <button
          class="clear-filter"
          onclick={() => app.setSourceFilter("all")}
          aria-label="Clear source filter"
        >
          Clear
        </button>
      </p>
    {/if}
  </div>

  <div class="strip-mask" class:fade-left={canLeft} class:fade-right={canRight}>
    <div
      class="strip"
      bind:this={stripEl}
      onscroll={update}
      role="toolbar"
      aria-label="Filter Home by source"
    >
      <button
        class="svc all"
        aria-pressed={app.activeSource === "all"}
        onclick={() => app.setSourceFilter("all")}
        title="Show all sources"
      >
        <Icon name="layers" size={17} />
        <span>All</span>
      </button>

      {#each providers as provider}
        {@const state = app.sourceState(provider.id)}
        <button
          class="svc"
          class:local={provider.local}
          aria-pressed={app.activeSource === provider.id}
          onclick={() => app.setSourceFilter(provider.id)}
          aria-label={`Filter Home by ${provider.name}. ${stateLabel(provider.id)}.`}
          title={`Filter by ${provider.name} (${stateLabel(provider.id).toLowerCase()})`}
        >
          <ProviderMark provider={provider} height={provider.local ? 17 : 21} />
          {#if state === "subscribed"}
            <span class="st">SUB</span>
          {:else if state === "local"}
            <span class="st">LOCAL</span>
          {/if}
        </button>
      {/each}

      <button
        class="svc manage"
        onclick={() => router.navigate("/settings")}
        title="Manage sources"
      >
        <Icon name="plus" size={15} />
        <span>Manage</span>
      </button>
    </div>
  </div>
</section>

<style>
  .strip-section {
    padding: 20px 24px 0;
  }

  .strip-head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 8px 10px;
    margin-bottom: 9px;
  }

  .strip-head .eyebrow {
    color: var(--ink-2);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.14em;
  }

  .strip-head p {
    color: var(--muted);
    font-size: 13px;
  }

  .head-note {
    color: var(--muted);
  }

  .active-filter {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    margin-left: auto;
  }

  .active-filter strong {
    color: var(--ink);
    font-weight: 600;
  }

  .clear-filter {
    padding: 1px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 600;
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .clear-filter:hover {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .strip-mask {
    overflow: hidden;
  }

  .strip-mask.fade-right {
    mask-image: linear-gradient(90deg, #000 calc(100% - 40px), transparent);
  }

  .strip-mask.fade-left {
    mask-image: linear-gradient(90deg, transparent 0, #000 40px, #000 100%);
  }

  .strip-mask.fade-left.fade-right {
    mask-image: linear-gradient(
      90deg,
      transparent 0,
      #000 40px,
      #000 calc(100% - 40px),
      transparent
    );
  }

  .strip {
    display: flex;
    gap: 10px;
    padding: 2px 48px 4px 0;
    overflow-x: auto;
    scroll-snap-type: x proximity;
    scrollbar-width: none;
  }

  .strip::-webkit-scrollbar {
    display: none;
  }

  .svc {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    gap: 9px;
    height: 48px;
    min-width: 126px;
    padding: 0 15px;
    border: 1px solid var(--line);
    border-radius: var(--radius-art);
    background: var(--panel);
    /* One ink variable drives the label, the icon and the SUB badge, so a
       hover that changes the tile changes every piece of text with it. */
    --pill-ink: var(--muted);
    --pill-muted: var(--muted);
    --pill-hover-bg: #f7efe3;
    --pill-hover-ink: #171209;
    --pill-hover-muted: #5f5548;
    --pill-hover-line: #ddd0bb;
    color: var(--pill-ink);
    scroll-snap-align: start;
    /* At rest every logo is inverted to white, which reads on the dark tile. */
    --provider-filter: brightness(0) invert(1);
    --provider-opacity: 0.82;
    --provider-label: var(--pill-ink);
    transition:
      border-color 150ms ease-out,
      background-color 150ms ease-out,
      color 150ms ease-out;
  }

  .svc[aria-pressed="true"] {
    border-color: var(--ink-2);
    background: var(--raised);
    --pill-ink: var(--ink);
    --pill-muted: var(--ink-2);
    --provider-opacity: 1;
  }

  .svc.local {
    min-width: 152px;
  }

  .svc.all {
    min-width: 72px;
    gap: 7px;
    font-size: 13px;
    font-weight: 600;
  }

  .svc.manage {
    min-width: 104px;
    gap: 6px;
    border-style: dashed;
    font-size: 13px;
    font-weight: 600;
  }

  /* Hover lifts the pill onto a light tile. That is what makes a dark original
     logo such as Apple TV+ readable: on the dark resting tile only the
     inverted white version shows. Declared last so it also wins on a pill that
     is already selected. */
  .svc:hover,
  .svc:focus-visible {
    border-color: var(--pill-hover-line);
    background: var(--pill-hover-bg);
    --pill-ink: var(--pill-hover-ink);
    --pill-muted: var(--pill-hover-muted);
    --provider-filter: none;
    --provider-opacity: 1;
  }

  .svc.manage:hover,
  .svc.manage:focus-visible {
    border-style: solid;
  }

  .st {
    color: var(--pill-muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
  }
</style>
