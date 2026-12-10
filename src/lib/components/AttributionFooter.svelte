<script lang="ts">
  let {
    flush = false,
  }: {
    flush?: boolean;
  } = $props();
</script>

<footer class="foot" class:flush>
  <span class="tmdb-badge" aria-label="TMDB">TMDB</span>
  <p>
    This product uses the TMDB API but is not endorsed or certified by TMDB.
    Availability data by JustWatch. Public-domain films stream from the
    Internet Archive under their listed licenses.
  </p>
</footer>

<style>
  .foot {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-top: 40px;
    padding: 18px 24px 28px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: 13px;
    line-height: 1.5;
  }

  .foot.flush {
    padding-right: 0;
    padding-left: 0;
  }

  .tmdb-badge {
    flex: none;
    padding: 4px 8px;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    color: var(--ink);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.12em;
  }
</style>
