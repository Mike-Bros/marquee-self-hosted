<script lang="ts">
  let {
    variant = "wide",
    count = 4,
  }: {
    variant?: "wide" | "poster";
    count?: number;
  } = $props();

  const items = $derived(Array.from({ length: count }, (_, index) => index));
</script>

<div class="skeleton-rail" aria-hidden="true">
  {#each items as item}
    <div class="skeleton" class:poster={variant === "poster"} data-item={item}>
      <span class="art"></span>
      <span class="line"></span>
      <span class="line short"></span>
    </div>
  {/each}
</div>

<style>
  .skeleton-rail {
    display: flex;
    gap: 16px;
    padding: 2px 48px 8px 0;
    overflow: hidden;
  }

  .skeleton {
    flex: none;
    width: 264px;
  }

  .skeleton.poster {
    width: 148px;
  }

  .art {
    display: block;
    aspect-ratio: 16 / 9;
    border-radius: var(--radius-art);
    background: linear-gradient(145deg, var(--raised), #2a2115);
    animation: pulse 1.5s ease-in-out infinite;
    opacity: 0.65;
  }

  .skeleton.poster .art {
    aspect-ratio: 2 / 3;
  }

  .line {
    display: block;
    width: 76%;
    height: 12px;
    margin-top: 10px;
    border-radius: 4px;
    background: var(--raised);
    animation: pulse 1.5s ease-in-out infinite;
    opacity: 0.55;
  }

  .line.short {
    width: 46%;
    height: 10px;
    margin-top: 7px;
    opacity: 0.4;
  }

  @keyframes pulse {
    0%,
    100% {
      opacity: 0.45;
    }
    50% {
      opacity: 0.9;
    }
  }
</style>
