<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    manifestUrl,
    host,
    preview = false,
    installing = false,
    error = "",
    onInstall,
    onClose,
  }: {
    manifestUrl: string;
    host: string;
    preview?: boolean;
    installing?: boolean;
    error?: string;
    onInstall: () => void;
    onClose: () => void;
  } = $props();

  let dialogEl: HTMLDivElement | undefined = $state();
  let previousFocus: HTMLElement | null = null;
  let consent = $state(false);

  const installDisabled = $derived(preview || installing || !consent);

  onMount(() => {
    previousFocus =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    void tick().then(() => {
      dialogEl?.focus();
    });
  });

  onDestroy(() => {
    previousFocus?.focus();
  });

  function close(): void {
    if (!installing) onClose();
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key !== "Tab" || !dialogEl) return;
    const focusable = Array.from(
      dialogEl.querySelectorAll<HTMLElement>(
        'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((element) => element.offsetParent !== null);
    if (focusable.length === 0) {
      event.preventDefault();
      dialogEl.focus();
      return;
    }
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (!first || !last) return;
    if (document.activeElement === dialogEl) {
      event.preventDefault();
      (event.shiftKey ? last : first).focus();
      return;
    }
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }
</script>

<div class="backdrop" role="presentation" onclick={close}>
  <div
    class="sheet"
    role="dialog"
    aria-modal="true"
    aria-labelledby="stremio-permission-title"
    aria-describedby="stremio-permission-intro"
    tabindex="-1"
    bind:this={dialogEl}
    onclick={(event) => event.stopPropagation()}
    onkeydown={onKeydown}
  >
    <header class="sheet-head">
      <div>
        <p class="eyebrow">Permission sheet</p>
        <h2 id="stremio-permission-title">Add a Stremio addon</h2>
        <p class="sheet-id">
          <span class="mono">{host}</span>
        </p>
      </div>
      <div class="head-badges">
        <span class="unsigned-badge">Unsigned</span>
        {#if preview}
          <span class="preview-badge">Preview data</span>
        {/if}
        <button
          class="icon-button"
          type="button"
          aria-label="Close permission sheet"
          onclick={close}
          disabled={installing}
        >
          <Icon name="close" size={16} />
        </button>
      </div>
    </header>

    <div class="sheet-body">
      <section class="honesty" aria-labelledby="honesty-title">
        <span class="honesty-icon" aria-hidden="true"><Icon name="info" size={18} /></span>
        <div>
          <h3 id="honesty-title">This addon is not verified.</h3>
          <p id="stremio-permission-intro">
            {#if preview}
              Preview data. In the desktop app, Marquee fetches the manifest from the URL you entered, checks that it offers catalogue, metadata, streams or subtitles, and stores only the addon id, name, version and manifest text. No publisher signature or review is attached.
            {:else}
              Marquee will fetch the manifest from the URL you entered, check that it offers catalogue, metadata, streams or subtitles, and store only the addon id, name, version and manifest text. No publisher signature or review is attached.
            {/if}
            The manifest URL below is the only address Marquee contacts for setup.
          </p>
          <p class="manifest-line mono">{manifestUrl}</p>
        </div>
      </section>

      <section class="section" aria-labelledby="asks-title">
        <div class="section-head">
          <h3 id="asks-title">What it asks for</h3>
          <span class="section-meta">Computed from the manifest on install</span>
        </div>
        <dl class="fact-grid">
          <div><dt>Trust</dt><dd>Unsigned</dd></div>
          <div><dt>Manifest host</dt><dd class="mono">{host}</dd></div>
          <div><dt>Resources</dt><dd>Catalogue, meta, stream or subtitles</dd></div>
          <div><dt>Types</dt><dd>Movie and series</dd></div>
          <div><dt>Id prefixes</dt><dd class="mono">Shown after install</dd></div>
          <div><dt>Storage</dt><dd>SQLite row, no tokens</dd></div>
          <div><dt>Streams</dt><dd>Fetched live, never stored</dd></div>
          <div><dt>Enabled</dt><dd>On after you consent</dd></div>
        </dl>
        <p class="list-note">
          After install, the addon row shows its real resources, types and id prefixes from the fetched manifest. A disabled addon is never queried. A catalog only addon never returns streams in detail.
        </p>
      </section>

      <section class="section" aria-labelledby="cannot-title">
        <div class="section-head">
          <h3 id="cannot-title">What it cannot do</h3>
        </div>
        <ul class="cannot-list">
          <li>No filesystem, child process, environment variable or OS access.</li>
          <li>No access to your TMDB key, Jellyfin token or Plex token.</li>
          <li>No DRM or paid-service playback inside Marquee. DRM stays a browser handoff.</li>
          <li>No playback URL reaches the player. Playable files and web links open in the browser only.</li>
          <li>No private hosts. Manifests and streams must use public https.</li>
        </ul>
      </section>

      <label class="consent-row">
        <input type="checkbox" bind:checked={consent} disabled={preview || installing} />
        <span>I understand this addon is unsigned and I want Marquee to fetch its manifest and store it.</span>
      </label>

      {#if error}
        <p class="install-error" role="alert">{error}</p>
      {/if}
    </div>

    <footer class="sheet-foot">
      <p class="foot-note">
        {#if preview}
          Preview data. A real install runs in the desktop app and fetches the manifest through Rust. Nothing is installed here.
        {:else}
          Install stores the reviewed manifest and enables the addon. You can disable or remove it later.
        {/if}
      </p>
      <div class="foot-actions">
        <button class="button-line" type="button" onclick={close} disabled={installing}>
          Cancel
        </button>
        <button
          class="button-paper"
          type="button"
          onclick={onInstall}
          disabled={installDisabled}
        >
          <Icon name="plus" size={15} />
          {#if installing}
            Installing...
          {:else if preview}
            Install in the desktop app
          {:else}
            Install addon
          {/if}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 70;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: clamp(24px, 6vh, 64px) 20px 24px;
    overflow-y: auto;
    background: rgb(8 5 2 / 0.72);
    backdrop-filter: blur(9px);
    animation: overlay-in 150ms ease-out;
  }

  .sheet {
    display: flex;
    flex-direction: column;
    width: min(720px, calc(100vw - 40px));
    max-height: calc(100vh - 96px);
    overflow: hidden;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-overlay);
    background: rgb(23 18 9 / 0.97);
    box-shadow: var(--shadow-panel);
    animation: panel-in 200ms ease-out;
  }

  .sheet-head {
    display: flex;
    flex: none;
    align-items: flex-start;
    justify-content: space-between;
    gap: 18px;
    padding: 20px 22px 16px;
    border-bottom: 1px solid var(--line);
  }

  .sheet-head h2 {
    margin-top: 3px;
    font-family: var(--font-display);
    font-size: 28px;
    font-weight: 600;
    line-height: 1.1;
  }

  .sheet-id {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 5px;
    color: var(--muted);
    font-size: 12px;
  }

  .head-badges {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 7px;
  }

  .unsigned-badge,
  .preview-badge {
    padding: 3px 8px;
    border: 1px solid rgb(214 161 90 / 0.5);
    border-radius: 20px;
    color: #d6a15a;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    white-space: nowrap;
  }

  .preview-badge {
    border-color: var(--line-strong);
    color: var(--ink-2);
  }

  .icon-button {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border: 1px solid var(--line);
    border-radius: 8px;
    color: var(--muted);
  }

  .icon-button:hover:not(:disabled) {
    color: var(--ink);
    border-color: var(--line-strong);
  }

  .sheet-body {
    min-height: 0;
    padding: 18px 22px 20px;
    overflow-y: auto;
  }

  .honesty {
    display: flex;
    gap: 12px;
    padding: 13px 14px;
    border: 1px solid rgb(214 161 90 / 0.35);
    border-radius: 12px;
    background: rgb(214 161 90 / 0.07);
  }

  .honesty-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    color: #d6a15a;
  }

  .honesty h3 {
    font-size: 14px;
    font-weight: 600;
  }

  .honesty p {
    margin-top: 3px;
    color: var(--ink-2);
    font-size: 13px;
    line-height: 1.55;
  }

  .manifest-line {
    margin-top: 8px;
    padding: 8px 10px;
    overflow-wrap: anywhere;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--bg);
    font-size: 11px;
  }

  .section {
    margin-top: 18px;
  }

  .section-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 9px;
  }

  .section-head h3 {
    font-size: 14px;
    font-weight: 600;
  }

  .section-meta {
    color: var(--muted);
    font-size: 12px;
  }

  .fact-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 1px;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--line);
  }

  .fact-grid div {
    padding: 8px 10px;
    background: var(--bg);
  }

  .fact-grid dt {
    color: var(--muted);
    font-size: 10px;
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }

  .fact-grid dd {
    margin-top: 2px;
    color: var(--ink);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .list-note {
    margin-top: 6px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.5;
  }

  .cannot-list {
    display: grid;
    gap: 4px;
    margin: 0;
    padding-left: 18px;
    color: var(--ink-2);
    font-size: 12px;
    line-height: 1.5;
  }

  .cannot-list li::marker {
    color: var(--champagne);
  }

  .consent-row {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    margin-top: 16px;
    padding: 12px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--panel);
    color: var(--ink-2);
    font-size: 13px;
    line-height: 1.5;
    cursor: pointer;
  }

  .consent-row input {
    margin-top: 3px;
    flex: none;
    width: 16px;
    height: 16px;
    accent-color: var(--ember);
  }

  .install-error {
    margin-top: 14px;
    padding: 9px 11px;
    border: 1px solid rgb(231 160 139 / 0.4);
    border-radius: 10px;
    color: #e7a08b;
    font-size: 13px;
    line-height: 1.5;
  }

  .sheet-foot {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 14px 22px 16px;
    border-top: 1px solid var(--line);
    background: rgb(16 12 7 / 0.6);
  }

  .foot-note {
    max-width: 360px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.45;
  }

  .foot-actions {
    display: flex;
    gap: 10px;
    margin-left: auto;
  }

  .foot-actions button {
    min-height: 38px;
    padding: 8px 16px;
    border-radius: 10px;
    font-size: 13px;
  }

  .foot-actions button:disabled {
    opacity: 0.5;
    cursor: default;
    transform: none;
  }

  .mono {
    font-family: var(--font-mono, "Cascadia Mono", Consolas, monospace);
    font-size: 11px;
  }

  @media (max-width: 720px) {
    .fact-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .sheet-foot {
      align-items: flex-start;
      flex-direction: column;
    }

    .foot-actions {
      width: 100%;
      margin-left: 0;
    }

    .foot-actions button {
      flex: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .backdrop,
    .sheet {
      animation: none;
    }
  }
</style>
