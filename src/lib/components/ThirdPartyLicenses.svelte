<script lang="ts">
  type LicenseText = {
    label: string;
    file: string;
  };

  type NativeComponent = {
    id: string;
    name: string;
    version: string;
    license: string;
    source: string;
    note?: string;
    texts: LicenseText[];
  };

  const components: NativeComponent[] = [
    {
      id: "mpv",
      name: "mpv",
      version: "v0.42.0-11-g8bc468896",
      license: "LGPL-2.1-or-later",
      source: "https://github.com/mpv-player/mpv",
      texts: [
        { label: "LGPL 2.1", file: "LGPL-2.1.txt" },
        { label: "copyright", file: "mpv-Copyright-8bc468896e.txt" },
      ],
    },
    {
      id: "ffmpeg",
      name: "FFmpeg",
      version: "N-128691-gcc583787b",
      license: "LGPL-3.0, documented but unconfirmed",
      source: "https://github.com/FFmpeg/FFmpeg",
      note: "Linked inside libmpv-2.dll. The build documentation says LGPL-3.0; the configure flags have not been independently verified.",
      texts: [{ label: "LGPL 3.0", file: "LGPL-3.0.txt" }],
    },
    {
      id: "libmpv-wrapper",
      name: "libmpv-wrapper",
      version: "version not recorded in the DLL",
      license: "LGPL-2.1",
      source: "https://github.com/nini22P/libmpv-wrapper",
      texts: [{ label: "LGPL 2.1", file: "LGPL-2.1.txt" }],
    },
    {
      id: "tauri-plugin-libmpv",
      name: "tauri-plugin-libmpv",
      version: "0.3.2",
      license: "MPL-2.0",
      source: "https://github.com/nini22P/tauri-plugin-libmpv",
      texts: [{ label: "MPL 2.0", file: "MPL-2.0.txt" }],
    },
  ];

  type ActiveText = {
    name: string;
    label: string;
    file: string;
  };

  let dialog = $state<HTMLDialogElement>();
  let active = $state<ActiveText | null>(null);
  let text = $state("");
  let status = $state<"loading" | "ready" | "error">("loading");
  let request = 0;

  async function openLicense(entry: NativeComponent, textEntry: LicenseText): Promise<void> {
    active = { name: entry.name, label: textEntry.label, file: textEntry.file };
    if (dialog && !dialog.open) dialog.showModal();
    await load();
  }

  async function load(): Promise<void> {
    const current = active;
    if (!current) return;
    const sequence = ++request;
    text = "";
    status = "loading";
    try {
      const response = await fetch(`/licenses/native/${current.file}`);
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const body = await response.text();
      if (sequence !== request) return;
      text = body;
      status = "ready";
    } catch {
      if (sequence !== request) return;
      status = "error";
    }
  }

  function closeLicense(): void {
    dialog?.close();
  }

  function handleClose(): void {
    request += 1;
    active = null;
    text = "";
    status = "loading";
  }
</script>

<ul class="license-list">
  {#each components as entry (entry.id)}
    <li class="license-row">
      <div class="license-head">
        <b>{entry.name}</b>
        <span class="license-version num">{entry.version}</span>
      </div>
      <p class="license-meta">{entry.license}</p>
      {#if entry.note}
        <p class="license-note">{entry.note}</p>
      {/if}
      <div class="license-actions">
        <a
          class="source-link"
          href={entry.source}
          target="_blank"
          rel="noreferrer"
          aria-label={`Source for ${entry.name}`}
        >
          Source
        </a>
        {#each entry.texts as textEntry (textEntry.file)}
          <button
            class="text-button"
            type="button"
            aria-label={`Read ${textEntry.label} for ${entry.name}`}
            onclick={() => void openLicense(entry, textEntry)}
          >
            Read {textEntry.label}
          </button>
        {/each}
      </div>
    </li>
  {/each}
</ul>

<dialog
  bind:this={dialog}
  onclose={handleClose}
  aria-labelledby="native-license-title"
>
  <div class="dialog-head">
    <h3 id="native-license-title">
      {active ? `${active.name} ${active.label}` : "License"}
    </h3>
    <button class="text-button" type="button" onclick={closeLicense}>Close</button>
  </div>
  <div class="dialog-body">
    {#if status === "loading"}
      <p class="dialog-note" role="status">Reading the license text...</p>
    {:else if status === "error"}
      <p class="dialog-note error" role="alert">
        The license text could not be read. Check the shipped file and try again.
      </p>
      <button class="text-button" type="button" onclick={() => void load()}>
        Try again
      </button>
    {:else}
      <pre>{text}</pre>
    {/if}
  </div>
</dialog>

<style>
  .license-list {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .license-row {
    padding: 10px 0;
    border-top: 1px solid var(--line);
  }

  .license-row:first-child {
    padding-top: 0;
    border-top: 0;
  }

  .license-row:last-child {
    padding-bottom: 0;
  }

  .license-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 10px;
  }

  .license-head b {
    font-size: 13px;
    font-weight: 600;
  }

  .license-version {
    flex: none;
    color: var(--muted);
    font-size: 11px;
  }

  .license-meta {
    margin-top: 2px;
    color: var(--ink-2);
    font-size: 12px;
  }

  .license-note {
    margin-top: 4px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.45;
  }

  .license-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    margin-top: 6px;
  }

  .source-link,
  .text-button {
    color: var(--muted);
    font-size: 12px;
    font-weight: 500;
  }

  .source-link {
    display: inline-flex;
    align-items: center;
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 3px;
  }

  .source-link:hover,
  .text-button:hover {
    color: var(--ink);
  }

  dialog {
    width: min(720px, calc(100vw - 48px));
    max-height: min(80vh, 760px);
    padding: 0;
    overflow-y: auto;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-panel);
    background: var(--panel);
    color: var(--ink);
    box-shadow: var(--shadow-panel);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.66);
  }

  .dialog-head {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }

  .dialog-head h3 {
    font-size: 14px;
    font-weight: 600;
  }

  .dialog-body {
    padding: 14px 18px 18px;
  }

  .dialog-note {
    color: var(--muted);
    font-size: 13px;
  }

  .dialog-note.error {
    color: #e7a08b;
  }

  pre {
    margin: 0;
    color: var(--ink-2);
    font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
    font-size: 12px;
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
