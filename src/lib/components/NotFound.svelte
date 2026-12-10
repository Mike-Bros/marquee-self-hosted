<script lang="ts">
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import Icon from "./Icon.svelte";

  let {
    message = "That title is not on the reel.",
    detail = "The route or title does not exist in this demo catalogue.",
  }: {
    message?: string;
    detail?: string;
  } = $props();
</script>

<section class="not-found" aria-labelledby="not-found-title">
  <div class="wash" aria-hidden="true"></div>
  <p class="eyebrow">404 · Not found</p>
  <h1 id="not-found-title">{message}</h1>
  <p class="detail">{detail}</p>
  <div class="actions">
    <button class="button-paper" onclick={() => router.navigate("/home")}>
      <Icon name="home" size={17} />
      Back to Home
    </button>
    <button class="button-line" onclick={() => {
      app.paletteOpen = true;
    }}>
      <Icon name="search" size={16} />
      Open search
    </button>
  </div>
  <div class="reel" aria-hidden="true">
    <span>MARQUEE</span>
    <span>NO SHOWING</span>
    <span>TRY ANOTHER ROUTE</span>
  </div>
</section>

<style>
  .not-found {
    position: relative;
    min-height: calc(100vh - var(--titlebar-h));
    padding: calc(var(--titlebar-h) + 96px) 40px 60px;
    overflow: hidden;
    isolation: isolate;
    background:
      radial-gradient(720px 400px at 14% 18%, rgb(180 83 9 / 0.13), transparent 62%),
      linear-gradient(160deg, #17100a 0%, var(--bg) 60%);
  }

  .wash {
    position: absolute;
    inset: 0;
    z-index: -1;
    background:
      repeating-linear-gradient(115deg, rgb(247 239 227 / 0.018) 0 1px, transparent 1px 10px),
      linear-gradient(90deg, rgb(8 5 2 / 0.5), transparent 55%);
  }

  h1 {
    max-width: 700px;
    margin: 12px 0 10px;
    font-family: var(--font-display);
    font-size: 56px;
    font-weight: 600;
    line-height: 1.02;
    letter-spacing: 0.005em;
    text-wrap: balance;
  }

  .detail {
    max-width: 540px;
    color: var(--ink-2);
    font-size: 15px;
    line-height: 1.65;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 24px;
  }

  .reel {
    display: flex;
    gap: 20px;
    max-width: 760px;
    margin-top: 80px;
    padding: 14px 18px;
    border-top: 1px solid var(--line);
    border-bottom: 1px solid var(--line);
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    opacity: 0.7;
  }
</style>
