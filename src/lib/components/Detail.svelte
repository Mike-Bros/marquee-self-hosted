<script lang="ts">
  import { onMount } from "svelte";
  import {
    apiErrorCode,
    describeApiError,
    isOfflineError,
    titleDetail,
    toCatalogueDetail,
    type CatalogueDetail,
  } from "../api";
  import { router } from "../router.svelte";
  import DataNotice from "./DataNotice.svelte";
  import DetailView from "./DetailView.svelte";
  import NotFound from "./NotFound.svelte";

  let {
    id,
    focusWatch = false,
  }: {
    id: string;
    focusWatch?: boolean;
  } = $props();

  let status = $state<"loading" | "ready" | "error" | "missing">("loading");
  let detail = $state<CatalogueDetail | null>(null);
  let error = $state("");
  let offline = $state(false);
  let seq = 0;

  async function load(target: string): Promise<void> {
    const current = ++seq;
    status = "loading";
    error = "";
    offline = false;
    try {
      const payload = await titleDetail({ id: target });
      if (current !== seq) return;
      detail = toCatalogueDetail(payload);
      status = "ready";
    } catch (caught) {
      if (current !== seq) return;
      if (apiErrorCode(caught) === "NOT_FOUND") {
        status = "missing";
        return;
      }
      error = describeApiError(caught);
      offline = isOfflineError(caught);
      status = "error";
    }
  }

  onMount(() => {
    void load(id);
  });
</script>

{#if status === "ready" && detail}
  <DetailView {detail} {focusWatch} />
{:else if status === "missing"}
  <NotFound
    message="That title is not on the reel."
    detail="TMDB has no title for this route, or it is not in the local catalogue. Search for another title or head back to Home."
  />
{:else if status === "error"}
  <div class="page">
    <DataNotice
      title={offline ? "You are offline" : "The title could not load"}
      body={error}
      actionLabel="Try again"
      onAction={() => void load(id)}
      secondaryLabel="Back to Home"
      onSecondary={() => router.navigate("/home")}
    />
  </div>
{:else}
  <div class="page detail-loading">
    <p class="eyebrow">Title</p>
    <h1 class="page-title">Loading...</h1>
    <p class="loading-note" role="status">
      Reading the local catalogue and refreshing TMDB metadata.
    </p>
    <span class="loading-bar" aria-hidden="true"><i></i></span>
  </div>
{/if}

<style>
  .detail-loading {
    padding-top: 48px;
  }

  .loading-note {
    margin-top: 8px;
    color: var(--muted);
    font-size: 13px;
  }

  .loading-bar {
    display: block;
    width: min(520px, 100%);
    height: 3px;
    margin-top: 20px;
    overflow: hidden;
    border-radius: 3px;
    background: rgb(247 239 227 / 0.14);
  }

  .loading-bar i {
    display: block;
    width: 40%;
    height: 100%;
    border-radius: 3px;
    background: var(--ember);
    animation: slide 1.1s ease-in-out infinite alternate;
  }

  @keyframes slide {
    from {
      transform: translateX(-60%);
    }
    to {
      transform: translateX(210%);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .loading-bar i {
      animation: none;
      width: 100%;
      opacity: 0.55;
    }
  }
</style>
