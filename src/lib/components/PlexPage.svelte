<script lang="ts">
  import AttributionFooter from "./AttributionFooter.svelte";
  import PlexLibrary from "./PlexLibrary.svelte";
</script>

<div class="page">
  <header class="plex-head">
    <p class="eyebrow">Library</p>
    <h1 class="page-title">Plex</h1>
    <p class="subtitle">
      Browse the movie and show libraries on your own Plex server. Artwork and
      metadata stay on your network. Browser-compatible files play in the
      Marquee player; other files open in Plex.
    </p>
  </header>

  <PlexLibrary />

  <AttributionFooter flush />
</div>

<style>
  .plex-head {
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
