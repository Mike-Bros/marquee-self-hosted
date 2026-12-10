<script lang="ts">
  import { onMount } from "svelte";
  import { isTauri } from "../ipc";
  import Icon from "./Icon.svelte";

  type TauriWindow = import("@tauri-apps/api/window").Window;

  let appWindow: TauriWindow | null = null;
  let maximized = $state(false);

  async function ensureWindow(): Promise<TauriWindow | null> {
    if (!isTauri()) return null;
    if (!appWindow) {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      appWindow = getCurrentWindow();
    }
    return appWindow;
  }

  onMount(() => {
    if (!isTauri()) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    void (async () => {
      const win = await ensureWindow();
      if (!win || cancelled) return;

      void win
        .isMaximized()
        .then((value) => {
          if (!cancelled) maximized = value;
        })
        .catch(() => undefined);

      void win
        .onResized(async () => {
          const value = await win.isMaximized().catch(() => false);
          if (!cancelled) maximized = value;
        })
        .then((stop) => {
          if (cancelled) {
            stop();
          } else {
            unlisten = stop;
          }
        })
        .catch(() => undefined);
    })();

    return () => {
      cancelled = true;
      unlisten?.();
    };
  });

  async function minimize(): Promise<void> {
    const win = await ensureWindow();
    await win?.minimize().catch(() => undefined);
  }

  async function toggleMaximize(): Promise<void> {
    const win = await ensureWindow();
    if (!win) return;
    await win.toggleMaximize().catch(() => undefined);
    maximized = await win.isMaximized().catch(() => maximized);
  }

  async function close(): Promise<void> {
    const win = await ensureWindow();
    await win?.close().catch(() => undefined);
  }
</script>

{#if isTauri()}
<div class="window-controls">
  <button class="capbtn" onclick={minimize} aria-label="Minimize window" title="Minimize">
    <Icon name="minus" size={12} />
  </button>
  <button
    class="capbtn"
    onclick={toggleMaximize}
    aria-label={maximized ? "Restore window" : "Maximize window"}
    title={maximized ? "Restore" : "Maximize"}
  >
    <Icon name={maximized ? "restore" : "maximize"} size={12} />
  </button>
  <button class="capbtn close" onclick={close} aria-label="Close window" title="Close">
    <Icon name="close" size={12} />
  </button>
</div>
{/if}

<style>
  .window-controls {
    display: flex;
    flex: none;
    align-items: center;
  }

  .capbtn {
    display: grid;
    place-items: center;
    width: 46px;
    height: 32px;
    border-radius: 7px;
    color: var(--ink-2);
    transition:
      background-color 150ms ease-out,
      color 150ms ease-out;
  }

  .capbtn:hover {
    background: rgb(247 239 227 / 0.1);
    color: var(--ink);
  }

  .capbtn.close:hover {
    background: #c42b1c;
    color: #fff;
  }
</style>
