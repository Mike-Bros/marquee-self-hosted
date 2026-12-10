<script lang="ts">
  import { onMount } from "svelte";
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    title,
    subtitle,
    seeAllPath,
    children,
  }: {
    title: string;
    subtitle?: string;
    seeAllPath?: string;
    children: Snippet;
  } = $props();

  let railEl: HTMLDivElement | undefined = $state();
  let canLeft = $state(false);
  let canRight = $state(false);
  let overflowing = $state(false);
  const headingId = $derived(
    `rail-${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`,
  );

  function update(): void {
    if (!railEl) return;
    const max = railEl.scrollWidth - railEl.clientWidth;
    overflowing = max > 2;
    canLeft = railEl.scrollLeft > 2;
    canRight = railEl.scrollLeft < max - 2;
  }

  function scroll(direction: -1 | 1): void {
    if (!railEl) return;
    const smooth = !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    railEl.scrollBy({
      left: direction * railEl.clientWidth * 0.78,
      behavior: smooth ? "smooth" : "auto",
    });
  }

  onMount(() => {
    update();
    const observer = new ResizeObserver(update);
    const mutation = new MutationObserver(update);
    if (railEl) {
      observer.observe(railEl);
      mutation.observe(railEl, { childList: true });
    }
    window.addEventListener("resize", update);
    return () => {
      observer.disconnect();
      mutation.disconnect();
      window.removeEventListener("resize", update);
    };
  });
</script>

<section class="rail" aria-labelledby={headingId}>
  <div class="rail-head">
    <h2 id={headingId}>{title}</h2>
    {#if subtitle}
      <p>{subtitle}</p>
    {/if}
    {#if seeAllPath}
      <a class="see-all" href={`#${seeAllPath}`}>
        See all
        <Icon name="arrow-right" size={14} />
      </a>
    {/if}
    {#if overflowing}
      <div class="chev">
        <button
          onclick={() => scroll(-1)}
          aria-label={`Scroll ${title} left`}
          title="Scroll left"
          disabled={!canLeft}
        >
          <Icon name="chevron-left" size={15} />
        </button>
        <button
          onclick={() => scroll(1)}
          aria-label={`Scroll ${title} right`}
          title="Scroll right"
          disabled={!canRight}
        >
          <Icon name="chevron-right" size={15} />
        </button>
      </div>
    {/if}
  </div>

  <div
    class="row"
    class:fade-left={canLeft}
    class:fade-right={canRight}
    bind:this={railEl}
    onscroll={update}
  >
    {@render children()}
  </div>
</section>

<style>
  .rail {
    padding: 40px 0 0 24px;
  }

  .rail-head {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding-right: 24px;
    margin-bottom: 16px;
  }

  .rail-head h2 {
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 600;
    line-height: 1.2;
    letter-spacing: 0.005em;
    white-space: nowrap;
  }

  .rail-head p {
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .see-all {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 4px;
    margin-left: auto;
    color: var(--muted);
    font-size: 13px;
    font-weight: 600;
    transition: color 150ms ease-out;
  }

  .see-all:hover {
    color: var(--ink);
  }

  .chev {
    display: flex;
    flex: none;
    gap: 6px;
    opacity: 0;
    transition: opacity 150ms ease-out;
  }

  .rail:hover .chev,
  .rail:focus-within .chev {
    opacity: 1;
  }

  .chev button {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ink-2);
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .chev button:hover:not(:disabled) {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .chev button:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .row {
    display: flex;
    gap: 16px;
    padding: 2px 48px 8px 0;
    overflow-x: auto;
    scroll-snap-type: x proximity;
    scrollbar-width: none;
  }

  .row.fade-right {
    mask-image: linear-gradient(90deg, #000 0, #000 calc(100% - 40px), transparent);
  }

  .row.fade-left {
    mask-image: linear-gradient(90deg, transparent 0, #000 40px, #000 100%);
  }

  .row.fade-left.fade-right {
    mask-image: linear-gradient(
      90deg,
      transparent 0,
      #000 40px,
      #000 calc(100% - 40px),
      transparent
    );
  }

  .row::-webkit-scrollbar {
    display: none;
  }

  .row > :global(*) {
    scroll-snap-align: start;
  }
</style>
