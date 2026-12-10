<script lang="ts">
  import type { IconName } from "../icons";
  import Icon from "./Icon.svelte";

  let {
    icon,
    title,
    body,
    actionLabel,
    onAction,
  }: {
    icon: IconName;
    title: string;
    body: string;
    actionLabel?: string;
    onAction?: () => void;
  } = $props();
</script>

<div class="inline-empty">
  <span class="icon" aria-hidden="true"><Icon name={icon} size={22} /></span>
  <div class="copy">
    <h3>{title}</h3>
    <p>{body}</p>
    {#if actionLabel && onAction}
      <button class="button-line" onclick={onAction}>{actionLabel}</button>
    {/if}
  </div>
</div>

<style>
  .inline-empty {
    display: flex;
    flex: none;
    gap: 15px;
    width: calc(100% - 24px);
    min-height: 132px;
    padding: 20px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background:
      radial-gradient(90% 120% at 0 0, rgb(180 83 9 / 0.08), transparent 58%),
      var(--panel);
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 46px;
    height: 46px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ink-2);
  }

  .copy {
    min-width: 0;
  }

  h3 {
    font-size: 15px;
    font-weight: 600;
  }

  p {
    max-width: 560px;
    margin: 3px 0 10px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }
</style>
