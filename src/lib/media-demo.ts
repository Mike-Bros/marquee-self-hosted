/**
 * The demo and preview notices on the media server pages.
 *
 * The sample Jellyfin and Plex libraries exist only in the backend-less
 * browser preview. A connected real server is never demo or preview content,
 * even when the catalogue is in demo mode because no TMDB key is configured.
 * The catalogue's own demo flag and the media server content are separate
 * facts, so this decision does not read `app.demo`.
 */

export type MediaProviderName = "jellyfin" | "plex";
export type MediaDemoSurface = "library" | "detail";

export interface MediaDemoNotice {
  title: string;
  body: string;
  /** The playback note beside Play or Resume on a detail page. */
  playbackNote: string;
}

/**
 * The notice for one media surface, or null when the content comes from a
 * real backend (browser preview off). `backend` is `hasBackend()`, not the
 * TMDB-driven demo flag.
 */
export function mediaDemoNotice(
  provider: MediaProviderName,
  surface: MediaDemoSurface,
  backend: boolean,
): MediaDemoNotice | null {
  if (backend) return null;
  const name = provider === "jellyfin" ? "Jellyfin" : "Plex";
  if (surface === "library") {
    return {
      title: "Preview data",
      body: `This is a sample ${name} library. No ${name} server is contacted in the browser preview. Connect a real server to browse your own files.`,
      playbackNote: "",
    };
  }
  return {
    title: "Preview data",
    body: `This item is a sample from the browser preview. A real server item opens from your own ${name} library.`,
    playbackNote:
      "Demo mode plays a clearly labelled sample clip, not your server file.",
  };
}
