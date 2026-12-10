<script lang="ts">
  import AttributionFooter from "./AttributionFooter.svelte";
  import JellyfinLibrary from "./JellyfinLibrary.svelte";
</script>

<div class="page">
  <header class="jellyfin-head">
    <p class="eyebrow">Library</p>
    <h1 class="page-title">Jellyfin</h1>
    <p class="subtitle">
      Your own server, on your own network. Browse the libraries Marquee can
      read, play browser-compatible direct streams and keep progress on the
      server.
    </p>
  </header>

  <JellyfinLibrary />

  <AttributionFooter flush />
</div>

<style>
  .jellyfin-head {
    margin-bottom: 22px;
  }

  .subtitle {
    max-width: 720px;
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
    line-height: 1.6;
  }

  @media (max-width: 1180px) {
    .page-title {
      font-size: 48px;
    }
  }
</style>
