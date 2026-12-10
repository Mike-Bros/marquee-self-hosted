<script lang="ts">
  import type { IconName } from "../icons";
  import Icon from "./Icon.svelte";

  let {
    icon,
    title,
    body,
    primaryLabel,
    onPrimary,
    secondaryLabel,
    onSecondary,
  }: {
    icon: IconName;
    title: string;
    body: string;
    primaryLabel?: string;
    onPrimary?: () => void;
    secondaryLabel?: string;
    onSecondary?: () => void;
  } = $props();
</script>

<div class="page-empty">
  <div class="wash" aria-hidden="true"></div>
  <span class="empty-icon" aria-hidden="true"><Icon name={icon} size={24} /></span>
  <h2>{title}</h2>
  <p>{body}</p>
  {#if (primaryLabel && onPrimary) || (secondaryLabel && onSecondary)}
    <div class="actions">
      {#if primaryLabel && onPrimary}
        <button class="button-paper" onclick={onPrimary}>{primaryLabel}</button>
      {/if}
      {#if secondaryLabel && onSecondary}
        <button class="button-line" onclick={onSecondary}>{secondaryLabel}</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .page-empty {
    position: relative;
    overflow: hidden;
    min-height: 280px;
    padding: 34px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background:
      radial-gradient(80% 130% at 0 0, rgb(180 83 9 / 0.1), transparent 62%),
      var(--panel);
  }

  .wash {
    position: absolute;
    inset: 0;
    background: repeating-linear-gradient(
      115deg,
      rgb(247 239 227 / 0.018) 0 1px,
      transparent 1px 10px
    );
    pointer-events: none;
  }

  .empty-icon {
    position: relative;
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ink-2);
  }

  h2 {
    position: relative;
    margin-top: 18px;
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 600;
    line-height: 1.2;
  }

  p {
    position: relative;
    max-width: 540px;
    margin-top: 6px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.6;
  }

  .actions {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 20px;
  }
</style>
