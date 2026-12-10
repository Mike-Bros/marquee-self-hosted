<script lang="ts">
  let {
    score,
    source = "TMDB",
    size = "card",
  }: {
    score: number | null | undefined;
    source?: string;
    size?: "card" | "meta" | "large";
  } = $props();

  const value = $derived(
    typeof score === "number" && Number.isFinite(score) && score > 0
      ? score
      : 0,
  );
  const tier = $derived(
    value >= 8
      ? "green"
      : value >= 7
        ? "yellow"
        : value >= 6
          ? "orange"
          : value > 0
            ? "red"
            : "none",
  );
  const display = $derived(value > 0 ? value.toFixed(1) : "NR");
  const label = $derived(
    value > 0
      ? `${source} rating ${value.toFixed(1)} out of 10`
      : "No rating yet",
  );
</script>

<span
  class="rating-badge"
  data-tier={tier}
  data-size={size}
  title={label}
  aria-label={label}
>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <path
      d="M12 2.6l2.92 5.92 6.53.95-4.72 4.6 1.11 6.5L12 17.5l-5.84 3.07 1.11-6.5-4.72-4.6 6.53-.95L12 2.6z"
    />
  </svg>
  <span class="value">{display}</span>
</span>

<style>
  .rating-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border: 1px solid var(--rating-border, var(--line-strong));
    border-radius: 7px;
    background: rgb(8 5 2 / 0.82);
    color: var(--rating, var(--muted));
    font-size: 12px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    line-height: 1.15;
    letter-spacing: 0.01em;
    white-space: nowrap;
  }

  svg {
    flex: none;
    width: 11px;
    height: 11px;
    fill: currentColor;
  }

  .rating-badge[data-size="meta"] {
    padding: 3px 8px;
    font-size: 13px;
  }

  .rating-badge[data-size="meta"] svg {
    width: 12px;
    height: 12px;
  }

  .rating-badge[data-size="large"] {
    padding: 4px 10px;
    font-size: 15px;
  }

  .rating-badge[data-size="large"] svg {
    width: 14px;
    height: 14px;
  }

  .rating-badge[data-tier="green"] {
    --rating: #7ed6a5;
    --rating-border: rgb(126 214 165 / 0.4);
  }

  .rating-badge[data-tier="yellow"] {
    --rating: #f5c451;
    --rating-border: rgb(245 196 81 / 0.4);
  }

  .rating-badge[data-tier="orange"] {
    --rating: #f59e5b;
    --rating-border: rgb(245 158 91 / 0.4);
  }

  .rating-badge[data-tier="red"] {
    --rating: #f07167;
    --rating-border: rgb(240 113 103 / 0.4);
  }

  .rating-badge[data-tier="none"] {
    --rating: var(--muted);
    --rating-border: var(--line-strong);
  }
</style>
