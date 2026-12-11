<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import type { ExtensionInspect } from "../api";
  import Icon from "./Icon.svelte";

  let {
    inspection,
    preview = false,
    installing = false,
    error = "",
    onInstall,
    onClose,
  }: {
    inspection: ExtensionInspect;
    preview?: boolean;
    installing?: boolean;
    error?: string;
    onInstall: () => void;
    onClose: () => void;
  } = $props();

  let dialogEl: HTMLDivElement | undefined = $state();
  let previousFocus: HTMLElement | null = null;

  const blockedBuiltin = $derived(inspection.existingTrust === "builtin");
  const installDisabled = $derived(preview || blockedBuiltin || installing);
  const update = $derived(inspection.update);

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

  function bytesLabel(value: number): string {
    if (value >= 1024 * 1024) return `${(value / (1024 * 1024)).toFixed(2)} MB`;
    if (value >= 1024) return `${(value / 1024).toFixed(1)} KB`;
    return `${value} bytes`;
  }

  function legalLabel(kind: string): string {
    switch (kind) {
      case "public-domain":
        return "Public domain";
      case "creative-commons":
        return "Creative Commons";
      case "user-library":
        return "User library";
      case "official-free":
        return "Official free";
      case "local-files":
        return "Local files";
      case "third-party-explicit":
        return "Third party explicit";
      default:
        return "Unknown";
    }
  }

  function trustLabel(trust: string | null): string {
    switch (trust) {
      case "builtin":
        return "Built in";
      case "verified":
        return "Verified";
      case "community":
        return "Community";
      case "local":
        return "Local";
      default:
        return "Not installed";
    }
  }

  function capabilityLabel(capability: string): string {
    return capability.charAt(0).toUpperCase() + capability.slice(1);
  }
</script>

<div class="backdrop" role="presentation" onclick={close}>
  <div
    class="sheet"
    role="dialog"
    aria-modal="true"
    aria-labelledby="permission-title"
    aria-describedby="permission-intro"
    tabindex="-1"
    bind:this={dialogEl}
    onclick={(event) => event.stopPropagation()}
    onkeydown={onKeydown}
  >
    <header class="sheet-head">
      <div>
        <p class="eyebrow">Permission sheet</p>
        <h2 id="permission-title">{inspection.name}</h2>
        <p class="sheet-id">
          <span>{inspection.id}</span>
          <span class="dot" aria-hidden="true">·</span>
          <span class="num">v{inspection.version}</span>
          <span class="dot" aria-hidden="true">·</span>
          <span>API {inspection.apiVersion}</span>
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
          <h3 id="honesty-title">This package is not verified.</h3>
          <p id="permission-intro">
            {#if preview}
              Preview data. In the desktop app, Marquee computes trust from the
              file you choose: community and unsigned. No publisher signature or
              review is attached. The code runs in the QuickJS sandbox without a
              filesystem, a process, the environment or ambient network access.
              It can only return catalog, metadata, availability, stream and
              pstream data inside the permissions below.
            {:else}
              Marquee computed its trust from the file you chose: community and
              unsigned. No publisher signature or review is attached. The code
              runs in the QuickJS sandbox without a filesystem, a process, the
              environment or ambient network access. It can only return catalog,
              metadata, availability, stream and pstream data inside the
              permissions below.
            {/if}
          </p>
        </div>
      </section>

      {#if blockedBuiltin}
        <div class="callout error" role="note">
          <Icon name="alert" size={16} />
          <p>
            This id belongs to a built-in package. A sideload cannot replace or
            remove it. Choose a package with a different id.
          </p>
        </div>
      {/if}

      {#if inspection.legalKind === "third-party-explicit"}
        <div class="callout warning" role="note">
          <Icon name="alert" size={16} />
          <p>
            Third party explicit source. Only install from a publisher you trust.
            Review every host below. Streams may carry custom headers and need
            the loopback proxy. No DRM bypass is allowed.
          </p>
        </div>
      {/if}

      {#if update}
        <section class="section" aria-labelledby="update-title">
          <div class="section-head">
            <h3 id="update-title">Update diff</h3>
            <span class="section-meta num">
              v{update.previousVersion} to v{update.nextVersion}
            </span>
          </div>
          {#if update.permissionWidened}
            <div class="callout warning" role="note">
              <Icon name="alert" size={16} />
              <p>
                This update adds access. Review every added capability and host
                before you install it. Nothing is enabled silently.
              </p>
            </div>
          {/if}
          <ul class="diff-list">
            {#if update.capabilitiesAdded.length > 0}
              <li>
                <b>Added capabilities</b>
                <span>{update.capabilitiesAdded.join(", ")}</span>
              </li>
            {/if}
            {#if update.capabilitiesRemoved.length > 0}
              <li>
                <b>Removed capabilities</b>
                <span>{update.capabilitiesRemoved.join(", ")}</span>
              </li>
            {/if}
            {#if update.hostsAdded.length > 0}
              <li class="widen">
                <b>Added hosts</b>
                <span>{update.hostsAdded.join(", ")}</span>
              </li>
            {/if}
            {#if update.hostsRemoved.length > 0}
              <li>
                <b>Removed hosts</b>
                <span>{update.hostsRemoved.join(", ")}</span>
              </li>
            {/if}
            {#if update.originsAdded.length > 0}
              <li class="widen">
                <b>Added media origins</b>
                <span>{update.originsAdded.join(", ")}</span>
              </li>
            {/if}
            {#if update.originsRemoved.length > 0}
              <li>
                <b>Removed media origins</b>
                <span>{update.originsRemoved.join(", ")}</span>
              </li>
            {/if}
            {#if update.networkBefore !== update.networkAfter}
              <li class:widen={update.networkAfter}>
                <b>Network access</b>
                <span>
                  {update.networkBefore ? "on" : "off"} to
                  {update.networkAfter ? "on" : "off"}
                </span>
              </li>
            {/if}
            {#if update.storageKbBefore !== update.storageKbAfter}
              <li class:widen={update.storageKbAfter > update.storageKbBefore}>
                <b>Storage quota</b>
                <span class="num">
                  {update.storageKbBefore} KB to {update.storageKbAfter} KB
                </span>
              </li>
            {/if}
            {#if update.legalKindBefore !== update.legalKindAfter}
              <li>
                <b>Legal kind</b>
                <span>
                  {legalLabel(update.legalKindBefore)} to
                  {legalLabel(update.legalKindAfter)}
                </span>
              </li>
            {/if}
            {#if update.codeChanged}
              <li><b>Code</b><span>New code hash</span></li>
            {/if}
            {#if update.nameChanged || update.descriptionChanged}
              <li><b>Metadata</b><span>Name or description changed</span></li>
            {/if}
          </ul>
          <p class="diff-note">
            Extension storage and logs are preserved for a same-id update. An
            update keeps the current enabled state; enabling still needs the
            toggle after install.
          </p>
        </section>
      {:else if inspection.existingId}
        <div class="callout" role="note">
          <Icon name="info" size={16} />
          <p>
            This is the same id as the installed {trustLabel(inspection.existingTrust)}
            package. The sheet shows the package as it will be stored.
          </p>
        </div>
      {/if}

      <section class="section" aria-labelledby="permissions-title">
        <div class="section-head">
          <h3 id="permissions-title">What it asks for</h3>
          <span class="section-meta">Computed from the manifest</span>
        </div>
        <dl class="fact-grid">
          <div><dt>Trust</dt><dd>Community</dd></div>
          <div><dt>Legal kind</dt><dd>{legalLabel(inspection.legalKind)}</dd></div>
          <div><dt>Network</dt><dd>{inspection.network ? "Declared" : "Off"}</dd></div>
          <div><dt>Storage</dt><dd class="num">{inspection.storageKb} KB, encrypted server store</dd></div>
          <div><dt>Code size</dt><dd class="num">{bytesLabel(inspection.codeBytes)}</dd></div>
          <div><dt>Archive size</dt><dd class="num">{bytesLabel(inspection.archiveBytes)}</dd></div>
          <div><dt>Icon</dt><dd>{inspection.iconPresent ? "Included" : "Not included"}</dd></div>
          <div><dt>Existing</dt><dd>{inspection.existingId ? trustLabel(inspection.existingTrust) : "New install"}</dd></div>
        </dl>

        <div class="list-block">
          <h4>Capabilities</h4>
          <div class="chip-row">
            {#each inspection.capabilities as capability (capability)}
              <span class="chip">{capabilityLabel(capability)}</span>
            {/each}
          </div>
        </div>

        <div class="list-block">
          <h4>Network hosts</h4>
          {#if inspection.networkHosts.length === 0}
            <p class="list-empty">No network host is declared.</p>
          {:else}
            <ul class="host-list">
              {#each inspection.networkHosts as host (host)}
                <li>{host}</li>
              {/each}
            </ul>
          {/if}
          <p class="list-note">
            {inspection.network
              ? "net.fetch may use these hosts only after a capability check. Every redirect is checked again."
              : "Network access is off. The hosts below are media origins for stream URLs, not a fetch grant."}
          </p>
        </div>

        <div class="list-block">
          <h4>Media origins</h4>
          <ul class="host-list">
            {#each inspection.mediaOrigins as origin (origin)}
              <li class="mono">{origin}</li>
            {/each}
          </ul>
        </div>

        <div class="list-block">
          <h4>Code hash</h4>
          <p class="code-hash">{inspection.codeSha256}</p>
          <p class="list-note">
            The host stores this SHA-256 next to the code and refuses to run a
            package whose stored bytes do not match.
          </p>
        </div>
      </section>

      <section class="section" aria-labelledby="cannot-title">
        <div class="section-head">
          <h3 id="cannot-title">What it cannot do</h3>
        </div>
        <ul class="cannot-list">
          <li>No filesystem, child process, environment variable or OS access.</li>
          <li>No eval, Function, require, WebSocket or XMLHttpRequest.</li>
          <li>No ambient network. Only allowlisted HTTPS hosts, if declared.</li>
          <li>No paid-service playback, DRM, torrent or credential access.</li>
          <li>No access to your TMDB key, Jellyfin token or watch history.</li>
        </ul>
      </section>

      {#if error}
        <p class="install-error" role="alert">{error}</p>
      {/if}
    </div>

    <footer class="sheet-foot">
      <p class="foot-note">
        {#if preview}
          Preview data. A real install runs in the desktop app and reads one
          .mqx file through Rust. Nothing is installed here.
        {:else if blockedBuiltin}
          A built-in id cannot be replaced by a sideload.
        {:else}
          Install stores the reviewed bytes and enables the package. You can
          disable or remove it later. Removing deletes its storage and logs.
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
          {:else if update}
            Install update
          {:else}
            Install package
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
  }

  .list-block {
    margin-top: 12px;
  }

  .list-block h4 {
    margin-bottom: 5px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .host-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .host-list li {
    padding: 3px 8px;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--bg);
    color: var(--ink-2);
    font-size: 12px;
  }

  .mono {
    font-family: var(--font-mono, "Cascadia Mono", Consolas, monospace);
    font-size: 11px;
  }

  .code-hash {
    padding: 8px 10px;
    overflow-wrap: anywhere;
    border: 1px solid var(--line);
    border-radius: var(--radius-art);
    background: var(--bg);
    color: var(--ink-2);
    font-family: var(--font-mono, "Cascadia Mono", Consolas, monospace);
    font-size: 11px;
    line-height: 1.5;
  }

  .list-note,
  .list-empty,
  .diff-note {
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

  .diff-list {
    display: grid;
    gap: 1px;
    margin: 0;
    padding: 0;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--line);
    list-style: none;
  }

  .diff-list li {
    display: flex;
    gap: 16px;
    justify-content: space-between;
    padding: 7px 10px;
    background: var(--bg);
    font-size: 12px;
  }

  .diff-list b {
    color: var(--muted);
    font-weight: 500;
  }

  .diff-list span {
    color: var(--ink-2);
    text-align: right;
  }

  .diff-list li.widen span {
    color: #d6a15a;
  }

  .callout {
    display: flex;
    gap: 9px;
    align-items: flex-start;
    margin-top: 12px;
    padding: 10px 12px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--panel);
    color: var(--ink-2);
    font-size: 12px;
    line-height: 1.5;
  }

  .callout.warning {
    border-color: rgb(214 161 90 / 0.4);
    color: #d6a15a;
  }

  .callout.error {
    border-color: rgb(231 160 139 / 0.45);
    color: #e7a08b;
  }

  .callout :global(svg) {
    flex: none;
    margin-top: 1px;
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
</style>
