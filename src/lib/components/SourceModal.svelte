<script lang="ts">
  import { tick } from "svelte";
  import type { ResumeSourceOption } from "../player/resume-sources";
  import Icon from "./Icon.svelte";

  let {
    id,
    titleName,
    status,
    options,
    failed,
    trying,
    error,
    providerLabel,
    detailsHref,
    onOpen,
    onProvider,
    onDetails,
    onCancel,
  }: {
    id: string;
    titleName: string;
    status: "loading" | "ready";
    options: ResumeSourceOption[];
    failed: string[];
    trying: string | null;
    error: boolean;
    providerLabel: string | null;
    detailsHref: string;
    onOpen: (option: ResumeSourceOption) => void;
    onProvider: () => void;
    onDetails: () => void;
    onCancel: () => void;
  } = $props();

  let dialogEl = $state<HTMLDivElement>();
  let focused = false;
  const headingId = $derived(`${id}-heading`);

  // The card sits in a clipped, scrolling rail. Move the dialog to the body so
  // it is centered on the window and no rail mask can cut it off.
  function portal(node: HTMLElement): { destroy(): void } {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  $effect(() => {
    if (!dialogEl || focused) return;
    focused = true;
    void tick().then(() => dialogEl?.focus({ preventScroll: true }));
  });

  // The old inline panel closed on a pointer press outside it. The modal
  // keeps that as a backdrop click for every title type. Clicks on the
  // Open buttons and links keep their own actions.
  function activateRow(
    event: MouseEvent,
    option: ResumeSourceOption,
  ): void {
    const target = event.target;
    if (target instanceof HTMLElement && target.closest("button, a")) return;
    onOpen(option);
  }

  function trapTab(event: KeyboardEvent): void {
    if (event.key !== "Tab" || !dialogEl) return;
    const focusable = [
      ...dialogEl.querySelectorAll<HTMLElement>("button:not([disabled]), a[href]"),
    ];
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (!first || !last) return;
    if (event.shiftKey && (document.activeElement === first || document.activeElement === dialogEl)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }
</script>

<div class="sm-layer" use:portal>
  <div class="sm-backdrop" aria-hidden="true" onclick={onCancel}></div>
  <div
    class="sm-modal"
    {id}
    role="dialog"
    aria-modal="true"
    aria-labelledby={headingId}
    tabindex="-1"
    bind:this={dialogEl}
    onkeydown={trapTab}
  >
    <h2 class="sm-heading" id={headingId}>Choose a source</h2>
    <p class="sm-title">{titleName}</p>

    {#if options.length > 0}
      <ul class="sm-list">
        {#each options as option (option.key)}
          <!-- Row click is a mouse convenience only. The Open button in
               the row is the keyboard path for the same action. -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
          <li class="sm-row" onclick={(event) => activateRow(event, option)}>
            <span class="sm-name-copy">
              <span class="sm-name">{option.label}</span>
              {#if option.detail}
                <span class="sm-detail num">{option.detail}</span>
              {/if}
            </span>
            {#if option.rank === "saved"}
              <span class="sm-tag">Last used</span>
            {/if}
            <button class="sm-open" type="button" onclick={() => onOpen(option)}>Open</button>
          </li>
        {/each}
      </ul>
      {#if status === "loading"}
        <p class="sm-note" role="status">Still checking {trying ?? "sources"}...</p>
      {:else if failed.length > 0}
        <p class="sm-note">{failed.join(", ")} did not answer.</p>
      {/if}
    {:else if status === "loading"}
      <p class="sm-note" role="status">Checking {trying ?? "sources"}...</p>
    {:else if error}
      <p class="sm-note">Sources could not be checked. Try again.</p>
    {:else if failed.length > 0}
      <p class="sm-note">{failed.join(" and ")} did not answer. Try again in a moment.</p>
    {:else}
      <p class="sm-note">No source answered. Try again in a moment.</p>
    {/if}

    {#if providerLabel}
      <button class="sm-provider" type="button" onclick={onProvider}>
        <span class="sm-provider-copy">
          <span class="sm-provider-title">Watch on {providerLabel}</span>
          <span class="sm-provider-detail">Opens in your browser</span>
        </span>
        <span class="sm-provider-icon" aria-hidden="true">
          <Icon name="external" size={13} />
        </span>
      </button>
    {/if}
    <a class="sm-details" href={detailsHref} onclick={onDetails}>Open details</a>

    <button class="sm-cancel" type="button" onclick={onCancel}>Never mind</button>
  </div>
</div>

<style>
  .sm-layer {
    position: fixed;
    inset: 0;
    z-index: 80;
    display: grid;
    place-items: center;
    padding: 24px;
  }

  .sm-backdrop {
    position: absolute;
    inset: 0;
    background: rgb(6 4 2 / 0.72);
    animation: sm-fade 140ms ease-out both;
  }

  .sm-modal {
    position: relative;
    display: flex;
    flex-direction: column;
    width: min(420px, 100%);
    max-height: calc(100vh - 48px);
    max-height: calc(100dvh - 48px);
    padding: 26px 26px 20px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-overlay);
    background: var(--panel);
    box-shadow: var(--shadow-panel);
    color: var(--ink);
    font-family: var(--font-ui);
    font-variant-numeric: tabular-nums;
    animation: sm-rise 160ms ease-out both;
  }

  .sm-modal:focus-visible {
    outline: 2px solid var(--ember);
    outline-offset: 3px;
  }

  .sm-heading {
    margin: 0;
    color: var(--ink);
    font-family: var(--font-display);
    font-size: 22px;
    font-weight: 600;
    line-height: 1.2;
  }

  .sm-title {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.4;
  }

  .sm-note {
    margin: 18px 0 0;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.5;
  }

  .sm-list {
    display: flex;
    flex-direction: column;
    min-height: 0;
    margin: 18px 0 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  .sm-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 0;
    border-top: 1px solid var(--line);
    cursor: pointer;
  }

  .sm-row:last-child {
    border-bottom: 1px solid var(--line);
  }

  .sm-name-copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .sm-name {
    overflow: hidden;
    color: var(--ink);
    font-size: 14px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sm-detail {
    margin-top: 1px;
    overflow: hidden;
    color: var(--muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sm-tag {
    flex: none;
    padding: 2px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--champagne);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .sm-open,
  .sm-cancel,
  .sm-provider {
    font: inherit;
    cursor: pointer;
  }

  .sm-open {
    flex: none;
    padding: 6px 16px;
    border: 1px solid var(--ember-deep);
    border-radius: 8px;
    background: var(--ember);
    color: #1a1003;
    font-size: 12px;
    font-weight: 700;
  }

  .sm-open:hover,
  .sm-open:focus-visible {
    opacity: 0.88;
  }

  .sm-provider {
    display: flex;
    width: 100%;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    margin: -1px 0 0;
    padding: 12px 0;
    border: 0;
    border-top: 1px solid var(--line);
    background: none;
    color: inherit;
    text-align: left;
  }

  .sm-provider:hover .sm-provider-title,
  .sm-provider:focus-visible .sm-provider-title {
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .sm-provider:focus-visible {
    outline: 2px solid var(--ember);
    outline-offset: 3px;
  }

  .sm-provider-copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .sm-provider-title {
    overflow: hidden;
    color: var(--ink);
    font-size: 14px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sm-provider-detail {
    margin-top: 1px;
    color: var(--muted);
    font-size: 12px;
  }

  .sm-provider-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ink-2);
  }

  .sm-details {
    display: block;
    margin-top: 2px;
    padding: 6px 0;
    color: var(--muted);
    font-size: 13px;
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .sm-details:hover,
  .sm-details:focus-visible {
    color: var(--ink);
  }

  .sm-details:focus-visible {
    outline: 2px solid var(--ember);
    outline-offset: 3px;
  }

  .sm-cancel {
    display: block;
    margin: 8px 0 0;
    padding: 4px 0;
    border: 0;
    background: none;
    color: var(--muted);
    font-size: 13px;
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .sm-cancel:hover,
  .sm-cancel:focus-visible {
    color: var(--ink);
  }

  @keyframes sm-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes sm-rise {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .sm-backdrop,
    .sm-modal {
      animation: none;
    }
  }
</style>
