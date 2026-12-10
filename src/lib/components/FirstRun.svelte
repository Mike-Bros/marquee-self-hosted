<script lang="ts">
  import { isWebBackend } from "../ipc";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import Icon from "./Icon.svelte";

  function useDemo(): void {
    app.restoreDemoSources();
    router.navigate("/home");
  }
</script>

<section class="first-run" aria-labelledby="first-run-title">
  <div class="wash" aria-hidden="true"></div>
  <div class="grain" aria-hidden="true"></div>

  <div class="lead">
    <p class="eyebrow">First run</p>
    <h1 id="first-run-title">Your cinema, one shelf.</h1>
    <p class="intro">
      Marquee gathers what you already watch. Declare the subscriptions you
      pay for, or connect a local server. No account needed, and no password
      sharing.
    </p>
    <div class="actions">
      <button class="button-paper" onclick={() => router.navigate("/settings")}>
        <Icon name="settings" size={17} />
        Choose sources
      </button>
      <button class="button-line" onclick={useDemo}>Use the demo catalogue</button>
    </div>
    <p class="demo-note">
      {isWebBackend()
        ? "Demo sources stay in this browser session only and are not written to your server settings. The demo catalogue needs no TMDB key."
        : "Sources are saved on this device. The demo catalogue needs no TMDB key."}
    </p>
  </div>

  <div class="steps">
    <article>
      <span class="step-icon"><Icon name="layers" size={20} /></span>
      <h2>Subscriptions</h2>
      <p>
        Netflix, Max, Hulu and more. You declare these yourself because
        streaming services expose no account API.
      </p>
      <span class="step-state">SUB</span>
    </article>
    <article>
      <span class="step-icon"><Icon name="server" size={20} /></span>
      <h2>Local servers</h2>
      <p>
        Connect Jellyfin or Plex and browse what is already on your network.
        Local playback arrives with the player.
      </p>
      <span class="step-state">LOCAL</span>
    </article>
    <article>
      <span class="step-icon"><Icon name="key" size={20} /></span>
      <h2>Metadata</h2>
      <p>
        TMDB fills in artwork, scores and availability. Add your own key in
        Settings, or keep browsing the demo catalogue.
      </p>
      <span class="step-state">KEY</span>
    </article>
  </div>
</section>

<style>
  .first-run {
    position: relative;
    min-height: 620px;
    overflow: hidden;
    padding: 118px 40px 40px;
    isolation: isolate;
    background:
      radial-gradient(720px 400px at 18% 10%, rgb(245 165 36 / 0.14), transparent 64%),
      radial-gradient(900px 520px at 92% 40%, rgb(180 83 9 / 0.16), transparent 60%),
      linear-gradient(160deg, #1a1108 0%, #100c07 58%, var(--bg) 100%);
  }

  .wash,
  .grain {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .wash {
    background:
      linear-gradient(90deg, rgb(8 5 2 / 0.55), transparent 58%),
      repeating-linear-gradient(115deg, rgb(247 239 227 / 0.02) 0 1px, transparent 1px 9px);
  }

  .grain {
    opacity: 0.45;
    mix-blend-mode: overlay;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='120' height='120'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2'/%3E%3CfeColorMatrix values='0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 .05 0'/%3E%3C/filter%3E%3Crect width='120' height='120' filter='url(%23n)'/%3E%3C/svg%3E");
  }

  .lead {
    position: relative;
    z-index: 1;
    max-width: 640px;
  }

  h1 {
    margin: 12px 0 12px;
    font-family: var(--font-display);
    font-size: 56px;
    font-weight: 600;
    line-height: 1.02;
    letter-spacing: 0.005em;
    text-wrap: balance;
  }

  .intro {
    max-width: 560px;
    color: var(--ink-2);
    font-size: 15px;
    line-height: 1.65;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 22px;
  }

  .demo-note {
    margin-top: 10px;
    color: var(--muted);
    font-size: 13px;
  }

  .steps {
    position: relative;
    z-index: 1;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    max-width: 920px;
    margin-top: 46px;
  }

  .steps article {
    position: relative;
    padding: 18px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background: rgb(23 18 9 / 0.72);
  }

  .step-icon {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    margin-bottom: 12px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    color: var(--ink-2);
  }

  .steps h2 {
    font-size: 15px;
    font-weight: 600;
  }

  .steps p {
    margin-top: 4px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }

  .step-state {
    display: inline-block;
    margin-top: 12px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
  }

  @media (max-width: 1180px) {
    .steps {
      grid-template-columns: 1fr;
      max-width: 620px;
    }
  }
</style>
