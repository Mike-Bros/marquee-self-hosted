<script lang="ts">
  import { resolveImageUrl } from "../images";
  import type { Provider } from "../types";

  let {
    provider,
    height = 22,
    showLocalName = true,
    fallback = "name",
  }: {
    provider: Provider;
    height?: number;
    showLocalName?: boolean;
    /** "monogram" for tiles that print the full name just below the mark. */
    fallback?: "name" | "monogram";
  } = $props();

  let displayLogo = $state("");
  let failed = $state(false);

  const chip = $derived(fallback === "monogram");
  const showLogo = $derived(displayLogo.length > 0 && !failed);
  const monogram = $derived.by(() => {
    const words = provider.name.trim().split(/\s+/).filter(Boolean);
    const letters = words.slice(0, 2).map((word) => word[0] ?? "");
    return letters.join("").toUpperCase() || "?";
  });

  $effect(() => {
    const source = provider.logo;
    displayLogo = "";
    failed = false;
    if (!source) return;

    let active = true;
    void resolveImageUrl(source, 184).then((resolved) => {
      if (active) displayLogo = resolved;
    });
    return () => {
      active = false;
    };
  });
</script>

<span class="provider-mark" class:local={provider.local} class:chip>
  {#if chip}
    <!-- Offer tiles put the mark on a light chip inside the dark tile. A
         missing or failed logo falls straight to the monogram, so no tile can
         render an empty box while a URL resolves. -->
    <span class="logo-chip">
      {#if showLogo}
        <img
          src={displayLogo}
          alt=""
          style:height="{height}px"
          loading="lazy"
          decoding="async"
          onerror={() => {
            failed = true;
          }}
        />
      {:else}
        <span class="monogram" aria-hidden="true">{monogram}</span>
      {/if}
    </span>
  {:else if displayLogo && !failed}
    <img
      src={displayLogo}
      alt=""
      style:height="{height}px"
      loading="lazy"
      decoding="async"
      onerror={() => {
        failed = true;
      }}
    />
  {:else if failed}
    <span class="logo-fallback">{provider.name}</span>
  {/if}
  {#if provider.local && showLocalName}
    <span class="local-name">{provider.name}</span>
  {/if}
</span>

<style>
  .provider-mark {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  img {
    width: auto;
    max-width: var(--provider-max-width, 92px);
    object-fit: contain;
    filter: var(--provider-filter, brightness(0) invert(1));
    opacity: var(--provider-opacity, 0.82);
    transition:
      filter 150ms ease-out,
      opacity 150ms ease-out;
  }

  /* Offer tiles keep the original logo colours on a cream chip inside the
     dark tile. The invert filter is for dark tiles and turns an opaque logo
     into a blank white rectangle, so it stops at the chip. */
  .logo-chip {
    --provider-filter: none;
    --provider-opacity: 1;
    --provider-label: #171209;

    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 30px;
    padding: 3px 8px;
    border: 1px solid rgb(23 18 9 / 0.18);
    border-radius: 8px;
    background: #f7efe3;
  }

  .logo-chip .monogram {
    min-width: 18px;
    border: 0;
    color: #171209;
  }

  .local img {
    max-width: 22px;
  }

  .local-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--provider-label, var(--muted));
    transition: color 150ms ease-out;
    white-space: nowrap;
  }

  .logo-fallback {
    max-width: var(--provider-max-width, 92px);
    overflow: hidden;
    color: var(--provider-label, var(--muted));
    font-size: 11px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .monogram {
    display: inline-flex;
    min-width: 22px;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    color: var(--provider-label, var(--muted));
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
  }
</style>
