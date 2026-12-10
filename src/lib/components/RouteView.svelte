<script lang="ts">
  import { router } from "../router.svelte";
  import BrowsePage from "./BrowsePage.svelte";
  import CalendarPage from "./CalendarPage.svelte";
  import Detail from "./Detail.svelte";
  import ExtensionsPage from "./ExtensionsPage.svelte";
  import HelpPage from "./HelpPage.svelte";
  import HistoryPage from "./HistoryPage.svelte";
  import Home from "./Home.svelte";
  import JellyfinDetail from "./JellyfinDetail.svelte";
  import JellyfinPage from "./JellyfinPage.svelte";
  import MyListPage from "./MyListPage.svelte";
  import NotFound from "./NotFound.svelte";
  import Player from "./Player.svelte";
  import PlexDetail from "./PlexDetail.svelte";
  import PlexPage from "./PlexPage.svelte";
  import SearchPage from "./SearchPage.svelte";
  import SettingsPage from "./SettingsPage.svelte";

  const route = $derived(router.route);
</script>

{#if route.name === "home"}
  <Home />
{:else if route.name === "movies"}
  <BrowsePage scope="film" />
{:else if route.name === "shows"}
  <BrowsePage scope="series" />
{:else if route.name === "anime"}
  <BrowsePage scope="anime" />
{:else if route.name === "jellyfin"}
  <JellyfinPage />
{:else if route.name === "jellyfin-item"}
  <JellyfinDetail serverId={route.serverId} itemId={route.itemId} />
{:else if route.name === "plex"}
  <PlexPage />
{:else if route.name === "plex-item"}
  <PlexDetail serverId={route.serverId} itemId={route.itemId} />
{:else if route.name === "extensions"}
  <ExtensionsPage />
{:else if route.name === "my-list"}
  <MyListPage />
{:else if route.name === "history"}
  <HistoryPage />
{:else if route.name === "calendar"}
  <CalendarPage />
{:else if route.name === "settings"}
  <SettingsPage />
{:else if route.name === "help"}
  <HelpPage />
{:else if route.name === "search"}
  <SearchPage initialQuery={route.query} />
{:else if route.name === "detail"}
  <Detail id={route.id} focusWatch={route.focus === "watch"} />
{:else if route.name === "watch"}
  <Player id={route.id} />
{:else}
  <NotFound
    message="That screen is not on the reel."
    detail="The route does not exist in this demo build. Head back to Home or open search."
  />
{/if}
