<script lang="ts">
  import { router } from "../router.svelte";
  import Icon from "./Icon.svelte";

  let {
    onReset,
  }: {
    onReset?: () => void;
  } = $props();
</script>

<section class="error-state" aria-labelledby="error-title">
  <p class="eyebrow">Something broke</p>
  <h1 id="error-title">The projector stopped.</h1>
  <p>
    This screen could not render. Your demo state is still here. Retry, or go
    back to Home.
  </p>
  <div class="actions">
    {#if onReset}
      <button class="button-paper" onclick={onReset}>
        <Icon name="refresh" size={17} />
        Try again
      </button>
    {/if}
    <button class="button-line" onclick={() => router.navigate("/home")}>
      <Icon name="home" size={16} />
      Back to Home
    </button>
  </div>
</section>

<style>
  .error-state {
    min-height: calc(100vh - var(--titlebar-h));
    padding: calc(var(--titlebar-h) + 96px) 40px 60px;
    background:
      radial-gradient(640px 360px at 12% 16%, rgb(180 83 9 / 0.11), transparent 62%),
      var(--bg);
  }

  h1 {
    max-width: 640px;
    margin: 12px 0 10px;
    font-family: var(--font-display);
    font-size: 56px;
    font-weight: 600;
    line-height: 1.02;
    letter-spacing: 0.005em;
    text-wrap: balance;
  }

  p {
    max-width: 520px;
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
</style>
