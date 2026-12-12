<script module lang="ts">
  export interface PstreamPlaybackContext {
    titleId: string;
    tmdbId: number | null;
    type: "movie" | "series";
    season: number | null;
    episode: number | null;
    imdbId: string | null;
  }

  let pstreamPlaybackContext: PstreamPlaybackContext | null = null;

  /**
   * The detail page writes the ids it used to query a package. The player reads
   * them back by title id, so a row list loaded during playback is asked for
   * with the same season, episode and IMDb id as the picker.
   */
  export function rememberPstreamPlaybackContext(
    context: PstreamPlaybackContext,
  ): void {
    pstreamPlaybackContext = context;
  }

  export function pstreamPlaybackContextFor(
    titleId: string,
  ): PstreamPlaybackContext | null {
    return pstreamPlaybackContext?.titleId === titleId
      ? pstreamPlaybackContext
      : null;
  }
</script>

<script lang="ts">
  import type HlsType from "hls.js";
  import { onMount, tick } from "svelte";
  import { cubicOut } from "svelte/easing";
  import {
    ApiCallError,
    apiErrorCode,
    browserCheckCancel,
    browserCheckOpen,
    browserCheckPoll,
    browserCheckProbe,
    describeApiError,
    extensionPlan,
    extensionProgressSet,
    extensionRunPstream,
    extensionVerify,
    isOfflineError,
    mediaPlaybackOpen,
    mediaProgressSet,
    mediaTranscodeStop,
    peekPendingPstreamSelection,
    peekPendingStremioSelection,
    playbackVariantSessionId,
    playerSource,
    progressSet,
    stremioAddonPlan,
    stremioAddonProgressSet,
    takePendingPstreamSelection,
    takePendingStremioSelection,
    titleDetail,
    type BrowserCheckState,
    type BrowserCheckStatus,
    type ExtensionPlanInput,
    type MediaPlaybackPlanOptions,
    type NativeSessionInfo,
    type PlaybackDecoder,
    type PlaybackFormatHint,
    type PlaybackPlan,
    type PlaybackSubtitle,
    type PlaybackVariant,
    type PstreamPendingSelection,
    type PstreamVerifyState,
    verifyRowState,
  } from "../api";
  import {
    disambiguateSubtitleLabels,
    formatRuntime,
    preferredSubtitleId,
  } from "../format";
  import { isTauri } from "../ipc";
  import { parseJellyfinItemId } from "../jellyfin";
  import { parsePlexItemId } from "../plex";
  import { NativeSession, type NativeErrorEvent } from "../player/native.svelte";
  import {
    NativeSessionTracker,
    nativePlaylistSessionId,
  } from "../player/native-sessions";
  import { isBuiltinPlayableTitle } from "../player/sources";
  import { preferredAudioIndex } from "../player/language";
  import {
    animeTitleFor,
    carrySubtitleId,
    orderSourceRows,
    preferredSourceRow,
    qualityRowLabel,
    qualityToken,
    qualityVariants,
    sourceQualityBadge,
    sourceQualityHint,
    sourceRowTitle,
    subtitleIdentity,
  } from "../player/quality";
  import { sanitizeVtt } from "../player/subtitles";
  import {
    readPlaybackProgress,
    savePlaybackProgress,
  } from "../player/progress";
  import { disambiguateTrackLabels } from "../player/tracks";
  import { resolveResumeSources } from "../player/resume-sources";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import AudioTrackIcon from "./player/AudioTrackIcon.svelte";
  import Icon from "./Icon.svelte";
  import WindowControls from "./WindowControls.svelte";

  let { id }: { id: string } = $props();

  interface PstreamMenuRow {
    streamIndex: number;
    extensionId: string;
    qualityLabel?: string;
    kind: "mp4" | "hls";
    needsProxy: boolean;
    captionCount: number;
    verifyState: "checking" | PstreamVerifyState;
    decoder?: PlaybackDecoder;
    format?: PlaybackFormatHint;
  }

  interface SwitchContext {
    token: number;
    row: PstreamMenuRow;
    position: number;
    wasPlaying: boolean;
    previousPlan: PlaybackPlan;
    previousVariantId: string;
    previousEngine: Engine;
    previousSessionId: string | null;
    previousSubtitle: PlaybackSubtitle | null;
    previousEmbedIndex: number | null;
    applied: boolean;
  }

  type PstreamRowsStatus = "idle" | "loading" | "verifying" | "ready" | "error";
  type ErrorPanelKind = "transcode" | "source" | "generic";
  type Engine = "web" | "native";

  interface NativeErrorView {
    code: "init" | "decode" | "network" | "upstream";
    status: number | null;
    unavailable?: boolean;
  }

  const SWITCH_PLAN_TIMEOUT = Symbol("switch-plan-timeout");
  const SWITCH_FIRST_FRAME_TIMEOUT = Symbol("switch-first-frame-timeout");
  const SWITCH_MEDIA_ERROR = Symbol("switch-media-error");
  const SWITCH_TRANSCODE_PROBE = Symbol("switch-transcode-probe");

  let status = $state<"loading" | "ready" | "error">("loading");
  let plan = $state<PlaybackPlan | null>(null);
  let planError = $state("");
  let planErrorCode = $state("");
  let planExternalUrl = $state("");
  let pstreamFailureActive = $state(false);
  let mediaError = $state("");
  let mediaErrorTitle = $state("Playback stopped");

  let rootEl = $state<HTMLDivElement>();
  let videoEl = $state<HTMLVideoElement>();
  let qualityMenuEl = $state<HTMLDivElement>();
  let qualityButtonEl = $state<HTMLButtonElement>();
  let subtitleMenuEl = $state<HTMLDivElement>();
  let subtitleButtonEl = $state<HTMLButtonElement>();
  let playing = $state(false);
  let buffering = $state(true);
  let ended = $state(false);
  let current = $state(0);
  let duration = $state(0);
  let volume = $state(1);
  let muted = $state(false);
  let controlsVisible = $state(true);
  let fullscreen = $state(false);
  let pipSupported = $state(false);
  let inPip = $state(false);
  let subtitleMenuOpen = $state(false);
  let subtitleId = $state("off");
  let subtitleTracks = $state<PlaybackSubtitle[]>([]);
  let subtitleStatus = $state<"idle" | "loading" | "ready" | "failed">("idle");
  let subtitleSize = $state<"small" | "medium" | "large">("medium");
  const SUBTITLE_SIZES = [
    { value: "small", label: "Small" },
    { value: "medium", label: "Medium" },
    { value: "large", label: "Large" },
  ] as const;
  let subtitleUrls: string[] = [];
  let subtitleGeneration = 0;
  let lastTextSubtitleId = $state("");
  // A manual choice: "off", or the language of the picked track. It survives
  // plan reloads by language because track ids change between plans.
  let subtitleChoice = $state<string | null>(null);
  // The same memory for audio, so an English default never overrides a pick.
  let audioChoice = $state<string | null>(null);
  let qualityMenuOpen = $state(false);
  let activeVariantId = $state("");
  // A manual quality pick outlives a plan reload, like the subtitle choice.
  let qualityChoice = $state<string | null>(null);
  let qualityNote = $state("");
  let qualityNoteSpinner = $state(false);
  let resumeNote = $state("");

  let pstreamSelection = $state<PstreamPendingSelection | null>(null);
  let pstreamRows = $state<PstreamMenuRow[]>([]);
  // The last row the viewer picked by hand. It wins over the quality default.
  let sourceChoice = $state<number | null>(null);
  let pstreamRowsStatus = $state<PstreamRowsStatus>("idle");
  let pstreamUnavailable = $state(0);
  let pstreamEmbedIndex = $state<number | null>(null);
  let pstreamImdbId = $state<string | null>(null);
  let pstreamFallbackTried = new Set<string>();
  let pstreamFallbackBusy = false;
  let switchBusy = $state(false);
  let switchChain = $state(false);
  let switchBufferVisible = $state(false);
  let switchFrameSeen = $state(false);
  let suppressSurfaceClick = false;

  // A source behind a browser challenge. `required` is the state the typed
  // probe reported, before the popup opens. The handle is opaque; no URL or
  // cookie from the check reaches this component.
  let challenge = $state<{
    handle: string;
    sourceName: string;
    state: BrowserCheckState | "required";
  } | null>(null);
  let challengeBusy = $state(false);
  let challengeError = $state("");
  let challengeUnavailable = $state("");
  let challengeToken = 0;
  let challengeButtonEl = $state<HTMLButtonElement>();
  // On the web there is no popup: open returns the challenged page for the
  // person to open in their own browser, and the scoped cookie they hand
  // back is verified by one poll. The desktop Tauri path is unchanged.
  const webChallenge = !isTauri();
  let challengePageUrl = $state("");
  let challengeCookie = $state("");
  let challengeCookieError = $state("");
  let challengeCookieEl = $state<HTMLInputElement>();

  let cancelled = false;
  let idleTimer: number | null = null;
  let resumeTimer: number | null = null;
  let qualityTimer: number | null = null;
  let pendingResumeSec: number | null = null;
  // A hidden page gives its native encoder back. This remembers where
  // playback was so returning to the page can reopen it at the same spot.
  let hiddenResume: {
    position: number;
    wasPlaying: boolean;
    burnInStreamId: string | null;
    subtitleId: string | null;
  } | null = null;
  let lastSaved = 0;
  let hasStarted = false;
  let autoPlayPending = true;
  let resumePlayPending = false;
  let serverStopped = false;
  let hlsInstance: HlsType | null = null;
  let hlsModule: typeof import("hls.js").default | null = null;
  let hlsToken = 0;
  let hlsStartTimer: number | null = null;
  let hlsStartFailed = $state(false);
  let transcodeStopSent = false;
  let planToken = 0;
  let pstreamRowsGeneration = 0;
  let switchToken = 0;
  let switchContext: SwitchContext | null = null;
  let switchBufferTimer: number | null = null;
  let switchFrameTimer: number | null = null;
  let switchSetup = false;
  let variantSwitchPending = false;

  // Native surface. Rust owns mpv; this component owns the overlay, the
  // sanitized clock and the typed intents.
  const native = new NativeSession();
  // The server native HLS sessions this page opened, closed through
  // player_native_close as soon as the page stops using them.
  const nativeSessions = new NativeSessionTracker();
  let engine = $state<Engine>("web");
  let nativeError = $state<NativeErrorView | null>(null);
  let nativeErrorEl = $state<HTMLDivElement>();
  let nativeFallbackUsed = false;
  let nativeEndedHandled = false;
  let nativeWasPlaying = false;
  let audioMenuOpen = $state(false);
  let audioMenuEl = $state<HTMLDivElement>();
  let audioButtonEl = $state<HTMLButtonElement>();
  let loadingLabel = $state("Opening the source.");

  const isMediaServerPlan = $derived(
    Boolean(plan?.serverId && plan?.itemId),
  );
  const isPstreamPlan = $derived(
    Boolean(
      plan &&
        !plan.serverId &&
        plan.itemId &&
        plan.itemId.startsWith("pstream:") &&
        plan.sourceName,
    ),
  );
  const isStremioPlan = $derived(
    Boolean(
      plan && !plan.serverId && plan.itemId && plan.sourceName && !isPstreamPlan,
    ),
  );
  const isPlexTitle = $derived(parsePlexItemId(id) !== null);
  const mediaServerTitle = $derived(
    parseJellyfinItemId(id) !== null || isPlexTitle,
  );
  const transcodeLabel = $derived(
    planErrorCode === "PLEX_TRANSCODE_REQUIRED" ||
      planErrorCode === "PLEX_TRANSCODE_FAILED"
      ? "Plex"
      : "Jellyfin",
  );
  function isJellyfinPlan(activePlan: PlaybackPlan | null): boolean {
    return Boolean(activePlan?.sourceName?.startsWith("Jellyfin"));
  }
  // One explicit branch decides which error panel opens. A P-Stream failure
  // never reaches the Plex transcode panel, even when it came through the
  // shared HLS path that records a transcode failure code.
  const errorPanelKind = $derived.by((): ErrorPanelKind => {
    if (pstreamFailureActive) return "source";
    if (
      planErrorCode === "JELLYFIN_TRANSCODE_REQUIRED" ||
      planErrorCode === "PLEX_TRANSCODE_REQUIRED" ||
      planErrorCode === "PLEX_TRANSCODE_FAILED"
    ) {
      return "transcode";
    }
    return "generic";
  });

  const progressPercent = $derived(
    duration > 0 ? Math.min(100, Math.max(0, (current / duration) * 100)) : 0,
  );
  const totalTime = $derived(duration > 0 ? duration : (plan?.durationSec ?? 0));
  const hasSubtitles = $derived(
    subtitleTracks.length > 0 ||
      (engine === "native" &&
        (plan?.subtitles ?? []).some((track) => track.burnIn)),
  );
  const planPromisedCaptions = $derived((plan?.subtitles.length ?? 0) > 0);
  const subtitlesInteractive = $derived(
    (subtitleStatus === "ready" && hasSubtitles) ||
      (engine === "native" &&
        (plan?.subtitles ?? []).some((track) => track.burnIn)),
  );
  const subtitleMenuRows = $derived(
    subtitleStatus === "loading" && subtitleTracks.length === 0
      ? (plan?.subtitles ?? [])
      : subtitleTracks,
  );
  const subtitleDisplayLabels = $derived(
    disambiguateSubtitleLabels(subtitleMenuRows),
  );
  const variants = $derived(plan?.variants ?? []);
  const singleNonPstreamVariant = $derived(
    !isPstreamPlan && variants.length === 1 ? (variants[0] ?? null) : null,
  );
  const qualityMenuMode = $derived(
    isPstreamPlan || variants.length !== 1 ? "picker" : "info",
  );
  const isPlexPlan = $derived(plan?.sourceName === "Plex");
  const singleVariantReason = $derived.by(() => {
    if (isPlexPlan) {
      return plan?.kind === "hls"
        ? "Plex sends one stream for this transcode. There is nothing to switch."
        : "Plex sends one direct stream for this file. There is nothing to switch.";
    }
    if (plan && isJellyfinPlan(plan)) {
      return plan.kind === "hls"
        ? "Jellyfin sends one stream for this transcode. There is nothing to switch."
        : "This file has one direct stream.";
    }
    return "This source has one quality.";
  });
  const activeVariant = $derived(
    variants.find((variant) => variant.id === activeVariantId) ??
      variants[0] ??
      null,
  );
  const activeVariantUrl = $derived(activeVariant?.url ?? plan?.url ?? "");
  // A Jellyfin transcode gives each quality its own PlaySessionId in the
  // variant URL. Progress and stop must name the session that is playing.
  const activeSessionId = $derived.by(() => {
    if (!plan) return null;
    if (plan.kind === "hls" && isJellyfinPlan(plan)) {
      const fromVariant = playbackVariantSessionId(activeVariant);
      if (fromVariant) return fromVariant;
    }
    return plan.playSessionId ?? null;
  });
  const pstreamPlanIndex = $derived.by(() => {
    if (!plan?.itemId) return -1;
    const parsed = parsePstreamItemId(plan.itemId);
    return parsed?.streamIndex ?? -1;
  });
  const pstreamActiveRow = $derived(
    pstreamEmbedIndex !== null
      ? null
      : (pstreamRows.find(
          (row) =>
            row.streamIndex === pstreamPlanIndex && row.kind === plan?.kind,
        ) ?? null),
  );
  const preferredPstreamRow = $derived(
    preferredSourceRow(pstreamRows, app.defaultQuality, sourceChoice),
  );
  // The gear menu is a quality menu. Server and mirror names stay in the
  // source list on the detail page; they never appear as fake quality levels.
  const pstreamQualityRows = $derived(qualityVariants(pstreamRows));
  const pstreamExtension = $derived(pstreamExtensionName(plan));
  const pstreamCurrentLabel = $derived.by(() => {
    if (pstreamActiveRow) return pstreamRowLabel(pstreamActiveRow);
    return `${pstreamExtension} ${(plan?.kind ?? "mp4").toUpperCase()}`;
  });
  const qualityBadge = $derived.by(() => {
    if (switchBusy) return "...";
    if (engine === "native") {
      return activeVariant?.height
        ? activeVariant.height >= 2160
          ? "4K"
          : `${activeVariant.height}p`
        : "NATIVE";
    }
    if (isPstreamPlan) {
      return sourceQualityBadge(pstreamActiveRow);
    }
    if (activeVariant?.height) {
      return activeVariant.height >= 2160 ? "4K" : `${activeVariant.height}p`;
    }
    if (plan && isJellyfinPlan(plan) && plan.kind === "hls" && activeVariant?.label) {
      return activeVariant.label.toUpperCase();
    }
    return plan?.kind === "hls" ? "HLS" : "AUTO";
  });
  const qualityLabel = $derived.by(() => {
    if (isPstreamPlan) {
      if (pstreamActiveRow) return qualityRowLabel(pstreamActiveRow);
      return activeVariant?.label ?? "Source";
    }
    return activeVariant?.label ?? "Quality";
  });
  const qualityOptionsUnavailable = $derived(
    !isPstreamPlan && variants.length === 0,
  );
  const qualityHint = $derived.by(() => {
    if (!isPstreamPlan) {
      return "";
    }
    if (pstreamSelection === null) {
      return "This title opened without source details. Go back and press Play again.";
    }
    if (pstreamRowsStatus === "idle" || pstreamRowsStatus === "loading") {
      return "Reading source options.";
    }
    if (pstreamRowsStatus === "verifying") {
      return "Checking sources.";
    }
    if (pstreamRowsStatus === "error") {
      return "Source options could not load. Go back and press Play again.";
    }
    if (pstreamRows.length === 0 && pstreamUnavailable > 0) {
      return `${pstreamUnavailable} sources unavailable right now.`;
    }
    if (pstreamRows.length === 0) {
      if (pstreamEmbedIndex !== null) {
        return "This source link plays as resolved. It lists no separate qualities.";
      }
      return "This package finds links only. Open the source link from the detail page.";
    }
    return sourceQualityHint(pstreamRows);
  });
  const pstreamHasProxy = $derived(
    pstreamRows.some((row) => row.needsProxy),
  );
  function subtitleDisplayLabel(track: PlaybackSubtitle): string {
    const index = subtitleTracks.findIndex((item) => item.id === track.id);
    const labels = disambiguateSubtitleLabels(subtitleTracks);
    return (index >= 0 ? labels[index] : undefined) ?? track.label;
  }

  const subtitleLabel = $derived.by(() => {
    if (subtitleId === "off") return "Off";
    const track = subtitleTracks.find((item) => item.id === subtitleId);
    return track ? subtitleDisplayLabel(track) : "Off";
  });
  const subtitleHint = $derived.by(() => {
    if (subtitleStatus === "loading") return "Subtitles are loading.";
    if (subtitlesInteractive) return `Subtitles: ${subtitleLabel}`;
    if (planPromisedCaptions) return "Subtitles did not load for this source.";
    return "No subtitles for this source.";
  });
  const volumeIcon = $derived(
    muted || volume === 0 ? "volume-muted" : "volume",
  );
  const nativeMode = $derived(engine === "native");
  const nativeAudioLabels = $derived(disambiguateTrackLabels(native.audio));
  const nativeBurnInTracks = $derived(
    nativeMode ? (plan?.subtitles ?? []).filter((track) => track.burnIn) : [],
  );
  const audioHint = $derived(
    native.audio.length === 0
      ? "No audio tracks for this source."
      : native.audio.length === 1
        ? "Audio: one track"
        : "Audio tracks",
  );
  const canUseServerFallback = $derived(Boolean(plan?.serverId && plan?.itemId));

  function pstreamExtensionName(activePlan: PlaybackPlan | null): string {
    const suffix = " Pstream stream";
    const label = activePlan?.licenseLabel ?? "";
    if (label.endsWith(suffix)) return label.slice(0, -suffix.length);
    return activePlan?.sourceName ?? "P-Stream";
  }

  // Pure source check so the error panel branch does not depend on the panel
  // markup or on an error code another source also uses.
  function pstreamPlanSource(activePlan: PlaybackPlan | null): string | null {
    if (!activePlan || activePlan.serverId) return null;
    if (!activePlan.itemId?.startsWith("pstream:") || !activePlan.sourceName) {
      return null;
    }
    return pstreamExtensionName(activePlan);
  }

  function pstreamRowLabel(row: PstreamMenuRow): string {
    return sourceRowTitle(pstreamExtension, row);
  }

  /** The ids a challenge probe needs, from the open selection or the plan. */
  function challengePlanInput(): ExtensionPlanInput | null {
    if (pstreamSelection) {
      return {
        extensionId: pstreamSelection.extensionId,
        tmdbId: pstreamSelection.tmdbId,
        type: pstreamSelection.type,
        season: pstreamSelection.season,
        episode: pstreamSelection.episode,
        streamIndex:
          pstreamPlanIndex >= 0
            ? pstreamPlanIndex
            : pstreamSelection.streamIndex,
        embedIndex: pstreamEmbedIndex,
        startPositionSec: null,
      };
    }
    const parsed = plan?.itemId ? parsePstreamItemId(plan.itemId) : null;
    if (!parsed || !plan?.sourceName) return null;
    return {
      extensionId: plan.sourceName,
      tmdbId: parsed.tmdbId,
      type: parsed.type,
      season: parsed.season,
      episode: parsed.episode,
      streamIndex: parsed.streamIndex,
      embedIndex: null,
      startPositionSec: null,
    };
  }

  /**
   * After a source failure, ask Rust whether it was a challenge. Only a typed
   * `required` answer opens the panel; a codec or network error keeps the
   * ordinary source copy.
   */
  async function startChallengeProbe(
    activePlan: PlaybackPlan | null = plan,
  ): Promise<void> {
    if (challenge !== null || challengeBusy) return;
    if (!pstreamPlanSource(activePlan) && pstreamSelection === null) return;
    const input = challengePlanInput();
    if (!input) return;
    challengeBusy = true;
    challengeUnavailable = "";
    try {
      const probe = await browserCheckProbe(input);
      if (!probe.required || !probe.handle) return;
      challengeError = "";
      challengePageUrl = "";
      challengeCookie = "";
      challengeCookieError = "";
      challenge = {
        handle: probe.handle,
        sourceName: probe.sourceName,
        state: "required",
      };
      await tick();
      challengeButtonEl?.focus();
    } catch (caught) {
      // The browser check commands are not implemented on the web server
      // yet. Say so once instead of silently dropping the offer.
      if (apiErrorCode(caught) === "NOT_IMPLEMENTED") {
        challengeUnavailable =
          "Browser verification is not implemented on the self-hosted server yet (HTTP 501). The source error above is the whole answer.";
      }
    } finally {
      challengeBusy = false;
    }
  }

  async function openChallenge(): Promise<void> {
    if (
      !challenge ||
      (challenge.state !== "required" && challenge.state !== "failed") ||
      challengeBusy
    ) {
      return;
    }
    challengeBusy = true;
    challengeError = "";
    const handle = challenge.handle;
    try {
      const status = await browserCheckOpen(handle);
      if (!challenge || challenge.handle !== handle) return;
      if (status.state === "waiting" && status.pageUrl) {
        // Web: no popup opens and nothing polls in the background. The
        // person opens the page themselves and hands the cookie back
        // through submitChallengeCookie, which verifies it on poll.
        challengePageUrl = status.pageUrl;
        challengeCookie = "";
        challengeCookieError = "";
        challenge = { ...challenge, state: "waiting" };
        await tick();
        challengeCookieEl?.focus();
      } else if (status.state === "waiting") {
        challenge = { ...challenge, state: "waiting" };
        await tick();
        challengeButtonEl?.focus();
        void pollChallenge(handle);
      } else {
        applyChallengeStatus(status);
      }
    } catch (caught) {
      if (!challenge || challenge.handle !== handle) return;
      challengeError = describeApiError(caught);
      challenge = { ...challenge, state: "failed" };
      await tick();
      challengeButtonEl?.focus();
    } finally {
      challengeBusy = false;
    }
  }

  async function pollChallenge(handle: string): Promise<void> {
    const token = ++challengeToken;
    // The Rust side owns the real deadline and clears its store there. This
    // second bound keeps the page honest if a poll never answers.
    const deadline = Date.now() + 180_000;
    while (
      challenge?.handle === handle &&
      challenge.state === "waiting" &&
      token === challengeToken
    ) {
      if (Date.now() >= deadline) {
        challenge = { ...challenge, state: "timedOut" };
        void browserCheckCancel(handle).catch(() => undefined);
        return;
      }
      await new Promise((resolve) => window.setTimeout(resolve, 1000));
      if (
        challenge?.handle !== handle ||
        challenge.state !== "waiting" ||
        token !== challengeToken
      ) {
        return;
      }
      let status: BrowserCheckStatus;
      try {
        status = await browserCheckPoll(handle);
      } catch {
        continue;
      }
      if (status.state === "waiting") continue;
      applyChallengeStatus(status);
      return;
    }
  }

  /**
   * Web handoff: send the one scoped cookie value the person pasted. The
   * field clears as soon as the value leaves it. Solved only after the
   * server verified the cookie against the source; a waiting answer means
   * the check is still open and the cookie was not kept.
   */
  async function submitChallengeCookie(): Promise<void> {
    if (
      !challenge ||
      challenge.state !== "waiting" ||
      challengeBusy ||
      !challengePageUrl
    ) {
      return;
    }
    const handle = challenge.handle;
    const cookie = challengeCookie.trim();
    challengeCookie = "";
    if (!cookie) {
      challengeCookieError = "Paste the cf_clearance cookie value first.";
      await tick();
      challengeCookieEl?.focus();
      return;
    }
    challengeBusy = true;
    challengeCookieError = "";
    try {
      const status = await browserCheckPoll(handle, cookie);
      if (!challenge || challenge.handle !== handle) return;
      if (status.state === "solved") {
        applyChallengeStatus(status);
        return;
      }
      if (status.state === "waiting") {
        challengeCookieError =
          "That cookie did not clear the check. Solve the challenge on the opened page, copy the cf_clearance cookie again, and try once more. The cookie was not kept.";
        await tick();
        challengeCookieEl?.focus();
        return;
      }
      applyChallengeStatus(status);
    } catch (caught) {
      if (!challenge || challenge.handle !== handle) return;
      challengeCookieError = describeApiError(caught);
      await tick();
      challengeCookieEl?.focus();
    } finally {
      challengeBusy = false;
    }
  }

  function applyChallengeStatus(status: BrowserCheckStatus): void {
    if (!challenge) return;
    if (status.state === "solved") {
      challenge = null;
      challengeToken += 1;
      challengePageUrl = "";
      challengeCookie = "";
      challengeCookieError = "";
      void retryAfterChallenge(status);
      return;
    }
    challenge = { ...challenge, state: status.state };
    void tick().then(() => challengeButtonEl?.focus());
  }

  /** Retry the stream the check solved, on the plan already open. */
  async function retryAfterChallenge(result: BrowserCheckStatus): Promise<void> {
    const url = result.streamUrl;
    if (!url || !plan) {
      await loadPlan();
      return;
    }
    const kind = result.kind ?? plan.kind;
    plan = {
      ...plan,
      url,
      kind,
      variants: plan.variants.map((variant) =>
        variant.id === activeVariantId
          ? { ...variant, url, kind }
          : variant,
      ),
    };
    planError = "";
    planErrorCode = "";
    pstreamFailureActive = false;
    mediaError = "";
    status = "ready";
    await tick();
    retryMedia();
  }

  async function cancelChallenge(): Promise<void> {
    if (!challenge) return;
    const handle = challenge.handle;
    challengeError = "";
    challengeCookie = "";
    challengeCookieError = "";
    challengeToken += 1;
    let status: BrowserCheckStatus | null = null;
    try {
      status = await browserCheckCancel(handle);
    } catch {
      // The store clears in Rust even if the popup is already gone.
    }
    if (!challenge || challenge.handle !== handle) return;
    if (status?.state === "solved") {
      applyChallengeStatus(status);
      return;
    }
    challenge = { ...challenge, state: status?.state ?? "cancelled" };
    await tick();
    challengeButtonEl?.focus();
  }

  async function restartChallenge(): Promise<void> {
    if (!challenge) return;
    challengeError = "";
    if (webChallenge) {
      // A web handle that cancelled or timed out is terminal on the
      // server, so a retry starts a fresh probe instead of reopening it.
      challenge = null;
      challengePageUrl = "";
      challengeCookie = "";
      challengeCookieError = "";
      challengeToken += 1;
      await startChallengeProbe();
      return;
    }
    challenge = { ...challenge, state: "required" };
    await tick();
    await openChallenge();
  }

  function menuTransition(
    _node: HTMLElement,
    duration: number,
  ): {
    duration: number;
    easing: (value: number) => number;
    css: (value: number) => string;
  } {
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    return {
      duration: reduce ? 0 : duration,
      easing: cubicOut,
      css: (value: number) =>
        `opacity: ${value}; transform: translateY(${(1 - value) * 6}px);`,
    };
  }

  function menuIn(node: HTMLElement) {
    return menuTransition(node, 160);
  }

  function menuOut(node: HTMLElement) {
    return menuTransition(node, 120);
  }

  function chipFade(_node: HTMLElement) {
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    return {
      duration: reduce ? 0 : 200,
      css: (value: number) => `opacity: ${value};`,
    };
  }

  function bufferFade(_node: HTMLElement) {
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    return {
      duration: reduce ? 0 : 150,
      css: (value: number) => `opacity: ${value};`,
    };
  }

  function decoderLabel(variant: PlaybackVariant | null | undefined): string {
    if (!variant) return "";
    if (variant.decoder === "native") return "Native";
    return variant.kind === "hls" ? "HLS" : "Web";
  }

  function formatTime(value: number): string {
    if (!Number.isFinite(value) || value < 0) value = 0;
    const total = Math.floor(value);
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    const pad = (part: number) => String(part).padStart(2, "0");
    return hours > 0
      ? `${hours}:${pad(minutes)}:${pad(seconds)}`
      : `${minutes}:${pad(seconds)}`;
  }

  function readStoredVolume(): void {
    try {
      const raw = localStorage.getItem("marquee.player.volume");
      if (!raw) return;
      const value = Number(raw);
      if (Number.isFinite(value) && value >= 0 && value <= 1) {
        volume = value;
        muted = value === 0;
      }
    } catch {
      // Volume keeps its defaults when storage is unavailable.
    }
  }

  function storeVolume(): void {
    try {
      localStorage.setItem("marquee.player.volume", String(volume));
    } catch {
      // A blocked store only loses the preference.
    }
  }

  function readStoredSubtitleSize(): void {
    try {
      const raw = localStorage.getItem("marquee.player.subtitleSize");
      if (raw === "small" || raw === "medium" || raw === "large") {
        subtitleSize = raw;
      }
    } catch {
      // A blocked store only loses the preference.
    }
  }

  function setSubtitleSize(size: "small" | "medium" | "large"): void {
    subtitleSize = size;
    try {
      localStorage.setItem("marquee.player.subtitleSize", size);
    } catch {
      // A blocked store only loses the preference.
    }
    const label =
      size === "small" ? "Small" : size === "large" ? "Large" : "Medium";
    app.announce(`Subtitle size: ${label}`);
    wake();
  }

  async function loadHls(): Promise<typeof import("hls.js").default | null> {
    if (hlsModule) return hlsModule;
    try {
      const module = await import("hls.js");
      hlsModule = module.default;
      return hlsModule;
    } catch {
      return null;
    }
  }

  function destroyHls(): void {
    hlsToken += 1;
    if (hlsStartTimer !== null) {
      window.clearTimeout(hlsStartTimer);
      hlsStartTimer = null;
    }
    if (hlsInstance) {
      hlsInstance.destroy();
      hlsInstance = null;
    }
  }

  function planSessionId(activePlan: PlaybackPlan | null): string | null {
    if (!activePlan) return null;
    if (activePlan.kind === "hls" && isJellyfinPlan(activePlan)) {
      const variant =
        activePlan.variants.find((entry) => entry.id === activeVariantId) ??
        activePlan.variants.find(
          (entry) => entry.id === activePlan.defaultVariantId,
        );
      const fromVariant = playbackVariantSessionId(variant);
      if (fromVariant) return fromVariant;
    }
    return activePlan.playSessionId ?? null;
  }

  async function stopTranscodeFor(
    activePlan: PlaybackPlan | null,
    sessionId?: string | null,
  ): Promise<void> {
    const id = sessionId ?? planSessionId(activePlan);
    if (!activePlan || activePlan.kind !== "hls" || !activePlan.serverId || !id) {
      return;
    }
    try {
      await mediaTranscodeStop(activePlan.serverId, id);
    } catch {
      // An abandoned transcode ends on its own; the player still stops.
    }
  }

  async function stopTranscode(
    activePlan: PlaybackPlan | null = plan,
    sessionId?: string | null,
  ): Promise<void> {
    if (!activePlan || activePlan.kind !== "hls" || transcodeStopSent) {
      return;
    }
    transcodeStopSent = true;
    await stopTranscodeFor(activePlan, sessionId);
  }

  function displaySourceFailure(
    activePlan: PlaybackPlan | null,
    message: string,
  ): void {
    if (activePlan) plan = activePlan;
    planError = message;
    if (pstreamPlanSource(activePlan)) {
      pstreamFailureActive = true;
      planErrorCode = "PSTREAM_SOURCE_FAILED";
    } else if (isJellyfinPlan(activePlan)) {
      planErrorCode = "JELLYFIN_TRANSCODE_REQUIRED";
    } else {
      planErrorCode = "PLEX_TRANSCODE_FAILED";
    }
    hlsStartFailed = true;
    planExternalUrl = activePlan?.sourcePage ?? "";
    mediaError = "";
    buffering = false;
    status = "error";
    destroyHls();
    void stopTranscode(activePlan);
    if (pstreamPlanSource(activePlan)) void startChallengeProbe(activePlan);
  }

  function showTranscodeFallback(
    activePlan: PlaybackPlan | null,
    message: string,
    allowFallback = true,
  ): void {
    // A pstream file that never yields a frame is still a failed variant.
    // Try the next live file or package before showing the error panel.
    if (
      allowFallback &&
      !cancelled &&
      !switchChain &&
      activePlan &&
      pstreamPlanSource(activePlan)
    ) {
      if (hlsStartTimer !== null) {
        window.clearTimeout(hlsStartTimer);
        hlsStartTimer = null;
      }
      const position = playbackClock().position;
      void tryPstreamFallback(position > 1 ? Math.round(position) : null).then(
        (handled) => {
          if (!handled && !cancelled) displaySourceFailure(activePlan, message);
        },
      );
      return;
    }
    displaySourceFailure(activePlan, message);
  }

  interface HlsProbeResult {
    ok: boolean;
    status: number | null;
  }

  async function probeHls(url: string): Promise<HlsProbeResult> {
    if (!url) return { ok: false, status: null };
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 15000);
    try {
      const response = await fetch(url, {
        headers: { Accept: "application/vnd.apple.mpegurl, */*" },
        signal: controller.signal,
      });
      if (!response.ok) return { ok: false, status: response.status };
      const body = await response.text();
      return {
        ok: body.trimStart().startsWith("#EXTM3U"),
        status: response.status,
      };
    } catch {
      return { ok: false, status: null };
    } finally {
      window.clearTimeout(timeout);
    }
  }

  /** The caption tracks the video element actually carries, in DOM order. */
  function captionTextTracks(video: HTMLVideoElement): TextTrack[] {
    return Array.from(video.textTracks).filter(
      (track) => track.kind === "subtitles" || track.kind === "captions",
    );
  }

  /**
   * hls.js adds text tracks from the HLS master even when the plan carries no
   * subtitle list. Mirror them into the menu so the caption button reflects
   * what the stream really has, with the label and language hls.js read.
   */
  function syncHlsTextTracks(video: HTMLVideoElement): void {
    if (!plan || plan.subtitles.length > 0) return;
    const tracks = captionTextTracks(video);
    if (tracks.length === 0) return;
    subtitleTracks = tracks.map((track, index) => ({
      id: `hls-${index}`,
      language: track.language || "und",
      label:
        track.label?.trim() ||
        track.language?.trim() ||
        `Subtitle ${index + 1}`,
      url: "",
      burnIn: false,
    }));
    subtitleStatus = "ready";
    applyPreferredSubtitle();
  }

  /** English audio first, unless the user picked a language. */
  function applyHlsAudioPreference(instance: HlsType): void {
    const tracks = instance.audioTracks;
    if (tracks.length <= 1) return;
    const index = preferredAudioIndex(
      tracks.map((track) => ({ language: track.lang, name: track.name })),
      audioChoice,
    );
    if (index !== null && instance.audioTrack !== index) {
      instance.audioTrack = index;
    }
  }

  /**
   * A pack that lists one quality per row can point every row at the same
   * master. The chosen row then names the level hls.js should start on. When
   * the master has no matching level, the nearest height wins; when there is
   * no stated height, hls.js keeps its own choice.
   */
  function applyHlsQualityPreference(instance: HlsType): void {
    if (!isPstreamPlan) return;
    const wanted = qualityToken(pstreamActiveRow?.qualityLabel)?.height ?? 0;
    if (wanted <= 0 || instance.levels.length === 0) return;
    let index = instance.levels.findIndex((level) => level.height === wanted);
    if (index < 0) {
      let best = Number.POSITIVE_INFINITY;
      for (let candidate = 0; candidate < instance.levels.length; candidate += 1) {
        const height = instance.levels[candidate]?.height ?? 0;
        if (height <= 0) continue;
        const distance = Math.abs(height - wanted);
        if (distance < best) {
          best = distance;
          index = candidate;
        }
      }
    }
    if (index >= 0 && instance.currentLevel !== index) {
      instance.currentLevel = index;
    }
  }

  async function attachHls(
    video: HTMLVideoElement,
    url: string,
    activePlan: PlaybackPlan,
  ): Promise<void> {
    destroyHls();
    const token = hlsToken;
    const Hls = await loadHls();
    if (token !== hlsToken) return;
    if (!Hls || !Hls.isSupported()) {
      showTranscodeFallback(
        activePlan,
        "This build cannot decode HLS. Try another source or open the item in its own player.",
      );
      return;
    }
    const instance = new Hls({
      enableWorker: true,
      lowLatencyMode: false,
      backBufferLength: 90,
    });
    hlsInstance = instance;
    // The HLS path is shared with Plex and Jellyfin. Keep each server's wording
    // in its own panel and give a source failure its own honest copy.
    const pstream = pstreamPlanSource(activePlan) !== null;
    const jellyfin = isJellyfinPlan(activePlan);
    let networkRecovered = false;
    let mediaRecovered = false;
    instance.on(Hls.Events.MANIFEST_PARSED, () => {
      buffering = false;
      applyHlsAudioPreference(instance);
      applyHlsQualityPreference(instance);
      void tick().then(() => {
        if (hlsInstance === instance) syncHlsTextTracks(video);
      });
    });
    instance.on(Hls.Events.SUBTITLE_TRACKS_UPDATED, () => {
      if (hlsInstance === instance) syncHlsTextTracks(video);
    });
    instance.on(Hls.Events.AUDIO_TRACKS_UPDATED, () => {
      if (hlsInstance === instance) applyHlsAudioPreference(instance);
    });
    instance.on(Hls.Events.ERROR, (_event, data) => {
      if (!data.fatal) return;
      if (data.type === Hls.ErrorTypes.NETWORK_ERROR && !networkRecovered) {
        networkRecovered = true;
        instance.startLoad();
        return;
      }
      if (data.type === Hls.ErrorTypes.MEDIA_ERROR && !mediaRecovered) {
        mediaRecovered = true;
        instance.recoverMediaError();
        return;
      }
      showTranscodeFallback(
        activePlan,
        pstream
          ? "This source stopped before playback could start. Try another source or go back to the item."
          : jellyfin
            ? "The Jellyfin transcode stopped before playback could start. Open the item in Jellyfin instead."
            : "The Plex transcode stopped before playback could start. Open the item in Plex instead.",
      );
    });
    instance.loadSource(url);
    instance.attachMedia(video);
    // The same 30 second no-segment window covers Plex, Jellyfin and pstream
    // HLS. A playlist that attaches but never yields a frame lands in the source
    // failure panel instead of spinning at 0:00 forever.
    hlsStartTimer = window.setTimeout(() => {
      hlsStartTimer = null;
      if (video.currentTime > 0.5 || video.readyState >= 3) return;
      showTranscodeFallback(
        activePlan,
        pstream
          ? "This source did not start in time. Try another source or go back to the item."
          : jellyfin
            ? "The Jellyfin transcode did not start. Open the item in Jellyfin instead."
            : "The Plex transcode did not start. Open the item in Plex instead.",
      );
    }, 30000);
  }

  interface PlanLoadOptions {
    startPositionSec?: number | null;
    burnInStreamId?: string | null;
    subtitleId?: string;
    /** One-time server fallback after the native surface fails. */
    forceTranscode?: boolean;
    /** Position to seek to once a reloaded stream is ready. */
    resumeAtSec?: number | null;
    /**
     * A fallback already chose this exact row. It wins over the plan index of
     * the failed plan, which still points at the variant that just died.
     */
    pstreamSelection?: PstreamPendingSelection | null;
  }

  async function loadPlan(options: PlanLoadOptions = {}): Promise<void> {
    const token = planToken + 1;
    planToken = token;
    const requestedSubtitleId = options.subtitleId;
    status = "loading";
    loadingLabel = "Opening the source.";
    clearSubtitleTracks();
    planError = "";
    planErrorCode = "";
    planExternalUrl = "";
    pstreamFailureActive = false;
    hlsStartFailed = false;
    mediaError = "";
    mediaErrorTitle = "Playback stopped";
    serverStopped = false;
    transcodeStopSent = false;
    const request: MediaPlaybackPlanOptions = {
      subtitleStreamId: options.burnInStreamId ?? null,
      startPositionSec: options.startPositionSec ?? null,
      forceTranscode: options.forceTranscode ?? false,
    };
    try {
      const pendingStremio = peekPendingStremioSelection();
      const stremioForThisTitle = pendingStremio !== null && pendingStremio.titleId === id;
      if (stremioForThisTitle) {
        takePendingStremioSelection();
      }
      const pendingPstream = peekPendingPstreamSelection();
      const pstreamForThisTitle = pendingPstream !== null && pendingPstream.titleId === id;
      if (pstreamForThisTitle) {
        takePendingPstreamSelection();
      }
      // A replay or retry has no pending row to read. The selection that opened
      // playback stays on the component so the same package and indices are
      // planned again without a new detail page visit. After a row switch the
      // current plan index wins, and the embed origin is the current one.
      const storedPstream =
        pstreamSelection !== null && pstreamSelection.titleId === id
          ? {
              ...pstreamSelection,
              streamIndex:
                pstreamPlanIndex >= 0
                  ? pstreamPlanIndex
                  : pstreamSelection.streamIndex,
              embedIndex: pstreamEmbedIndex,
            }
          : null;
      const pstreamSource =
        options.pstreamSelection ??
        (pstreamForThisTitle && pendingPstream !== null
          ? pendingPstream
          : storedPstream);
      if (options.pstreamSelection) {
        pstreamSelection = options.pstreamSelection;
        pstreamEmbedIndex = options.pstreamSelection.embedIndex;
      } else if (pstreamForThisTitle && pendingPstream !== null) {
        pstreamSelection = pendingPstream;
        pstreamEmbedIndex = pendingPstream.embedIndex;
        pstreamFallbackTried.clear();
      }
      let fetched: PlaybackPlan;
      if (stremioForThisTitle && pendingStremio !== null) {
        fetched = await stremioAddonPlan({
          addonId: pendingStremio.addonId,
          videoId: pendingStremio.videoId,
          streamIndex: pendingStremio.streamIndex,
          startPositionSec: options.startPositionSec ?? null,
        });
      } else if (pstreamSource) {
        // Mark the source before the call, so a rejected plan also opens the
        // source error panel instead of a media-server panel.
        pstreamFailureActive = true;
        fetched = await extensionPlan({
          extensionId: pstreamSource.extensionId,
          tmdbId: pstreamSource.tmdbId,
          type: pstreamSource.type,
          season: pstreamSource.season,
          episode: pstreamSource.episode,
          streamIndex: pstreamSource.streamIndex,
          embedIndex: pstreamSource.embedIndex,
          startPositionSec: options.startPositionSec ?? null,
        });
      } else {
        fetched = await playerSource(id, request);
      }
      if (cancelled || token !== planToken) {
        void stopTranscodeFor(fetched);
        return;
      }
      if (fetched.headers.length > 0) {
        plan = fetched;
        applyInitialVariant(fetched);
        if (pstreamPlanSource(fetched)) pstreamFailureActive = true;
        planError =
          "This source needs request headers that the HTML5 player cannot send yet.";
        status = "error";
        return;
      }
      const routeHint =
        fetched.variants.find((entry) => entry.id === fetched.defaultVariantId) ??
        fetched.variants[0];
      const nativeRoute = routeHint?.decoder === "native";
      // A native row never loads hls.js or probes a playlist. mpv reads the
      // stream through the loopback proxy.
      if (fetched.kind === "hls" && !nativeRoute) {
        const Hls = await loadHls();
        if (cancelled || token !== planToken) {
          void stopTranscodeFor(fetched);
          return;
        }
        if (!Hls || !Hls.isSupported()) {
          plan = fetched;
          applyInitialVariant(fetched);
          duration = fetched.durationSec;
          showTranscodeFallback(
            fetched,
            "This build cannot decode HLS. Try another source or open the item in its own player.",
          );
          return;
        }
      }
      plan = fetched;
      applyInitialVariant(fetched);
      duration = fetched.durationSec;
      if (fetched.kind === "hls" && !nativeRoute) {
        const variant =
          fetched.variants.find((entry) => entry.id === activeVariantId) ??
          fetched.variants[0];
        const probe = await probeHls(variant?.url ?? fetched.url);
        if (!probe.ok) {
          if (cancelled || token !== planToken) {
            void stopTranscodeFor(fetched);
            return;
          }
          // A dead file is a failed variant, not the end of the title. Try the
          // next file or package before showing a source failure panel.
          if (
            pstreamPlanSource(fetched) &&
            (await tryPstreamFallback(options.startPositionSec ?? null))
          ) {
            return;
          }
          // Name the status the source actually answered. A 502 is the source
          // or its proxy failing, not a codec the player could not decode.
          showTranscodeFallback(
            fetched,
            probe.status !== null && probe.status !== 200
              ? `The source answered ${probe.status}. Try another source or open the item in its own player.`
              : "That stream did not return a playable playlist. Try another source or open the item in its own player.",
            false,
          );
          return;
        }
      }
      if (cancelled || token !== planToken) {
        void stopTranscodeFor(fetched);
        return;
      }
      const routeVariant =
        fetched.variants.find((entry) => entry.id === activeVariantId) ??
        fetched.variants[0];
      if (routeVariant?.decoder === "native") {
        await applyResume(fetched);
        await openNative(fetched);
        return;
      }
      await loadSubtitleTracks(fetched.subtitles);
      if (options.resumeAtSec != null) {
        // A reload at a known position does not need the resume lookup.
        pendingResumeSec =
          options.resumeAtSec > 0.5 ? options.resumeAtSec : null;
      } else {
        await applyResume(fetched);
      }
      status = "ready";
      pstreamFallbackTried.clear();
      await tick();
      if (requestedSubtitleId !== undefined) {
        applySubtitleSelection(requestedSubtitleId);
      } else {
        applyPreferredSubtitle();
      }
      if (videoEl) {
        videoEl.volume = volume;
        videoEl.muted = muted;
      }
      if (
        fetched.itemId?.startsWith("pstream:") &&
        pstreamSelection !== null &&
        pstreamRowsStatus === "idle"
      ) {
        void loadPstreamRows();
      }
    } catch (caught) {
      if (cancelled || token !== planToken) return;
      if (
        pstreamFailureActive &&
        !isOfflineError(caught) &&
        (await tryPstreamFallback(options.startPositionSec ?? null))
      ) {
        return;
      }
      planError = describeApiError(caught);
      planErrorCode = apiErrorCode(caught) ?? "";
      planExternalUrl =
        caught instanceof ApiCallError ? (caught.externalUrl ?? "") : "";
      status = "error";
      if (pstreamFailureActive) void startChallengeProbe(plan);
    }
  }

  function applyInitialVariant(fetched: PlaybackPlan): void {
    // The plan's default follows the Settings preference. A manual pick wins
    // while that variant still exists in the new plan.
    const remembered = qualityChoice
      ? fetched.variants.find((variant) => variant.id === qualityChoice)
      : undefined;
    activeVariantId =
      remembered?.id ??
      fetched.variants.find(
        (variant) => variant.id === fetched.defaultVariantId,
      )?.id ??
      fetched.variants[0]?.id ??
      "";
  }

  function showChip(message: string, duration = 3000, spinner = false): void {
    qualityNote = message;
    qualityNoteSpinner = spinner;
    if (qualityTimer !== null) window.clearTimeout(qualityTimer);
    qualityTimer = null;
    if (duration <= 0) return;
    qualityTimer = window.setTimeout(() => {
      qualityNote = "";
      qualityNoteSpinner = false;
      qualityTimer = null;
    }, duration);
  }

  function focusMenuSelection(menu: HTMLDivElement | undefined): void {
    if (!menu) return;
    const checked = menu.querySelector<HTMLElement>(
      "[role='menuitemradio'][aria-checked='true']:not([aria-disabled='true'])",
    );
    const preferred = menu.querySelector<HTMLElement>(
      "[data-preferred='true']:not([aria-disabled='true'])",
    );
    const first = menu.querySelector<HTMLElement>(
      "[role='menuitemradio']:not([aria-disabled='true'])",
    );
    (checked ?? preferred ?? first ?? menu).focus();
  }

  async function toggleQualityMenu(): Promise<void> {
    if (switchBusy) return;
    if (qualityMenuOpen) {
      qualityMenuOpen = false;
      qualityButtonEl?.focus();
      wake();
      return;
    }
    subtitleMenuOpen = false;
    audioMenuOpen = false;
    qualityMenuOpen = true;
    if (
      isPstreamPlan &&
      pstreamSelection !== null &&
      (pstreamRowsStatus === "idle" || pstreamRowsStatus === "error")
    ) {
      void loadPstreamRows();
    }
    wake();
    await tick();
    focusMenuSelection(qualityMenuEl);
  }

  async function toggleSubtitleMenu(): Promise<void> {
    if (!hasSubtitles && subtitleStatus !== "loading") return;
    if (subtitleMenuOpen) {
      subtitleMenuOpen = false;
      subtitleButtonEl?.focus();
      wake();
      return;
    }
    qualityMenuOpen = false;
    audioMenuOpen = false;
    subtitleMenuOpen = true;
    wake();
    await tick();
    focusMenuSelection(subtitleMenuEl);
  }

  function closeMenus(focusButton: boolean): void {
    const qualityWasOpen = qualityMenuOpen;
    const subtitleWasOpen = subtitleMenuOpen;
    const audioWasOpen = audioMenuOpen;
    qualityMenuOpen = false;
    subtitleMenuOpen = false;
    audioMenuOpen = false;
    if (focusButton) {
      if (qualityWasOpen) qualityButtonEl?.focus();
      else if (subtitleWasOpen) subtitleButtonEl?.focus();
      else if (audioWasOpen) audioButtonEl?.focus();
    }
    wake();
  }

  function onDocumentPointerDown(event: PointerEvent): void {
    if (!qualityMenuOpen && !subtitleMenuOpen && !audioMenuOpen) return;
    const target = event.target;
    if (!(target instanceof Node)) return;
    if (qualityMenuOpen) {
      if (
        qualityMenuEl?.contains(target) ||
        qualityButtonEl?.contains(target)
      ) {
        return;
      }
    } else if (subtitleMenuOpen) {
      if (
        subtitleMenuEl?.contains(target) ||
        subtitleButtonEl?.contains(target)
      ) {
        return;
      }
    } else if (audioMenuOpen) {
      if (
        audioMenuEl?.contains(target) ||
        audioButtonEl?.contains(target)
      ) {
        return;
      }
    }
    suppressSurfaceClick = true;
    window.setTimeout(() => {
      suppressSurfaceClick = false;
    }, 0);
    closeMenus(true);
  }

  function onMenuKeydown(
    event: KeyboardEvent,
    menu: "quality" | "subtitle" | "audio",
  ): void {
    if (event.key === "Tab") {
      event.preventDefault();
      event.stopPropagation();
      if (menu === "quality") {
        qualityMenuOpen = false;
        qualityButtonEl?.focus();
      } else if (menu === "subtitle") {
        subtitleMenuOpen = false;
        subtitleButtonEl?.focus();
      } else {
        audioMenuOpen = false;
        audioButtonEl?.focus();
      }
      wake();
      return;
    }
    if (
      event.key !== "ArrowDown" &&
      event.key !== "ArrowUp" &&
      event.key !== "Home" &&
      event.key !== "End"
    ) {
      return;
    }
    const container = event.currentTarget;
    if (!(container instanceof HTMLElement)) return;
    event.preventDefault();
    event.stopPropagation();
    const items = Array.from(
      container.querySelectorAll<HTMLElement>(
        "[role='menuitemradio']:not([aria-disabled='true'])",
      ),
    );
    if (items.length === 0) return;
    const index = items.indexOf(document.activeElement as HTMLElement);
    let next = index < 0 ? 0 : index;
    if (event.key === "ArrowDown") {
      next = index < 0 ? 0 : Math.min(items.length - 1, index + 1);
    } else if (event.key === "ArrowUp") {
      next = index < 0 ? items.length - 1 : Math.max(0, index - 1);
    } else if (event.key === "Home") {
      next = 0;
    } else if (event.key === "End") {
      next = items.length - 1;
    }
    items[next]?.focus();
  }

  /**
   * Resolve and verify one package's rows for a fallback decision. The page
   * still sends ids only; Rust reads the URLs. A failed verify leaves every
   * row unknown, which is not proof of death.
   */
  async function pstreamMenuRowsFor(
    selection: PstreamPendingSelection,
  ): Promise<PstreamMenuRow[]> {
    const result = await extensionRunPstream(selection.extensionId, {
      tmdbId: selection.tmdbId,
      type: selection.type,
      season: selection.season,
      episode: selection.episode,
      imdbId: pstreamImdbId,
    });
    const resolved: PstreamMenuRow[] = result.pstreams.map((stream, index) => ({
      streamIndex: index,
      extensionId: selection.extensionId,
      qualityLabel: stream.sourceLabel?.trim() || undefined,
      kind: stream.kind,
      needsProxy: stream.needsProxy,
      captionCount: stream.captions.length,
      verifyState: "checking",
    }));
    const answers = new Map<number, PstreamVerifyState>();
    try {
      const verified = await extensionVerify({
        extensionId: selection.extensionId,
        tmdbId: selection.tmdbId,
        type: selection.type,
        season: selection.season,
        episode: selection.episode,
        imdbId: pstreamImdbId,
      });
      for (const row of verified.results) {
        answers.set(row.index, verifyRowState(row));
      }
    } catch {
      // No answer is not proof of death. The caller still offers the row.
    }
    return resolved.map((row) => {
      const state = answers.get(row.streamIndex);
      return state
        ? { ...row, verifyState: state }
        : { ...row, verifyState: "unknown" };
    });
  }

  /**
   * One play failed before a frame. Try the next live file from the same
   * package, then the next package that answers. Every attempt is keyed, so a
   * dead source cannot loop. When nothing is left, the caller shows the real
   * error instead of a dead end.
   */
  async function tryPstreamFallback(position: number | null): Promise<boolean> {
    const selection = pstreamSelection;
    if (!selection || pstreamFallbackBusy) return false;
    if (pstreamFallbackTried.size >= 6) return false;
    pstreamFallbackBusy = true;
    const current =
      pstreamPlanIndex >= 0 ? pstreamPlanIndex : selection.streamIndex;
    const currentKey = `${selection.extensionId}:${current}`;
    pstreamFallbackTried.add(currentKey);
    try {
      const rows = await pstreamMenuRowsFor(selection).catch(
        () => [] as PstreamMenuRow[],
      );
      if (rows.length > 0) {
        const ordered = orderSourceRows(
          rows.filter((row) => row.verifyState !== "dead"),
          app.defaultQuality,
        );
        const next = ordered.find(
          (row) =>
            !pstreamFallbackTried.has(
              `${selection.extensionId}:${row.streamIndex}`,
            ),
        );
        if (next) {
          pstreamFallbackTried.add(
            `${selection.extensionId}:${next.streamIndex}`,
          );
          pstreamRows = orderSourceRows(rows, app.defaultQuality);
          pstreamRowsStatus = "ready";
          pstreamUnavailable = rows.length - pstreamRows.length;
          pstreamSelection = { ...selection, streamIndex: next.streamIndex };
          pstreamEmbedIndex = null;
          sourceChoice = next.streamIndex;
          showChip(
            `That source did not start. Trying ${pstreamRowLabel(next)}.`,
            5000,
          );
          pstreamFallbackBusy = false;
          await loadPlan({
            startPositionSec: position,
            pstreamSelection,
          });
          return true;
        }
      }

      const fallback = await resolveResumeSources(
        {
          titleId: id,
          tmdbId: selection.tmdbId,
          type: selection.type,
          season: selection.season,
          episode: selection.episode,
          imdbId: pstreamImdbId,
        },
        { limit: 8, anime: animeTitleFor(id) },
      );
      const option = fallback.options.find(
        (candidate) =>
          candidate.pstream !== undefined &&
          candidate.pstream !== null &&
          !pstreamFallbackTried.has(
            `${candidate.pstream.extensionId}:${candidate.pstream.streamIndex}`,
          ),
      );
      if (!option?.pstream) return false;
      pstreamFallbackTried.add(
        `${option.pstream.extensionId}:${option.pstream.streamIndex}`,
      );
      pstreamSelection = { ...option.pstream, titleId: id };
      pstreamEmbedIndex = null;
      pstreamRows = [];
      pstreamRowsStatus = "idle";
      pstreamUnavailable = 0;
      sourceChoice = null;
      showChip(`That source did not start. Trying ${option.label}.`, 5000);
      pstreamFallbackBusy = false;
      await loadPlan({
        startPositionSec: position,
        pstreamSelection,
      });
      return true;
    } finally {
      pstreamFallbackBusy = false;
    }
  }

  async function loadPstreamRows(): Promise<void> {
    const selection = pstreamSelection;
    if (!selection) {
      pstreamRows = [];
      pstreamUnavailable = 0;
      pstreamRowsStatus = "ready";
      return;
    }
    const generation = ++pstreamRowsGeneration;
    pstreamRowsStatus = "loading";
    pstreamUnavailable = 0;
    try {
      const result = await extensionRunPstream(selection.extensionId, {
        tmdbId: selection.tmdbId,
        type: selection.type,
        season: selection.season,
        episode: selection.episode,
        imdbId: pstreamImdbId,
      });
      if (cancelled || generation !== pstreamRowsGeneration) return;
      const resolved: PstreamMenuRow[] = result.pstreams.map((stream, index) => ({
        streamIndex: index,
        extensionId: selection.extensionId,
        qualityLabel: stream.sourceLabel?.trim() || undefined,
        kind: stream.kind,
        needsProxy: stream.needsProxy,
        captionCount: stream.captions.length,
        verifyState: "checking",
      }));
      pstreamRows = resolved;
      pstreamRowsStatus = "verifying";
      try {
        const verified = await extensionVerify({
          extensionId: selection.extensionId,
          tmdbId: selection.tmdbId,
          type: selection.type,
          season: selection.season,
          episode: selection.episode,
          imdbId: pstreamImdbId,
        });
        if (cancelled || generation !== pstreamRowsGeneration) return;
        const answers = new Map(
          verified.results.map((row) => [row.index, row]),
        );
        const settled = resolved.map((row) => {
          const answer = answers.get(row.streamIndex);
          return {
            ...row,
            verifyState: answer ? verifyRowState(answer) : "unknown",
            decoder: answer?.decoder,
            format: answer?.format,
          };
        });
        pstreamRows = orderSourceRows(
          settled.filter((row) => row.verifyState !== "dead"),
          app.defaultQuality,
        );
        pstreamUnavailable = resolved.length - pstreamRows.length;
      } catch {
        if (cancelled || generation !== pstreamRowsGeneration) return;
        // No answer is not proof of death. Keep the rows playable as unknown.
        pstreamRows = orderSourceRows(
          resolved.map((row) => ({ ...row, verifyState: "unknown" })),
          app.defaultQuality,
        );
        pstreamUnavailable = 0;
      }
      pstreamRowsStatus = "ready";
      if (hlsInstance) applyHlsQualityPreference(hlsInstance);
    } catch {
      if (cancelled || generation !== pstreamRowsGeneration) return;
      pstreamRows = [];
      pstreamUnavailable = 0;
      pstreamRowsStatus = "error";
    }
  }

  /**
   * A Jellyfin transcode is one live server session per quality. Probe the new
   * playlist first so a refused switch never stops the stream still playing.
   * Only a playlist that answers gets to replace the active session.
   */
  async function switchJellyfinTranscodeVariant(
    id: string,
    target: PlaybackVariant,
    sessionId: string,
  ): Promise<void> {
    if (switchChain || switchBusy) {
      showChip("Hold on. The new option is still opening.");
      wake();
      return;
    }
    const previous = plan;
    if (!previous || !videoEl) return;
    const previousSession = planSessionId(previous);
    const position = videoEl.currentTime;
    const wasPlaying = !videoEl.paused && !videoEl.ended;
    if (position > 0) void persist(false);
    const token = ++switchToken;
    switchBusy = true;
    try {
      showChip(`Switching to ${target.label}`, 20000, true);
      if (!(await probeHls(target.url)).ok) {
        if (cancelled || token !== switchToken) return;
        showSwitchFailure(SWITCH_TRANSCODE_PROBE);
        return;
      }
      if (cancelled || token !== switchToken) return;
      activeVariantId = id;
      duration = previous.durationSec;
      pendingResumeSec = position > 0.5 ? position : null;
      resumePlayPending = wasPlaying;
      autoPlayPending = false;
      ended = false;
      mediaError = "";
      buffering = true;
      destroyHls();
      // The active variant drives the HLS effect, which seeks on loadedmetadata
      // and restores play state before the old session is released.
      showChip(`Switched to ${target.label}`);
      if (previousSession && previousSession !== sessionId) {
        void stopTranscodeFor(previous, previousSession);
      }
      wake();
    } catch (caught) {
      if (cancelled || token !== switchToken) return;
      showSwitchFailure(caught);
    } finally {
      if (token === switchToken) switchBusy = false;
    }
  }

  async function switchNativeVariant(id: string): Promise<void> {
    const target = variants.find((variant) => variant.id === id);
    if (!target) return;
    const previousVariantId = activeVariantId;
    const previousVariant =
      variants.find((variant) => variant.id === previousVariantId) ??
      variants[0];
    const position = native.positionSec;
    const wasPlaying = !native.paused;
    if (position > 0) void persist(false);
    switchBusy = true;
    showChip(`Switching to ${target.label}`, 0, true);
    try {
      if (target.decoder === "native") {
        if (!target.nativeSessionId) throw new Error("no native session");
        const info = await native.open(target.nativeSessionId, position);
        activeVariantId = id;
        applyNativeInfo(info);
        if (!wasPlaying) await native.command({ action: "pause" });
      } else {
        await native.close();
        engine = "web";
        document.documentElement.classList.remove("native-mpv");
        activeVariantId = id;
        pendingResumeSec = position > 0.5 ? position : null;
        resumePlayPending = wasPlaying;
        autoPlayPending = false;
        await tick();
        videoEl?.load();
      }
      showChip(`Switched to ${target.label}`);
    } catch {
      activeVariantId = previousVariantId;
      if (previousVariant?.nativeSessionId) {
        try {
          const info = await native.open(previousVariant.nativeSessionId, position);
          applyNativeInfo(info);
        } catch {
          nativeError = { code: "init", status: null };
        }
      }
      showChip(
        `That option did not start. Still playing ${previousVariant?.label ?? "the current option"}.`,
        5000,
      );
    } finally {
      switchBusy = false;
    }
  }

  async function selectVariant(id: string): Promise<void> {
    const wasMenuOpen = qualityMenuOpen;
    qualityMenuOpen = false;
    if (wasMenuOpen) qualityButtonEl?.focus();
    if (!plan) {
      wake();
      return;
    }
    const target = variants.find((variant) => variant.id === id);
    if (!target) {
      wake();
      return;
    }
    // A manual pick is a choice, not a hint: a later plan keeps it.
    qualityChoice = id;
    if (nativeMode) {
      await switchNativeVariant(id);
      wake();
      return;
    }
    if (!videoEl) {
      wake();
      return;
    }
    if (id === activeVariantId) {
      wake();
      return;
    }
    if (plan.kind === "hls" && isJellyfinPlan(plan)) {
      const session = playbackVariantSessionId(target);
      if (session) {
        await switchJellyfinTranscodeVariant(id, target, session);
        return;
      }
    }

    const position = videoEl.currentTime;
    const wasPlaying = !videoEl.paused && !videoEl.ended;
    if (position > 0) void persist(false);

    mediaError = "";
    mediaErrorTitle = "Playback stopped";
    variantSwitchPending = true;
    ended = false;
    buffering = true;
    pendingResumeSec = position > 1 ? position : null;
    resumePlayPending = wasPlaying;
    autoPlayPending = false;
    activeVariantId = id;
    showChip(`Switched to ${target.label}`);
    wake();

    await tick();
    if (plan.kind !== "hls" && videoEl) videoEl.load();
  }

  function cycleQuality(): void {
    if (switchChain) {
      showChip("Hold on. The new option is still opening.");
      return;
    }
    if (!plan) return;
    if (isPstreamPlan) {
      if (!pstreamSelection) {
        app.announce(
          "This title opened without source details. Go back and press Play again.",
        );
        return;
      }
      if (
        pstreamRowsStatus === "loading" ||
        pstreamRowsStatus === "idle" ||
        pstreamRowsStatus === "verifying"
      ) {
        return;
      }
      if (pstreamRowsStatus === "error") {
        showChip("Source options could not load. Go back and press Play again.");
        return;
      }
      if (pstreamRows.length === 0) {
        app.announce(
          pstreamUnavailable > 0
            ? `${pstreamUnavailable} sources unavailable right now.`
            : "This package finds links only. Open the source link from the detail page.",
        );
        return;
      }
      if (pstreamRows.length === 1) {
        showChip(sourceQualityHint(pstreamRows) || "This source has one option.");
        return;
      }
      if (pstreamActiveRow === null && preferredPstreamRow) {
        // Nothing file-backed is playing (an embed). Start at the saved
        // quality preference, or the last row the viewer picked by hand.
        void switchPstreamRow(preferredPstreamRow);
        return;
      }
      const index =
        pstreamActiveRow === null
          ? -1
          : pstreamRows.findIndex(
              (row) => row.streamIndex === pstreamActiveRow.streamIndex,
            );
      const next = pstreamRows[(index + 1) % pstreamRows.length];
      if (next) void switchPstreamRow(next);
      return;
    }
    if (qualityMenuMode === "info") {
      showChip("This source has one quality.");
      app.announce("This source has one quality.");
      return;
    }
    if (variants.length === 0) {
      app.announce("No quality options for this source.");
      return;
    }
    if (variants.length === 1) {
      showChip("This source has one quality.");
      return;
    }
    const index = variants.findIndex(
      (variant) => variant.id === activeVariantId,
    );
    const next = variants[(index + 1) % variants.length];
    if (next) void selectVariant(next.id);
  }

  function planWithTimeout<T>(promise: Promise<T>, ms: number): Promise<T> {
    return new Promise<T>((resolve, reject) => {
      const timer = window.setTimeout(
        () => reject(SWITCH_PLAN_TIMEOUT),
        ms,
      );
      promise.then(
        (value) => {
          window.clearTimeout(timer);
          resolve(value);
        },
        (error) => {
          window.clearTimeout(timer);
          reject(error);
        },
      );
    });
  }

  function finishSwitch(): void {
    if (switchBufferTimer !== null) {
      window.clearTimeout(switchBufferTimer);
      switchBufferTimer = null;
    }
    if (switchFrameTimer !== null) {
      window.clearTimeout(switchFrameTimer);
      switchFrameTimer = null;
    }
    switchContext = null;
    switchBusy = false;
    switchChain = false;
    switchSetup = false;
    switchBufferVisible = false;
    switchFrameSeen = false;
  }

  function switchAnnouncement(reason: unknown): string {
    if (
      reason === SWITCH_PLAN_TIMEOUT ||
      reason === SWITCH_FIRST_FRAME_TIMEOUT ||
      apiErrorCode(reason) === "EXT_TIMEOUT"
    ) {
      return "That option timed out. Still playing current option.";
    }
    if (reason === SWITCH_TRANSCODE_PROBE) {
      return "That quality did not start. Still playing current option.";
    }
    if (isOfflineError(reason)) {
      return "You are offline. Still playing current option.";
    }
    const code = apiErrorCode(reason);
    if (
      code === "EXT_DENIED" ||
      code === "EXT_DISABLED" ||
      code === "EXT_UNTRUSTED" ||
      code === "EXT_CONSENT_REQUIRED"
    ) {
      return "That option was refused. Still playing current option.";
    }
    if (code === "EXT_INVALID") {
      const message = describeApiError(reason);
      if (/stream index/i.test(message)) {
        return "That option is no longer listed. Still playing current option. Reopen the title to refresh the list.";
      }
      if (/playable file/i.test(message)) {
        return "That source has no playable file. Still playing current option.";
      }
      return "That option has no playable file. Still playing current option.";
    }
    return "";
  }

  function showSwitchFailure(reason: unknown): void {
    showChip(
      `That option did not start. Still playing ${pstreamCurrentLabel}.`,
      5000,
    );
    const typed = switchAnnouncement(reason);
    if (typed) app.announce(typed);
    qualityButtonEl?.focus();
    wake();
  }

  async function failSwitch(
    context: SwitchContext,
    reason: unknown,
  ): Promise<void> {
    if (context.token !== switchToken) return;
    switchToken += 1;
    const applied = context.applied;
    const previous = context.previousPlan;
    const previousVariantId = context.previousVariantId;
    const previousSubtitle = context.previousSubtitle;
    const previousEmbedIndex = context.previousEmbedIndex;
    const position = context.position;
    const wasPlaying = context.wasPlaying;
    finishSwitch();
    if (!applied) {
      buffering = false;
      if (context.previousEngine === "native") {
        // The old surface was paused, not closed.
        if (wasPlaying) {
          void native.command({ action: "play" }).catch(() => undefined);
        }
      } else if (wasPlaying) {
        resumePlayPending = true;
        void attemptPlay();
      }
      showSwitchFailure(reason);
      return;
    }
    plan = previous;
    activeVariantId = previousVariantId;
    pstreamEmbedIndex = previousEmbedIndex;
    duration = previous.durationSec;
    mediaError = "";
    ended = false;
    buffering = true;
    pendingResumeSec = position > 0.5 ? position : null;
    resumePlayPending = wasPlaying;
    autoPlayPending = false;
    clearSubtitleTracks();
    if (context.previousEngine === "native" && context.previousSessionId) {
      // Close whatever the failed option left open, then restore the old
      // opaque session at the captured position. Its Rust entry is kept for
      // 60 seconds after a close exactly for this path.
      await native.close();
      try {
        const info = await native.open(
          context.previousSessionId,
          position > 0.5 ? position : null,
        );
        engine = "native";
        document.documentElement.classList.add("native-mpv");
        applyNativeInfo(info);
        if (!wasPlaying) await native.command({ action: "pause" });
      } catch {
        engine = "web";
        nativeError = { code: "init", status: null };
        document.documentElement.classList.remove("native-mpv");
      }
      showSwitchFailure(reason);
      return;
    }
    if (engine === "native") {
      await native.close();
      engine = "web";
      document.documentElement.classList.remove("native-mpv");
    }
    nativeError = null;
    await loadSubtitleTracks(previous.subtitles);
    await tick();
    if (previousSubtitle) applySubtitleSelection(previousSubtitle.id);
    if (previous.kind !== "hls" && videoEl) videoEl.load();
    showSwitchFailure(reason);
  }

  async function switchPstreamRow(row: PstreamMenuRow): Promise<void> {
    const selection = pstreamSelection;
    qualityMenuOpen = false;
    qualityButtonEl?.focus();
    if (!selection) {
      app.announce(
        "This title opened without source details. Go back and press Play again.",
      );
      wake();
      return;
    }
    if (!plan) {
      wake();
      return;
    }
    if (switchChain) {
      showChip("Hold on. The new option is still opening.");
      wake();
      return;
    }
    if (pstreamEmbedIndex === null && pstreamActiveRow?.streamIndex === row.streamIndex) {
      wake();
      return;
    }
    const clock = playbackClock();
    const position = clock.position;
    const wasPlaying = clock.playing && !clock.ended;
    if (position > 1) void persist(false);
    sourceChoice = row.streamIndex;
    const total = duration > 0 ? duration : (plan.durationSec ?? 0);
    const startPosition =
      total > 0 && position >= total - 5
        ? Math.max(0, position - 10)
        : position;
    const context: SwitchContext = {
      token: ++switchToken,
      row,
      position,
      wasPlaying,
      previousPlan: plan,
      previousVariantId: activeVariantId,
      previousEngine: engine,
      previousSessionId: engine === "native" ? native.sessionId : null,
      previousSubtitle: selectedSubtitleTrack(),
      previousEmbedIndex: pstreamEmbedIndex,
      applied: false,
    };
    switchContext = context;
    switchBusy = true;
    switchChain = true;
    switchFrameSeen = false;
    switchBufferVisible = false;
    buffering = true;
    if (engine === "native") {
      void native.command({ action: "pause" }).catch(() => undefined);
    } else {
      videoEl?.pause();
    }
    mediaError = "";
    ended = false;
    showChip(`Switching to ${pstreamRowLabel(row)}.`, 0, true);
    if (switchBufferTimer !== null) window.clearTimeout(switchBufferTimer);
    switchBufferTimer = window.setTimeout(() => {
      switchBufferTimer = null;
      if (switchChain) switchBufferVisible = true;
    }, 800);
    wake();
    try {
      const fetched = await planWithTimeout(
        extensionPlan({
          extensionId: selection.extensionId,
          tmdbId: selection.tmdbId,
          type: selection.type,
          season: selection.season,
          episode: selection.episode,
          streamIndex: row.streamIndex,
          // A file row plans from the resolve's file list. The embed index that
          // opened this playback belongs to the link path and does not apply.
          embedIndex: null,
          startPositionSec: Math.round(startPosition),
        }),
        15000,
      );
      if (cancelled || context.token !== switchToken) return;
      context.applied = true;
      switchBusy = false;
      switchSetup = true;
      plan = fetched;
      applyInitialVariant(fetched);
      duration = fetched.durationSec;
      pstreamEmbedIndex = null;
      mediaError = "";
      ended = false;
      buffering = true;
      pendingResumeSec = startPosition > 0.5 ? startPosition : null;
      resumePlayPending = wasPlaying;
      autoPlayPending = false;
      const routeVariant =
        fetched.variants.find((entry) => entry.id === activeVariantId) ??
        fetched.variants[0];
      if (routeVariant?.decoder === "native") {
        clearSubtitleTracks();
        await openNative(fetched);
        if (cancelled || context.token !== switchToken) return;
        if (nativeError) {
          await failSwitch(context, SWITCH_FIRST_FRAME_TIMEOUT);
          return;
        }
        switchFrameSeen = true;
        switchSetup = false;
        showChip(`Switched to ${pstreamRowLabel(row)}.`, 3000);
        finishSwitch();
        return;
      }
      if (context.previousEngine === "native") {
        await native.close();
        engine = "web";
        nativeError = null;
        document.documentElement.classList.remove("native-mpv");
      }
      const previousSubtitle = context.previousSubtitle;
      const selectedBefore = subtitleId;
      const kept = keepSubtitleTracksAcrossPlan(
        fetched.subtitles,
        subtitleTracks,
        subtitleUrls,
        selectedBefore,
      );
      if (!kept) {
        clearSubtitleTracks();
        await loadSubtitleTracks(fetched.subtitles);
      }
      if (cancelled || context.token !== switchToken) return;
      await tick();
      if (!kept) {
        if (previousSubtitle) {
          const carried = !previousSubtitle.burnIn
            ? subtitleTracks.find(
                (track) =>
                  !track.burnIn && track.language === previousSubtitle.language,
              )
            : undefined;
          if (carried) {
            subtitleChoice = carried.language || null;
            applySubtitleSelection(carried.id);
          } else {
            applyPreferredSubtitle();
            if (subtitleId === "off") {
              app.announce("Subtitles are not on this option.");
            }
          }
        } else {
          applyPreferredSubtitle();
        }
      }
      showChip(`Switched to ${pstreamRowLabel(row)}.`, 3000);
      switchSetup = false;
      if (switchFrameSeen) {
        finishSwitch();
        return;
      }
      if (switchFrameTimer !== null) window.clearTimeout(switchFrameTimer);
      switchFrameTimer = window.setTimeout(() => {
        switchFrameTimer = null;
        if (!switchChain || context !== switchContext) return;
        if (wasPlaying && !switchFrameSeen) {
          void failSwitch(context, SWITCH_FIRST_FRAME_TIMEOUT);
          return;
        }
        finishSwitch();
      }, 5000);
    } catch (caught) {
      if (cancelled || context.token !== switchToken) return;
      void failSwitch(context, caught);
    }
  }

  async function applyResume(fetched: PlaybackPlan): Promise<void> {
    if (fetched.serverId || (fetched.itemId && !fetched.serverId && fetched.sourceName)) {
      const positionSec = fetched.resumePositionSec ?? 0;
      const expected = fetched.durationSec;
      if (
        positionSec < 5 ||
        (expected > 0 && positionSec >= expected * 0.95)
      ) {
        return;
      }
      pendingResumeSec = positionSec;
      resumeNote = `Resumed from ${formatTime(positionSec)}`;
      if (resumeTimer !== null) window.clearTimeout(resumeTimer);
      resumeTimer = window.setTimeout(() => {
        resumeNote = "";
        resumeTimer = null;
      }, 5000);
      return;
    }

    const local = readPlaybackProgress(fetched.titleId);
    let positionSec: number | null = null;
    let completed = false;

    if (local) {
      positionSec = local.positionSec;
      completed = local.completed;
    } else if (!app.demo && !isBuiltinPlayableTitle(fetched.titleId)) {
      // Live titles resume from playback_state through the title payload.
      try {
        const detail = await titleDetail({ id: fetched.titleId });
        const summary = detail.progress ?? detail.library?.progress ?? null;
        if (summary && summary.durationSec > 0) {
          positionSec = summary.positionSec;
          completed = summary.percent >= 90;
        }
      } catch {
        // A missing resume point never blocks playback.
      }
    }

    if (positionSec === null || positionSec < 5 || completed) return;
    const expected = local?.durationSec ?? fetched.durationSec;
    if (expected > 0 && positionSec >= expected * 0.95) return;
    pendingResumeSec = positionSec;
    resumeNote = `Resumed from ${formatTime(positionSec)}`;
    if (resumeTimer !== null) window.clearTimeout(resumeTimer);
    resumeTimer = window.setTimeout(() => {
      resumeNote = "";
      resumeTimer = null;
    }, 5000);
  }

  interface PlaybackClock {
    position: number;
    total: number;
    playing: boolean;
    ended: boolean;
  }

  /** One clock for both engines, so progress writes do not care which plays. */
  function playbackClock(): PlaybackClock {
    if (engine === "native") {
      return {
        position: native.positionSec,
        total: native.durationSec || plan?.durationSec || 0,
        playing: !native.paused && !native.ended,
        ended: native.ended,
      };
    }
    const total =
      plan?.kind === "hls" && (plan?.durationSec ?? 0) > 0
        ? (plan?.durationSec ?? 0)
        : Number.isFinite(videoEl?.duration) && (videoEl?.duration ?? 0) > 0
          ? (videoEl?.duration ?? 0)
          : (plan?.durationSec ?? 0);
    return {
      // After a native error the engine is web but the last native position
      // is in `current`, so the position is not lost.
      position: videoEl?.currentTime ?? current,
      total,
      playing: !(videoEl?.paused ?? true),
      ended,
    };
  }

  function mirrorNativeSubtitles(info: NativeSessionInfo): void {
    subtitleTracks = info.subtitles.map((track) => ({
      id: track.id,
      language: track.language,
      label: track.label,
      url: "",
      burnIn: false,
    }));
    subtitleStatus = info.subtitles.length > 0 ? "ready" : "idle";
    subtitleId = info.defaultSubtitleId ?? "off";
    subtitleUrls = [];
  }

  function applyNativeInfo(info: NativeSessionInfo): void {
    current = info.positionSec;
    duration = info.durationSec || plan?.durationSec || 0;
    playing = !info.paused;
    buffering = false;
    ended = false;
    nativeEndedHandled = false;
    nativeWasPlaying = !info.paused;
    mirrorNativeSubtitles(info);
    void applyNativeLanguageDefaults();
  }

  /**
   * English first for audio and subtitles, then Spanish, then Off, unless the
   * user picked something. The same rule runs for the web and native engines.
   */
  async function applyNativeLanguageDefaults(): Promise<void> {
    if (engine !== "native" || !native.sessionId) return;
    const subtitleTarget = preferredSubtitleId(
      subtitleTracks,
      subtitleChoice,
      lastTextSubtitleId,
    );
    if (subtitleTarget !== (native.defaultSubtitleId ?? "off")) {
      try {
        await native.command({
          action: "setSubtitle",
          trackId: subtitleTarget === "off" ? null : subtitleTarget,
        });
        subtitleId = subtitleTarget;
      } catch {
        // The next tracks event shows what mpv kept.
      }
    }
    const audioIndex = preferredAudioIndex(native.audio, audioChoice);
    const audioTarget = audioIndex === null ? null : native.audio[audioIndex]?.id;
    if (audioTarget && audioTarget !== native.defaultAudioId) {
      try {
        await native.command({ action: "setAudio", trackId: audioTarget });
      } catch {
        // Same: the menu follows the next tracks event.
      }
    }
  }

  async function openNative(fetched: PlaybackPlan): Promise<void> {
    const variant =
      fetched.variants.find((entry) => entry.id === activeVariantId) ??
      fetched.variants[0];
    const sessionId = variant?.nativeSessionId;
    if (!variant || !sessionId) {
      nativeError = { code: "init", status: null, unavailable: true };
      status = "ready";
      return;
    }
    loadingLabel = "Opening the native player.";
    nativeFallbackUsed = false;
    nativeError = null;
    native.onError = (error) => void handleNativeError(error);
    const start = pendingResumeSec;
    pendingResumeSec = null;
    try {
      const info = await native.open(sessionId, start);
      if (cancelled) {
        await native.close();
        return;
      }
      engine = "native";
      document.documentElement.classList.add("native-mpv");
      applyNativeInfo(info);
      status = "ready";
      hasStarted = true;
      serverStopped = false;
      await tick();
      void reportPlaying();
      wake();
    } catch (caught) {
      await handleNativeOpenFailure(caught, start);
    }
  }

  async function handleNativeOpenFailure(
    caught: unknown,
    startPosition: number | null,
  ): Promise<void> {
    const code = apiErrorCode(caught) ?? "";
    const position = startPosition ?? native.positionSec;
    if (canUseServerFallback && !nativeFallbackUsed) {
      nativeFallbackUsed = true;
      await native.close();
      engine = "web";
      document.documentElement.classList.remove("native-mpv");
      showChip(
        `Switching to the ${isJellyfinPlan(plan) ? "Jellyfin" : "Plex"} stream.`,
        0,
        true,
      );
      await loadPlan({ startPositionSec: position, forceTranscode: true });
      return;
    }
    nativeError = {
      code:
        code === "NATIVE_UNAVAILABLE" || code === "NATIVE_LOAD_FAILED"
          ? "init"
          : "network",
      status: null,
      unavailable: code === "NATIVE_UNAVAILABLE",
    };
    status = "ready";
    await focusNativeError();
  }

  async function handleNativeError(error: NativeErrorEvent): Promise<void> {
    if (!nativeMode || native.sessionId !== error.sessionId) return;
    const position = native.positionSec;
    await persist(false);
    if (canUseServerFallback && !nativeFallbackUsed) {
      nativeFallbackUsed = true;
      await native.close();
      engine = "web";
      document.documentElement.classList.remove("native-mpv");
      showChip(
        `Switching to the ${isJellyfinPlan(plan) ? "Jellyfin" : "Plex"} stream.`,
        0,
        true,
      );
      await loadPlan({ startPositionSec: position, forceTranscode: true });
      return;
    }
    await native.close();
    engine = "web";
    document.documentElement.classList.remove("native-mpv");
    nativeError = { code: error.code, status: error.status };
    await focusNativeError();
  }

  async function focusNativeError(): Promise<void> {
    await tick();
    nativeErrorEl?.focus();
  }

  async function retryNative(): Promise<void> {
    nativeError = null;
    if (!plan) return;
    if (
      (plan.variants.find((entry) => entry.id === activeVariantId) ??
        plan.variants[0])?.decoder === "native"
    ) {
      await openNative(plan);
    } else {
      await loadPlan();
    }
  }

  async function playWebFallback(): Promise<void> {
    nativeError = null;
    const position = current;
    if (!canUseServerFallback) {
      goBack();
      return;
    }
    await loadPlan({ startPositionSec: position, forceTranscode: true });
  }

  async function openQualityFromError(): Promise<void> {
    nativeError = null;
    if (qualityMenuOpen) {
      await tick();
      focusMenuSelection(qualityMenuEl);
      return;
    }
    await toggleQualityMenu();
  }

  async function toggleAudioMenu(): Promise<void> {
    if (audioMenuOpen) {
      audioMenuOpen = false;
      audioButtonEl?.focus();
      wake();
      return;
    }
    qualityMenuOpen = false;
    subtitleMenuOpen = false;
    audioMenuOpen = true;
    wake();
    await tick();
    focusMenuSelection(audioMenuEl);
  }

  async function setAudio(id: string): Promise<void> {
    const wasOpen = audioMenuOpen;
    audioMenuOpen = false;
    if (wasOpen) audioButtonEl?.focus();
    const index = native.audio.findIndex((track) => track.id === id);
    const track = index >= 0 ? native.audio[index] : undefined;
    const label = track ? (nativeAudioLabels[index] ?? track.label) : id;
    try {
      await native.command({ action: "setAudio", trackId: id });
      audioChoice = track?.language ?? null;
      native.defaultAudioId = id;
      app.announce(`Audio: ${label}.`);
    } catch {
      app.announce("That track is no longer in this stream.");
    }
    wake();
  }

  function parsePstreamItemId(itemId: string): {
    tmdbId: number;
    type: "movie" | "series";
    season: number | null;
    episode: number | null;
    streamIndex: number;
  } | null {
    const parts = itemId.split(":");
    if (parts.length !== 6 || parts[0] !== "pstream") return null;
    const tmdbId = Number.parseInt(parts[1] ?? "", 10);
    const type = parts[2];
    if (!Number.isFinite(tmdbId) || tmdbId <= 0) return null;
    if (type !== "movie" && type !== "series") return null;
    const season = Number.parseInt(parts[3] ?? "", 10);
    const episode = Number.parseInt(parts[4] ?? "", 10);
    const streamIndex = Number.parseInt(parts[5] ?? "", 10);
    if (!Number.isFinite(season) || !Number.isFinite(episode)) return null;
    if (!Number.isFinite(streamIndex) || streamIndex < 0) return null;
    return {
      tmdbId,
      type,
      season: type === "series" ? season : null,
      episode: type === "series" ? episode : null,
      streamIndex,
    };
  }

  async function persist(
    completed = false,
    event: "progress" | "stopped" = "progress",
  ): Promise<void> {
    if (!plan) return;
    const clock = playbackClock();
    const total = clock.total;
    if (total <= 0) return;
    const position = Math.min(Math.max(0, clock.position), total);
    if (position < 1 && !completed) return;

    if (isMediaServerPlan && plan.serverId && plan.itemId) {
      if (event === "stopped" && serverStopped) return;
      if (event === "stopped") serverStopped = true;
      app.recordPlayerProgress(plan.titleId, position, total);
      lastSaved = position;
      try {
        await mediaProgressSet({
          serverId: plan.serverId,
          itemId: plan.itemId,
          playSessionId: activeSessionId,
          event,
          positionSec: Math.round(position),
          durationSec: Math.round(total),
          paused: event === "progress" && !clock.playing,
          played: completed || position / total >= 0.9,
          mediaSourceId: plan.mediaSourceId ?? (activeVariantId || null),
        });
      } catch (error) {
        if (event === "stopped") {
          app.announce(
            `Could not report playback to the media server. ${describeApiError(error)}`,
          );
        }
      }
      return;
    }

    if (isStremioPlan && plan.itemId && plan.sourceName) {
      if (event === "stopped" && serverStopped) return;
      if (event === "stopped") serverStopped = true;
      app.recordPlayerProgress(plan.titleId, position, total);
      lastSaved = position;
      try {
        await stremioAddonProgressSet({
          titleId: plan.titleId,
          videoId: plan.itemId,
          addonId: plan.sourceName,
          event,
          positionSec: Math.round(position),
          durationSec: Math.round(total),
          paused: event === "progress" && !clock.playing,
        });
      } catch (error) {
        if (event === "stopped") {
          app.announce(`Could not save addon progress. ${describeApiError(error)}`);
        }
      }
      return;
    }

    if (isPstreamPlan && plan.itemId && plan.sourceName) {
      const parsed = parsePstreamItemId(plan.itemId);
      if (parsed) {
        if (event === "stopped" && serverStopped) return;
        if (event === "stopped") serverStopped = true;
        app.recordPlayerProgress(plan.titleId, position, total);
        lastSaved = position;
        try {
          await extensionProgressSet({
            extensionId: plan.sourceName,
            tmdbId: parsed.tmdbId,
            type: parsed.type,
            season: parsed.season,
            episode: parsed.episode,
            event,
            positionSec: Math.round(position),
            durationSec: Math.round(total),
            paused: event === "progress" && !clock.playing,
          });
        } catch (error) {
          if (event === "stopped") {
            app.announce(`Could not save extension progress. ${describeApiError(error)}`);
          }
        }
        return;
      }
    }

    const local = app.demo || isBuiltinPlayableTitle(plan.titleId);
    if (local) {
      savePlaybackProgress({
        titleId: plan.titleId,
        positionSec: position,
        durationSec: total,
        completed: completed || position / total >= 0.9,
        updatedAt: Math.floor(Date.now() / 1000),
      });
    }
    app.recordPlayerProgress(plan.titleId, position, total);
    lastSaved = position;

    if (!local) {
      try {
        await progressSet({
          titleId: plan.titleId,
          positionSec: Math.round(position),
          durationSec: Math.round(total),
          completed: completed || position / total >= 0.9,
        });
      } catch (error) {
        app.announce(`Could not save progress. ${describeApiError(error)}`);
      }
    }
  }

  async function reportPlaying(): Promise<void> {
    if (!plan) return;
    const clock = playbackClock();
    if (isMediaServerPlan && plan.serverId && plan.itemId) {
      const total = clock.total;
      try {
        await mediaProgressSet({
          serverId: plan.serverId,
          itemId: plan.itemId,
          playSessionId: activeSessionId,
          event: "playing",
          positionSec: Math.round(clock.position),
          durationSec: Math.round(total),
          paused: false,
          mediaSourceId: plan.mediaSourceId ?? (activeVariantId || null),
        });
      } catch {
        // A missed start report is retried by the 10 second progress cadence.
      }
      return;
    }
    if (isStremioPlan && plan.itemId && plan.sourceName) {
      const total = clock.total;
      try {
        await stremioAddonProgressSet({
          titleId: plan.titleId,
          videoId: plan.itemId,
          addonId: plan.sourceName,
          event: "playing",
          positionSec: Math.round(clock.position),
          durationSec: Math.round(total),
          paused: false,
        });
      } catch {
        // A missed start report is retried by the 10 second progress cadence.
      }
      return;
    }
    if (isPstreamPlan && plan.itemId && plan.sourceName) {
      const parsed = parsePstreamItemId(plan.itemId);
      if (parsed) {
        const total = clock.total;
        try {
          await extensionProgressSet({
            extensionId: plan.sourceName,
            tmdbId: parsed.tmdbId,
            type: parsed.type,
            season: parsed.season,
            episode: parsed.episode,
            event: "playing",
            positionSec: Math.round(clock.position),
            durationSec: Math.round(total),
            paused: false,
          });
        } catch {
          // A missed start report is retried by the 10 second progress cadence.
        }
        return;
      }
    }
  }

  async function openInMediaServer(): Promise<void> {
    const jellyfin = parseJellyfinItemId(id);
    const plex = parsePlexItemId(id);
    const parsed = jellyfin ?? plex;
    if (parsed) {
      try {
        await mediaPlaybackOpen(parsed.serverId, parsed.itemId);
      } catch (error) {
        app.announce(describeApiError(error));
      }
      return;
    }
    if (planExternalUrl) {
      window.open(planExternalUrl, "_blank", "noopener,noreferrer");
    }
  }

  async function attemptPlay(): Promise<void> {
    if (!videoEl) return;
    try {
      await videoEl.play();
    } catch {
      playing = false;
      showControls();
    }
  }

  async function togglePlay(): Promise<void> {
    if (nativeMode) {
      if (native.ended) {
        native.ended = false;
        native.positionSec = 0;
        current = 0;
        void native.command({ action: "seek", positionSec: 0 }).catch(() => undefined);
      }
      const shouldPause = !native.paused;
      native.paused = shouldPause;
      void native
        .command(shouldPause ? { action: "pause" } : { action: "play" })
        .catch(() => {
          native.paused = !shouldPause;
        });
      wake();
      return;
    }
    if (!videoEl) return;
    if (ended) {
      // The native session closed when the stream ended, so an HLS replay
      // goes through the plan again instead of the dead playlist.
      if (plan?.kind === "hls") {
        replay();
        return;
      }
      ended = false;
      videoEl.currentTime = 0;
      current = 0;
    }
    if (videoEl.paused) {
      await attemptPlay();
    } else {
      videoEl.pause();
    }
    wake();
  }

  function onVideoClick(): void {
    // A click that closes a menu belongs to the menu, not the transport.
    if (suppressSurfaceClick) return;
    if (status !== "ready" || mediaError || ended || switchChain) return;
    void togglePlay();
  }

  function replay(): void {
    if (nativeMode) {
      ended = false;
      native.ended = false;
      void native.command({ action: "seek", positionSec: 0 }).catch(() => undefined);
      void native.command({ action: "play" }).catch(() => undefined);
      wake();
      return;
    }
    if (!videoEl) return;
    ended = false;
    mediaError = "";
    if (plan?.kind === "hls") {
      const selected = subtitleTracks.find((track) => track.id === subtitleId);
      const streamId = selected?.burnIn ? burnInStreamId(selected) : null;
      transcodeStopSent = false;
      pendingResumeSec = null;
      current = 0;
      autoPlayPending = true;
      void loadPlan({
        startPositionSec: 0,
        burnInStreamId: streamId,
        subtitleId: selected ? subtitleId : "off",
      });
      return;
    }
    videoEl.currentTime = 0;
    current = 0;
    void attemptPlay();
  }

  function seekBy(delta: number): void {
    if (switchChain) {
      showChip("Hold on. The new option is still opening.");
      return;
    }
    if (nativeMode) {
      const total = native.durationSec || plan?.durationSec || 0;
      if (total <= 0) return;
      const next = Math.min(
        Math.max(0, native.positionSec + delta),
        Math.max(0, total - 0.25),
      );
      native.positionSec = next;
      current = next;
      lastSaved = next;
      if (next < total - 0.5) ended = false;
      void native.command({ action: "seek", positionSec: next }).catch(() => undefined);
      wake();
      return;
    }
    if (!videoEl) return;
    const total =
      Number.isFinite(videoEl.duration) && videoEl.duration > 0
        ? videoEl.duration
        : (plan?.durationSec ?? 0);
    if (total <= 0) return;
    const next = Math.min(
      Math.max(0, videoEl.currentTime + delta),
      Math.max(0, total - 0.25),
    );
    videoEl.currentTime = next;
    current = next;
    if (next < total - 0.5) ended = false;
    wake();
  }

  function onScrub(event: Event): void {
    const input = event.currentTarget;
    if (!(input instanceof HTMLInputElement)) return;
    if (switchChain) {
      showChip("Hold on. The new option is still opening.");
      return;
    }
    const next = Number(input.value);
    if (!Number.isFinite(next)) return;
    if (nativeMode) {
      native.positionSec = next;
      current = next;
      lastSaved = next;
      if (next < totalTime - 0.5) ended = false;
      void native.command({ action: "seek", positionSec: next }).catch(() => undefined);
      return;
    }
    if (!videoEl) return;
    videoEl.currentTime = next;
    current = next;
    if (next < totalTime - 0.5) ended = false;
  }

  function onVolumeInput(event: Event): void {
    const input = event.currentTarget;
    if (!(input instanceof HTMLInputElement)) return;
    if (nativeMode) {
      const next = Math.min(1, Math.max(0, Number(input.value)));
      volume = next;
      muted = next === 0;
      storeVolume();
      void native.command({ action: "setVolume", volume: next }).catch(() => undefined);
      return;
    }
    if (!videoEl) return;
    const next = Math.min(1, Math.max(0, Number(input.value)));
    videoEl.volume = next;
    videoEl.muted = next === 0;
    volume = next;
    muted = next === 0;
    storeVolume();
  }

  function toggleMute(): void {
    if (nativeMode) {
      const next = !(native.muted || native.volume === 0);
      void native.command({ action: "setMuted", muted: next }).catch(() => undefined);
      if (!next && native.volume === 0) {
        volume = 1;
        void native.command({ action: "setVolume", volume: 1 }).catch(() => undefined);
      }
      muted = next;
      wake();
      return;
    }
    if (!videoEl) return;
    if (videoEl.muted || videoEl.volume === 0) {
      videoEl.muted = false;
      if (videoEl.volume === 0) videoEl.volume = 1;
      volume = videoEl.volume;
      muted = false;
      storeVolume();
    } else {
      videoEl.muted = true;
      muted = true;
    }
    wake();
  }

  async function toggleFullscreen(): Promise<void> {
    if (!rootEl) return;
    try {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
      } else {
        await rootEl.requestFullscreen();
      }
    } catch {
      app.announce("Fullscreen is not available in this window.");
    }
    wake();
  }

  async function togglePip(): Promise<void> {
    if (!videoEl || !pipSupported) return;
    try {
      if (document.pictureInPictureElement) {
        await document.exitPictureInPicture();
      } else {
        await videoEl.requestPictureInPicture();
      }
    } catch {
      app.announce("Picture in picture is not available for this video.");
    }
    wake();
  }

  function clearSubtitleTracks(): void {
    subtitleGeneration += 1;
    for (const url of subtitleUrls) URL.revokeObjectURL(url);
    subtitleUrls = [];
    subtitleTracks = [];
    subtitleStatus = "idle";
    subtitleId = "off";
  }

  function revokeSubtitleUrls(items: PlaybackSubtitle[]): void {
    for (const item of items) {
      if (item.url) URL.revokeObjectURL(item.url);
    }
  }

  async function fetchSubtitleTrack(
    subtitle: PlaybackSubtitle,
    generation: number,
  ): Promise<PlaybackSubtitle | null> {
    if (generation !== subtitleGeneration) return null;
    if (subtitle.burnIn) {
      // The server renders image subtitles into the transcode. There is no
      // URL to fetch and no <track> to attach.
      return subtitle;
    }
    if (!subtitle.url) return null;
    const response = await fetch(subtitle.url, {
      headers: { Accept: "text/vtt, */*" },
    });
    if (!response.ok) return null;
    // Jellyfin keeps ASS override blocks in its WebVTT cues. Sanitize the
    // display copy only; the caption body from the server is never changed.
    const text = sanitizeVtt(await response.text());
    if (generation !== subtitleGeneration) return null;
    const url = URL.createObjectURL(
      new Blob([text], { type: "text/vtt;charset=utf-8" }),
    );
    return { ...subtitle, url };
  }

  async function loadSubtitleTracks(
    subtitles: PlaybackSubtitle[],
  ): Promise<void> {
    clearSubtitleTracks();
    if (subtitles.length === 0) return;
    const generation = subtitleGeneration;
    subtitleStatus = "loading";
    const loaded: PlaybackSubtitle[] = [];
    // The loopback proxy serves eight requests at once. Fetch captions in
    // small batches so a source with many tracks does not make its own later
    // tracks fail with a busy proxy.
    const batchSize = 4;
    for (let start = 0; start < subtitles.length; start += batchSize) {
      if (generation !== subtitleGeneration) break;
      const batch = subtitles.slice(start, start + batchSize);
      const results = await Promise.allSettled(
        batch.map((subtitle) => fetchSubtitleTrack(subtitle, generation)),
      );
      for (const result of results) {
        if (result.status === "fulfilled" && result.value) {
          loaded.push(result.value);
        }
      }
    }
    if (generation !== subtitleGeneration) {
      revokeSubtitleUrls(loaded);
      return;
    }
    subtitleUrls = loaded
      .filter((item) => !item.burnIn && item.url)
      .map((item) => item.url);
    subtitleTracks = loaded;
    subtitleStatus = loaded.length > 0 ? "ready" : "failed";
  }

  function subtitleSignature(tracks: readonly PlaybackSubtitle[]): string {
    return tracks
      .filter((track) => !track.burnIn)
      .map(subtitleIdentity)
      .sort()
      .join("\n");
  }

  /**
   * A quality switch replays the plan from ids, so caption URLs change. The
   * tracks themselves are the same when language and label match. Keeping the
   * loaded blob tracks avoids the text track reset that used to drop a picked
   * subtitle whenever a quality was chosen.
   */
  function keepSubtitleTracksAcrossPlan(
    next: readonly PlaybackSubtitle[],
    previous: readonly PlaybackSubtitle[],
    previousUrls: readonly string[],
    selectedId: string,
  ): boolean {
    if (previous.length === 0 || next.length === 0) return false;
    if (subtitleSignature(previous) !== subtitleSignature(next)) return false;
    const carriedNextId = carrySubtitleId(previous, next, selectedId);
    const carriedNext =
      carriedNextId && carriedNextId !== "off"
        ? next.find((track) => track.id === carriedNextId)
        : undefined;
    const carriedPrevious =
      carriedNextId === "off"
        ? null
        : carriedNext
          ? previous.find(
              (track) => subtitleIdentity(track) === subtitleIdentity(carriedNext),
            )
          : undefined;
    const chosen = carriedNextId === "off" ? null : carriedPrevious;
    subtitleTracks = [...previous];
    subtitleUrls = [...previousUrls];
    subtitleStatus = "ready";
    subtitleChoice = chosen ? (chosen.language || null) : "off";
    applySubtitleSelection(chosen?.id ?? "off");
    return true;
  }

  function applySubtitleSelection(id: string): void {
    const exists =
      id === "off" || subtitleTracks.some((track) => track.id === id);
    subtitleId = exists ? id : "off";
    if (subtitleId !== "off") {
      const active = subtitleTracks.find((track) => track.id === subtitleId);
      if (active && !active.burnIn) lastTextSubtitleId = active.id;
    }
    if (!videoEl) return;
    const textTracks = subtitleTracks.filter((track) => !track.burnIn);
    const selected =
      subtitleId === "off"
        ? -1
        : textTracks.findIndex((item) => item.id === subtitleId);
    const tracks = captionTextTracks(videoEl);
    for (let index = 0; index < tracks.length; index += 1) {
      const track = tracks[index];
      if (!track) continue;
      track.mode = index === selected ? "showing" : "disabled";
    }
  }

  function applyPreferredSubtitle(): void {
    applySubtitleSelection(
      preferredSubtitleId(subtitleTracks, subtitleChoice, lastTextSubtitleId),
    );
  }

  function selectedSubtitleTrack(): PlaybackSubtitle | null {
    return subtitleTracks.find((track) => track.id === subtitleId) ?? null;
  }

  function burnInIsActive(): boolean {
    return Boolean(selectedSubtitleTrack()?.burnIn && plan?.kind === "hls");
  }

  function burnInStreamId(track: PlaybackSubtitle): string | null {
    const match = /^plex-(\d{1,10})$/.exec(track.id);
    return match?.[1] ?? null;
  }

  async function replanAtCurrentPosition(
    nextSubtitleId: string,
    streamId: string | null,
  ): Promise<boolean> {
    if (!plan) return false;
    const previous = plan;
    const position = videoEl?.currentTime ?? current;
    const wasPlaying =
      Boolean(videoEl && !videoEl.paused && !videoEl.ended) && !ended;
    if (videoEl && position > 0) void persist(false);
    if (previous.kind === "hls") {
      transcodeStopSent = true;
      await stopTranscodeFor(previous);
    }
    destroyHls();
    mediaError = "";
    ended = false;
    buffering = true;
    pendingResumeSec = position > 0.5 ? position : null;
    resumePlayPending = wasPlaying;
    autoPlayPending = false;
    await loadPlan({
      startPositionSec: position,
      burnInStreamId: streamId,
      subtitleId: nextSubtitleId,
    });
    return status === "ready";
  }

  async function setSubtitle(id: string): Promise<void> {
    if (subtitleStatus === "loading") return;
    const wasOpen = subtitleMenuOpen;
    subtitleMenuOpen = false;
    qualityMenuOpen = false;
    if (wasOpen) subtitleButtonEl?.focus();
    if (!plan) {
      wake();
      return;
    }
    if (nativeMode) {
      const track = subtitleTracks.find((entry) => entry.id === id) ?? null;
      try {
        await native.command({
          action: "setSubtitle",
          trackId: id === "off" ? null : id,
        });
        subtitleId = id;
        subtitleChoice = id === "off" ? "off" : (track?.language || null);
        if (track) lastTextSubtitleId = track.id;
        native.defaultSubtitleId = id === "off" ? null : id;
        app.announce(
          id === "off"
            ? "Subtitles off"
            : `Subtitles: ${track ? subtitleDisplayLabel(track) : id}.`,
        );
      } catch {
        app.announce("That track is no longer in this stream.");
      }
      wake();
      return;
    }
    const target = subtitleTracks.find((track) => track.id === id) ?? null;
    if (id === "off") {
      subtitleChoice = "off";
    } else if (target) {
      subtitleChoice = target.language || null;
    }
    if (id !== "off" && target?.burnIn) {
      const streamId = burnInStreamId(target);
      if (!streamId) {
        app.announce("That Plex subtitle track cannot be burned in.");
        wake();
        return;
      }
      if (plan.kind === "hls" && subtitleId === id) {
        applySubtitleSelection(id);
        wake();
        return;
      }
      const loaded = await replanAtCurrentPosition(id, streamId);
      if (loaded) {
        const message = `Subtitles: ${subtitleDisplayLabel(target)} Burn-in`;
        showChip(message);
        app.announce(message);
      }
      wake();
      return;
    }
    if (burnInIsActive()) {
      const label = target
        ? subtitleDisplayLabel(target)
        : (id === "off" ? "Off" : "");
      const loaded = await replanAtCurrentPosition(id, null);
      if (loaded) {
        const message = id === "off" ? "Subtitles off" : `Subtitles: ${label}`;
        showChip(message);
        app.announce(message);
      }
      wake();
      return;
    }
    applySubtitleSelection(id);
    if (id === "off") {
      app.announce("Subtitles off");
    } else if (target) {
      app.announce(`Subtitles: ${subtitleDisplayLabel(target)}`);
    }
    wake();
  }

  function toggleCaptionsByKeyboard(): void {
    if (nativeMode) {
      if (subtitleTracks.length === 0) {
        app.announce(subtitleHint);
        return;
      }
      const next =
        subtitleId === "off" ? (subtitleTracks[0]?.id ?? "off") : "off";
      if (next !== "off") void setSubtitle(next);
      else void setSubtitle("off");
      return;
    }
    const textTracks = subtitleTracks.filter((track) => !track.burnIn);
    if (subtitleStatus === "loading") {
      app.announce("Subtitles are loading.");
      return;
    }
    if (subtitleTracks.length === 0) {
      app.announce(subtitleHint);
      return;
    }
    if (textTracks.length === 0 || burnInIsActive()) {
      app.announce(
        "Subtitles need a transcode restart for this title. Use the Subtitles menu.",
      );
      return;
    }
    if (
      subtitleId !== "off" &&
      textTracks.some((track) => track.id === subtitleId)
    ) {
      subtitleChoice = "off";
      applySubtitleSelection("off");
      app.announce("Subtitles off");
      wake();
      return;
    }
    const target =
      textTracks.find((track) => track.id === lastTextSubtitleId) ??
      textTracks[0];
    if (!target) return;
    subtitleChoice = target.language || null;
    applySubtitleSelection(target.id);
    app.announce(`Subtitles: ${subtitleDisplayLabel(target)}`);
    wake();
  }

  function showControls(): void {
    controlsVisible = true;
    if (idleTimer !== null) {
      window.clearTimeout(idleTimer);
      idleTimer = null;
    }
  }

  function scheduleHide(): void {
    if (idleTimer !== null) window.clearTimeout(idleTimer);
    idleTimer = null;
    if (
      !playing ||
      subtitleMenuOpen ||
      qualityMenuOpen ||
      mediaError ||
      ended
    )
      return;
    idleTimer = window.setTimeout(() => {
      if (playing && !subtitleMenuOpen && !qualityMenuOpen) {
        controlsVisible = false;
      }
      idleTimer = null;
    }, 2000);
  }

  function wake(): void {
    controlsVisible = true;
    scheduleHide();
  }

  function onLoadedMetadata(): void {
    if (!videoEl) return;
    duration =
      plan?.kind === "hls" && plan.durationSec > 0
        ? plan.durationSec
        : Number.isFinite(videoEl.duration) && videoEl.duration > 0
          ? videoEl.duration
          : (plan?.durationSec ?? 0);
    if (pendingResumeSec !== null && duration > 0) {
      const target = Math.min(pendingResumeSec, Math.max(0, duration - 1));
      // Plex with copyts keeps the saved position in the transcode timeline.
      // When the offset is honored, do not seek a second time.
      const alreadyThere =
        plan?.kind === "hls" &&
        Math.abs(videoEl.currentTime - target) <= 3;
      if (alreadyThere) {
        current = videoEl.currentTime;
      } else {
        try {
          videoEl.currentTime = target;
          current = target;
        } catch {
          // Metadata can arrive without a seekable range; start from the top.
        }
      }
      pendingResumeSec = null;
    }
    buffering = false;
    if (subtitleTracks.length > 0) applySubtitleSelection(subtitleId);
    if (resumePlayPending) {
      resumePlayPending = false;
      void attemptPlay();
    } else if (autoPlayPending) {
      autoPlayPending = false;
      void attemptPlay();
    }
  }

  function onTimeUpdate(): void {
    if (!videoEl) return;
    current = videoEl.currentTime;
    if (playing && Math.abs(current - lastSaved) >= 10) {
      void persist(false);
    }
  }

  function onPlay(): void {
    playing = true;
    ended = false;
    hasStarted = true;
    serverStopped = false;
    buffering = false;
    void reportPlaying();
    scheduleHide();
  }

  function onPause(): void {
    playing = false;
    showControls();
    if (hasStarted && !ended) void persist(false);
  }

  function onEnded(): void {
    playing = false;
    ended = true;
    buffering = false;
    showControls();
    // The encoder finished with the stream. A replay plans a new session,
    // so this one can go now.
    nativeSessions.close(nativePlaylistSessionId(activeVariantUrl));
    void persist(true, "stopped");
    void stopTranscode();
  }

  function onWaiting(): void {
    buffering = true;
  }

  function onPlaying(): void {
    if (hlsStartTimer !== null) {
      window.clearTimeout(hlsStartTimer);
      hlsStartTimer = null;
    }
    buffering = false;
    playing = true;
    // This stream is the one in use, so native sessions a replaced plan left
    // open can go now.
    nativeSessions.keepCurrentPlan();
    variantSwitchPending = false;
    if (switchChain) {
      switchFrameSeen = true;
      if (!switchSetup) finishSwitch();
    }
    scheduleHide();
  }

  function onCanPlay(): void {
    buffering = false;
  }

  function onVolumeChange(): void {
    if (!videoEl) return;
    volume = videoEl.volume;
    muted = videoEl.muted || videoEl.volume === 0;
  }

  function onMediaError(): void {
    buffering = false;
    playing = false;
    if (switchChain && switchContext?.applied) {
      const context = switchContext;
      void failSwitch(context, SWITCH_MEDIA_ERROR);
      return;
    }
    const code = videoEl?.error?.code;
    if (code === 3) {
      mediaErrorTitle = "This file will not play here";
      mediaError =
        "The video or audio in this file uses a format the built-in player cannot decode. Try another source, or open the item in its own player.";
    } else if (variantSwitchPending) {
      variantSwitchPending = false;
      mediaErrorTitle = "This quality did not load.";
      mediaError = "Try again or pick another quality.";
    } else {
      mediaErrorTitle = "Playback stopped";
      mediaError =
        code === 1
          ? "Playback was interrupted."
          : code === 2
            ? "The video could not load. Check the connection and try again."
            : "This source is not supported by the built-in player.";
    }
    // A decode error (code 3) is a codec answer, not a challenge. Asking
    // anyway would resolve the source a second time for nothing.
    if (isPstreamPlan && !switchChain && code !== 3) {
      void startChallengeProbe(plan);
    }
    showControls();
  }

  function retryMedia(): void {
    mediaError = "";
    mediaErrorTitle = "Playback stopped";
    variantSwitchPending = false;
    buffering = true;
    if (plan?.kind === "hls") {
      resumePlayPending = true;
      if (videoEl && activeVariantUrl) {
        void attachHls(videoEl, activeVariantUrl, plan);
      } else {
        autoPlayPending = true;
        void loadPlan();
      }
      wake();
      return;
    }
    if (videoEl) {
      if (videoEl.currentTime > 1) pendingResumeSec = videoEl.currentTime;
      resumePlayPending = true;
      videoEl.load();
      void attemptPlay();
    } else {
      autoPlayPending = true;
      void loadPlan();
    }
    wake();
  }

  function goBack(): void {
    if (plan && playbackClock().position > 0) {
      void persist(false, "stopped");
    }
    if (engine === "native") void native.close();
    nativeSessions.closeAll();
    document.documentElement.classList.remove("native-mpv");
    destroyHls();
    void stopTranscode();
    const parsed = parseJellyfinItemId(id);
    if (parsed) {
      router.back(
        `/jellyfin/${encodeURIComponent(parsed.serverId)}/${encodeURIComponent(parsed.itemId)}`,
      );
      return;
    }
    const plex = parsePlexItemId(id);
    if (plex) {
      router.back(
        `/plex/${encodeURIComponent(plex.serverId)}/${encodeURIComponent(plex.itemId)}`,
      );
      return;
    }
    router.back(`/detail/${encodeURIComponent(id)}`);
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented) return;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const key = event.key.toLowerCase();

    if (key === "escape") {
      event.preventDefault();
      if (challenge) {
        // Escape stops a running check, then dismisses the panel.
        if (challenge.state === "waiting") {
          void cancelChallenge();
        } else {
          challenge = null;
        }
        return;
      }
      if (qualityMenuOpen) {
        qualityMenuOpen = false;
        qualityButtonEl?.focus();
        return;
      }
      if (subtitleMenuOpen) {
        subtitleMenuOpen = false;
        subtitleButtonEl?.focus();
        return;
      }
      if (audioMenuOpen) {
        audioMenuOpen = false;
        audioButtonEl?.focus();
        return;
      }
      if (document.fullscreenElement) {
        void document.exitFullscreen().catch(() => undefined);
        return;
      }
      goBack();
      return;
    }

    const target = event.target;
    if (
      target instanceof HTMLElement &&
      target.closest("[role='menu']") !== null
    ) {
      // Menu buttons keep their own activation keys.
      return;
    }

    if (key === " " || key === "k") {
      event.preventDefault();
      void togglePlay();
      return;
    }
    if (key === "j") {
      event.preventDefault();
      seekBy(-10);
      return;
    }
    if (key === "l") {
      event.preventDefault();
      seekBy(10);
      return;
    }
    if (key === "arrowleft" || key === "arrowright") {
      event.preventDefault();
      const step = event.shiftKey ? 60 : 10;
      seekBy(key === "arrowleft" ? -step : step);
      return;
    }
    if (key === "m") {
      event.preventDefault();
      toggleMute();
      return;
    }
    if (key === "q") {
      event.preventDefault();
      if (!event.repeat) cycleQuality();
      return;
    }
    if (key === "c") {
      event.preventDefault();
      if (!event.repeat) toggleCaptionsByKeyboard();
      return;
    }
    if (key === "f") {
      event.preventDefault();
      void toggleFullscreen();
    }
  }

  function onFullscreenChange(): void {
    fullscreen = document.fullscreenElement === rootEl;
    wake();
  }

  /**
   * Hiding the page gives the native encoder back, but only when the stream
   * is not still in use and the plan can be opened again on return. Picture
   * in picture keeps playing, an open browser challenge owns its own flow,
   * and an error panel has nothing to resume. A Stremio or anonymous
   * extension plan carries a selection that loadPlan cannot rebuild, so its
   * session stays with the idle reaper.
   */
  function hiddenReleaseAllowed(): boolean {
    return Boolean(
      plan &&
        status === "ready" &&
        !ended &&
        !switchChain &&
        challenge === null &&
        nativeError === null &&
        mediaError === "" &&
        !inPip &&
        !document.pictureInPictureElement &&
        !isStremioPlan &&
        (!isPstreamPlan || pstreamSelection !== null) &&
        nativeSessions.hasOpen() &&
        nativePlaylistSessionId(activeVariantUrl),
    );
  }

  function onVisibilityChange(): void {
    if (document.hidden) {
      if (plan) void persist(false, "progress");
      // The position is kept so the player can reopen where it was when the
      // page returns.
      if (hiddenReleaseAllowed()) {
        const selected = subtitleTracks.find((track) => track.id === subtitleId);
        hiddenResume = {
          position: current,
          wasPlaying: playing,
          burnInStreamId: selected?.burnIn ? burnInStreamId(selected) : null,
          // Only a burn-in id is stable across a new plan. A text choice is
          // kept by subtitleChoice and applied by the preference.
          subtitleId: selected?.burnIn ? selected.id : null,
        };
        videoEl?.pause();
        nativeSessions.closeAll();
      }
      return;
    }
    if (!hiddenResume) return;
    const resume = hiddenResume;
    hiddenResume = null;
    void loadPlan({
      burnInStreamId: resume.burnInStreamId,
      subtitleId: resume.subtitleId ?? undefined,
      resumeAtSec: resume.position,
    }).then(() => {
      if (resume.wasPlaying && engine !== "native") resumePlayPending = true;
    });
  }

  $effect(() => {
    const video = videoEl;
    if (!video) return;
    const onEnter = () => {
      inPip = true;
    };
    const onLeave = () => {
      inPip = false;
    };
    video.addEventListener("enterpictureinpicture", onEnter);
    video.addEventListener("leavepictureinpicture", onLeave);
    return () => {
      video.removeEventListener("enterpictureinpicture", onEnter);
      video.removeEventListener("leavepictureinpicture", onLeave);
    };
  });

  $effect(() => {
    const video = videoEl;
    const activePlan = plan;
    const url = activeVariantUrl;
    if (!video || !activePlan || status !== "ready") {
      destroyHls();
      return;
    }
    // A failed native HLS session must not re-attach hls.js behind its panel.
    if (engine === "native" || nativeError !== null) {
      destroyHls();
      return;
    }
    if (activePlan.kind !== "hls" || !url) {
      destroyHls();
      return;
    }
    void attachHls(video, url, activePlan);
    return () => destroyHls();
  });

  // Every plan can point at server native HLS sessions. Remember them when a
  // plan opens; the ones a replaced plan owned are closed once the new
  // stream really plays, so a failed switch can still restore the old plan.
  $effect(() => {
    nativeSessions.setPlan(plan);
  });

  // The native surface reports at 4 Hz. Mirror it into the existing UI state
  // and keep one progress writer for both engines.
  $effect(() => {
    if (engine !== "native") return;
    const position = native.positionSec;
    const isPlaying = !native.paused && !native.ended;
    playing = isPlaying;
    buffering = native.buffering;
    ended = native.ended;
    current = position;
    if (native.durationSec > 0) duration = native.durationSec;
    else if (plan?.durationSec) duration = plan.durationSec;
    volume = native.volume;
    muted = native.muted;
    if (isPlaying) {
      hasStarted = true;
      serverStopped = false;
      nativeWasPlaying = true;
    } else if (nativeWasPlaying && !native.ended) {
      nativeWasPlaying = false;
      void persist(false);
    }
    if (native.ended && !nativeEndedHandled) {
      nativeEndedHandled = true;
      playing = false;
      void persist(true, "stopped");
      void stopTranscode();
    }
    if (isPlaying && Math.abs(position - lastSaved) >= 10) {
      void persist(false);
    }
  });

  onMount(() => {
    readStoredVolume();
    readStoredSubtitleSize();
    pstreamImdbId = pstreamPlaybackContextFor(id)?.imdbId ?? null;
    pipSupported =
      typeof document !== "undefined" &&
      "pictureInPictureEnabled" in document &&
      document.pictureInPictureEnabled;
    void loadPlan();
    window.addEventListener("keydown", onKeydown);
    document.addEventListener("pointerdown", onDocumentPointerDown);
    document.addEventListener("fullscreenchange", onFullscreenChange);
    document.addEventListener("visibilitychange", onVisibilityChange);

    return () => {
      cancelled = true;
      destroyHls();
      clearSubtitleTracks();
      if (plan && playbackClock().position > 0) {
        void persist(false, "stopped");
      }
      void native.close();
      nativeSessions.closeAll();
      document.documentElement.classList.remove("native-mpv");
      void stopTranscode();
      if (idleTimer !== null) window.clearTimeout(idleTimer);
      if (resumeTimer !== null) window.clearTimeout(resumeTimer);
      if (qualityTimer !== null) window.clearTimeout(qualityTimer);
      if (switchBufferTimer !== null) window.clearTimeout(switchBufferTimer);
      if (switchFrameTimer !== null) window.clearTimeout(switchFrameTimer);
      window.removeEventListener("keydown", onKeydown);
      document.removeEventListener("pointerdown", onDocumentPointerDown);
      document.removeEventListener("fullscreenchange", onFullscreenChange);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  });
</script>

<svelte:head>
  <title>{plan ? `${plan.title} · Marquee` : "Player · Marquee"}</title>
</svelte:head>

<div
  class="watch"
  class:native={nativeMode}
  bind:this={rootEl}
  role="region"
  aria-label={plan ? `Player: ${plan.title}` : "Marquee player"}
  onmousemove={wake}
  onpointerdown={wake}
  onfocusin={wake}
>
  {#if status === "loading"}
    <div class="plan-loading" role="status">
      <span class="spinner" aria-hidden="true"></span>
      <p>{loadingLabel}</p>
    </div>
    <div class="top visible">
      <button class="back" onclick={goBack} aria-label="Back">
        <Icon name="arrow-left" size={18} />
        <span>Back</span>
      </button>
      <div class="now">
        <p class="eyebrow">Marquee player</p>
      </div>
      <WindowControls />
    </div>
  {:else if status === "error"}
    {#if !challenge}
      <div class="plan-error" role="alert">
        <span class="error-mark"><Icon name="alert" size={24} /></span>
      {#if errorPanelKind === "transcode"}
        <p class="eyebrow">{transcodeLabel}</p>
        <h1>This file needs transcoding</h1>
        <p class="error-copy">{planError}</p>
        <p class="error-hint">
          {#if planErrorCode === "PLEX_TRANSCODE_FAILED" || hlsStartFailed}
            The stream could not start or keep its HLS playlist. Try another
            source or open the item in its own player.
          {:else}
            Marquee plays browser-compatible direct streams. {transcodeLabel}
            can transcode this file in its own web player.
          {/if}
        </p>
        <div class="error-actions">
          <button class="button-paper" onclick={() => void openInMediaServer()}>
            <Icon name="external" size={16} />
            <span>Open in {transcodeLabel}</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to item</button>
        </div>
      {:else if errorPanelKind === "source"}
        <p class="eyebrow">{pstreamExtension}</p>
        <h1>This stream did not start</h1>
        <p class="error-copy">{planError}</p>
        <div class="error-actions">
          <button class="button-paper" onclick={() => void loadPlan()}>
            <Icon name="refresh" size={16} />
            <span>Try again</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to item</button>
        </div>
      {:else}
        <p class="eyebrow">Playback unavailable</p>
        <h1>{plan?.title ?? "This title cannot play"}</h1>
        <p class="error-copy">{planError}</p>
        <p class="error-hint">
          {#if mediaServerTitle}
            Check the {isPlexTitle ? "Plex" : "Jellyfin"} connection in Settings,
            then try the item again. {#if isPlexTitle}Marquee plays Plex direct
              streams and server HLS transcodes that the browser can decode.
            {:else}Marquee plays browser-compatible direct streams from your
              server.{/if}
          {:else}
            Marquee plays only verified built-in sources. Paid services stay on
            the browser handoff.
          {/if}
        </p>
        <div class="error-actions">
          <button class="button-paper" onclick={goBack}>
            <Icon name="arrow-left" size={16} />
            <span>Back to title</span>
          </button>
        </div>
      {/if}
      </div>
    {/if}
    <div class="top visible">
      <button class="back" onclick={goBack} aria-label="Back">
        <Icon name="arrow-left" size={18} />
        <span>Back</span>
      </button>
      <WindowControls />
    </div>
  {:else if plan}
    {#if !nativeMode && nativeError === null && plan.kind !== "mkv"}
      <!-- Caption tracks are added from the plan when the source supplies them. -->
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={videoEl}
        class="video cue-{subtitleSize}"
        class:subs-up={controlsVisible}
        src={plan.kind === "hls" ? undefined : activeVariantUrl}
        poster={plan.poster || undefined}
        preload="metadata"
        playsinline
        onclick={onVideoClick}
        onloadedmetadata={onLoadedMetadata}
        ontimeupdate={onTimeUpdate}
        onplay={onPlay}
        onpause={onPause}
        onended={onEnded}
        onwaiting={onWaiting}
        onplaying={onPlaying}
        oncanplay={onCanPlay}
        onvolumechange={onVolumeChange}
        onerror={onMediaError}
      >
        {#each subtitleTracks.filter((subtitle) => !subtitle.burnIn) as subtitle (subtitle.id)}
          <track
            kind="subtitles"
            src={subtitle.url}
            srclang={subtitle.language}
            label={subtitle.label}
          />
        {/each}
      </video>
    {/if}

    <div class="vignette" aria-hidden="true"></div>

    <header class="top" class:visible={controlsVisible} class:native={nativeMode}>
      <button class="back" onclick={goBack} aria-label="Back">
        <Icon name="arrow-left" size={18} />
        <span>Back</span>
      </button>
      <div class="now">
        <p class="eyebrow">
          {plan.sourceName}
          {#if plan.year}· {plan.year}{/if}
          · {plan.kind === "hls"
            ? "HLS"
            : plan.kind === "webm"
              ? "WebM"
              : plan.kind === "mkv"
                ? "MKV"
                : "MP4"}
        </p>
        <h1>{plan.title}</h1>
        <p class="license">{plan.licenseLabel}</p>
      </div>
      <WindowControls />
    </header>

    {#if qualityNote}
      <div class="resume-chip" role="status" in:chipFade out:chipFade>
        {#if qualityNoteSpinner}
          <span class="chip-spinner spinner" aria-hidden="true"></span>
        {/if}
        <span>{qualityNote}</span>
      </div>
    {:else if resumeNote}
      <div class="resume-chip" role="status" in:chipFade out:chipFade>
        {resumeNote}
      </div>
    {/if}

    {#if buffering && !mediaError && (!switchChain || switchBufferVisible)}
      <div class="buffer" role="status" in:bufferFade out:bufferFade>
        <span class="spinner" aria-hidden="true"></span>
        <span>Buffering</span>
      </div>
    {/if}

    {#if nativeError}
      <div class="media-error" role="alert" tabindex="-1" bind:this={nativeErrorEl}>
        <span class="error-mark"><Icon name="alert" size={22} /></span>
        {#if nativeError.code === "init" && nativeError.unavailable}
          <h2>The native player is not available in this build.</h2>
          <p>Play this source in the built-in player.</p>
          <div class="error-actions">
            {#if canUseServerFallback}
              <button class="button-paper" onclick={() => void playWebFallback()}>
                Play in web player
              </button>
            {/if}
            <button class="button-line" onclick={goBack}>Back to item</button>
          </div>
        {:else if nativeError.code === "init"}
          <h2>The native player did not start</h2>
          <p>
            Marquee could not open this stream in the native player. Try again,
            or play this source in the built-in player.
          </p>
          <div class="error-actions">
            <button class="button-paper" onclick={() => void retryNative()}>
              Try again
            </button>
            {#if canUseServerFallback}
              <button class="button-line" onclick={() => void playWebFallback()}>
                Play in web player
              </button>
            {:else}
              <button class="button-line" onclick={goBack}>Back to item</button>
            {/if}
          </div>
        {:else if nativeError.code === "decode"}
          <h2>This file will not play here</h2>
          <p>
            The native player cannot decode this file. Try another source, or
            open the item in its own player.
          </p>
          <div class="error-actions">
            <button class="button-paper" onclick={() => void openQualityFromError()}>
              Try another source
            </button>
            <button class="button-line" onclick={goBack}>Back to item</button>
          </div>
        {:else if nativeError.code === "network"}
          <h2>The stream did not load</h2>
          <p>Check the connection and try again.</p>
          <div class="error-actions">
            <button class="button-paper" onclick={() => void retryNative()}>
              Try again
            </button>
            <button class="button-line" onclick={goBack}>Back to item</button>
          </div>
        {:else}
          <h2>The source answered {nativeError.status ?? "an error"}</h2>
          <p>
            The source or its proxy failed. Try another source, or open the item
            in its own player.
          </p>
          <div class="error-actions">
            <button class="button-paper" onclick={() => void retryNative()}>
              Try again
            </button>
            <button class="button-line" onclick={goBack}>Back to item</button>
          </div>
        {/if}
      </div>
    {:else if mediaError && !challenge}
      <div class="media-error" role="alert">
        <span class="error-mark"><Icon name="alert" size={22} /></span>
        <h2>{mediaErrorTitle}</h2>
        <p>{mediaError}</p>
        {#if challengeUnavailable}
          <p class="error-hint">{challengeUnavailable}</p>
        {/if}
        <div class="error-actions">
          <button class="button-paper" onclick={retryMedia}>
            <Icon name="refresh" size={16} />
            <span>Try again</span>
          </button>
          {#if mediaServerTitle}
            <button class="button-paper" onclick={() => void openInMediaServer()}>
              <Icon name="external" size={16} />
              <span>Open in {isPlexTitle ? "Plex" : "Jellyfin"}</span>
            </button>
          {:else}
            <button class="button-line" onclick={goBack}>Back to title</button>
          {/if}
        </div>
      </div>
    {:else if ended}
      <div class="ended" role="status">
        <p class="eyebrow">Finished</p>
        <h2>{plan.title}</h2>
        <p class="ended-copy">
          Saved as watched at 90 percent. {formatRuntime(Math.round(totalTime / 60))} played.
        </p>
        <div class="error-actions">
          <button class="button-paper" onclick={replay}>
            <Icon name="play" size={16} />
            <span>Replay</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to title</button>
        </div>
      </div>
    {:else if !playing && !switchChain}
      <button
        class="center-play"
        onclick={() => void togglePlay()}
        aria-label={`Play ${plan.title}`}
        title="Play"
      >
        <Icon name="play" size={34} />
      </button>
    {/if}

    <div
      class="controls"
      class:visible={controlsVisible}
      class:native={nativeMode}
    >
      <div class="timeline">
        <input
          class="scrub"
          type="range"
          min="0"
          max={totalTime > 0 ? totalTime : 0}
          step="0.1"
          value={current}
          style:--progress="{progressPercent}%"
          oninput={onScrub}
          aria-label="Seek"
          aria-valuetext={`${formatTime(current)} of ${formatTime(totalTime)}`}
        />
      </div>

      <div class="control-row">
        <div class="transport">
          <button
            class="control"
            onclick={() => void togglePlay()}
            aria-label={playing ? "Pause" : "Play"}
            title={playing ? "Pause (Space or K)" : "Play (Space or K)"}
          >
            <Icon name={playing ? "pause" : "play"} size={20} />
          </button>
          <button
            class="control"
            onclick={() => seekBy(-10)}
            aria-label="Back 10 seconds"
            title="Back 10 seconds (J)"
          >
            <Icon name="rewind-10" size={20} />
          </button>
          <button
            class="control"
            onclick={() => seekBy(10)}
            aria-label="Forward 10 seconds"
            title="Forward 10 seconds (L)"
          >
            <Icon name="forward-10" size={20} />
          </button>
        </div>

        <div class="volume">
          <button
            class="control"
            onclick={toggleMute}
            aria-label={muted || volume === 0 ? "Unmute" : "Mute"}
            title="Mute (M)"
          >
            <Icon name={volumeIcon} size={20} />
          </button>
          <input
            class="volume-slider"
            type="range"
            min="0"
            max="1"
            step="0.01"
            value={muted ? 0 : volume}
            style:--level={`${(muted ? 0 : volume) * 100}%`}
            oninput={onVolumeInput}
            aria-label="Volume"
          />
        </div>

        <span class="time num" aria-live="off">
          {formatTime(current)} / {formatTime(totalTime)}
        </span>

        <span class="spacer"></span>

        <div class="right-cluster">
          <div class="quality-wrap">
            <button
              class="control quality-control"
              bind:this={qualityButtonEl}
              aria-label={`Quality: ${qualityLabel}`}
              aria-haspopup="menu"
              aria-expanded={qualityMenuOpen}
              aria-disabled={switchBusy}
              disabled={qualityOptionsUnavailable}
              title={qualityOptionsUnavailable
                ? "No quality options for this source."
                : "Quality (Q)"}
              onclick={() => void toggleQualityMenu()}
            >
              <Icon name="settings" size={17} className="quality-gear" />
              <span class="quality-mark num">{qualityBadge}</span>
            </button>
            {#if qualityMenuOpen}
              <div
                class="menu quality-menu"
                class:source-menu={isPstreamPlan}
                bind:this={qualityMenuEl}
                role="menu"
                aria-label="Quality"
                tabindex="-1"
                onkeydown={(event) => onMenuKeydown(event, "quality")}
                in:menuIn
                out:menuOut
              >
                <p class="menu-head">Quality</p>
                {#if isPstreamPlan}
                  {#if pstreamSelection === null}
                    <button
                      class="menu-option source-option"
                      type="button"
                      role="menuitemradio"
                      aria-checked="true"
                      aria-disabled="true"
                      title="This title opened without source details. Go back and press Play again."
                    >
                      <span class="option-check">
                        <Icon name="check" size={13} />
                      </span>
                      <span class="source-body">
                        <span class="source-line1">
                          {pstreamExtension} {plan.kind.toUpperCase()}
                        </span>
                      </span>
                    </button>
                  {:else if pstreamRowsStatus === "ready" || pstreamRowsStatus === "verifying"}
                    {#each pstreamQualityRows as variant (variant.label)}
                      {@const checked = variant.rows.some(
                        (row) => row.streamIndex === pstreamActiveRow?.streamIndex,
                      )}
                      {@const busy = variant.rows.every(
                        (row) => row.verifyState === "checking",
                      )}
                      {@const preferred = variant.rows.some(
                        (row) => row.streamIndex === preferredPstreamRow?.streamIndex,
                      )}
                      <button
                        class="menu-option source-option"
                        class:active={checked}
                        type="button"
                        role="menuitemradio"
                        aria-checked={checked}
                        aria-disabled={busy}
                        disabled={busy}
                        data-preferred={preferred ? "true" : undefined}
                        title={`${variant.label} from ${pstreamExtension}`}
                        onclick={() => void switchPstreamRow(variant.representative)}
                      >
                        <span class="option-check">
                          {#if checked}<Icon name="check" size={13} />{/if}
                        </span>
                        <span class="source-body">
                          <span class="source-line1">{variant.label}</span>
                        </span>
                      </button>
                    {/each}
                    <p class="menu-foot">
                      Server choices stay on the detail page. Subtitles have their own menu.
                    </p>
                    {#if pstreamUnavailable > 0}
                      <p class="menu-unavailable" role="status"><span class="num">{pstreamUnavailable}</span> sources unavailable right now</p>
                    {/if}
                  {/if}
                  {#if qualityHint}
                    <p class="menu-hint">{qualityHint}</p>
                  {/if}
                  {#if pstreamEmbedIndex !== null && pstreamRowsStatus === "ready" && pstreamRows.length > 0}
                    <p class="menu-foot">
                      Playing a resolved source link. Other files from this
                      package are listed above.
                    </p>
                  {/if}
                  {#if pstreamHasProxy}
                    <p class="menu-foot">
                      Proxy streams load through the loopback proxy.
                    </p>
                  {/if}
                {:else if qualityMenuMode === "info" && singleNonPstreamVariant}
                  <button
                    class="menu-option"
                    type="button"
                    role="menuitemradio"
                    aria-checked="true"
                    aria-disabled="true"
                    title={singleVariantReason}
                  >
                    <span class="option-label">
                      {singleNonPstreamVariant.label}
                      <span class="decoder-tag">{decoderLabel(singleNonPstreamVariant)}</span>
                    </span>
                    <span class="option-check">
                      <Icon name="check" size={14} />
                    </span>
                  </button>
                  <p class="menu-hint">{singleVariantReason}</p>
                {:else}
                  {#each variants as variant (variant.id)}
                    <button
                      class="menu-option"
                      class:active={variant.id === activeVariantId}
                      type="button"
                      role="menuitemradio"
                      aria-checked={variant.id === activeVariantId}
                      onclick={() => void selectVariant(variant.id)}
                    >
                      <span class="option-label">
                        {variant.label}
                        <span class="decoder-tag">{decoderLabel(variant)}</span>
                      </span>
                      {#if variant.id === activeVariantId}
                        <span class="option-check">
                          <Icon name="check" size={14} />
                        </span>
                      {/if}
                    </button>
                  {/each}
                  {#if qualityHint}
                    <p class="menu-hint">{qualityHint}</p>
                  {/if}
                  {#if isJellyfinPlan(plan) && plan?.kind === "hls"}
                    <p class="menu-foot">
                      Auto keeps the bitrate Jellyfin chose for this connection.
                      A size overrides it.
                    </p>
                  {/if}
                {/if}
              </div>
            {/if}
          </div>

          <div class="cc-wrap">
            <button
              class="control cc-control"
              bind:this={subtitleButtonEl}
              aria-label={subtitleHint}
              title={subtitleHint}
              aria-haspopup="menu"
              aria-expanded={subtitleMenuOpen}
              aria-disabled={!subtitlesInteractive}
              onclick={() => void toggleSubtitleMenu()}
            >
              <Icon name="subtitles" size={20} />
              {#if subtitleId !== "off"}
                <span class="cc-dot" aria-hidden="true"></span>
              {/if}
            </button>
            {#if subtitleMenuOpen && (hasSubtitles || subtitleStatus === "loading")}
              <div
                class="menu cc-menu"
                bind:this={subtitleMenuEl}
                role="menu"
                aria-label="Subtitles"
                tabindex="-1"
                onkeydown={(event) => onMenuKeydown(event, "subtitle")}
                in:menuIn
                out:menuOut
              >
                <p class="menu-head">Subtitles</p>
                <button
                  class="menu-option"
                  class:active={subtitleId === "off"}
                  type="button"
                  role="menuitemradio"
                  aria-checked={subtitleId === "off"}
                  aria-disabled={subtitleStatus === "loading"}
                  onclick={() => void setSubtitle("off")}
                >
                  <span class="option-label">Off</span>
                  {#if subtitleId === "off"}
                    <span class="option-check">
                      <Icon name="check" size={14} />
                    </span>
                  {/if}
                </button>
                {#each subtitleMenuRows as subtitle, subtitleIndex (subtitle.id)}
                  <button
                    class="menu-option"
                    class:active={subtitleId === subtitle.id}
                    type="button"
                    role="menuitemradio"
                    aria-checked={subtitleId === subtitle.id}
                    aria-disabled={subtitleStatus === "loading"}
                    onclick={() => void setSubtitle(subtitle.id)}
                  >
                    <span class="option-label">{subtitleDisplayLabels[subtitleIndex] ?? subtitle.label}</span>
                    <span class="option-meta">
                      {#if subtitle.burnIn}
                        <span class="burn-in-tag">Burn-in</span>
                      {/if}
                      {#if subtitleId === subtitle.id}
                        <span class="option-check">
                          <Icon name="check" size={14} />
                        </span>
                      {/if}
                    </span>
                  </button>
                {/each}
                {#if nativeMode && nativeBurnInTracks.length > 0}
                  <p class="menu-head">Server burn-in</p>
                  {#each nativeBurnInTracks as track (track.id)}
                    <button
                      class="menu-option"
                      type="button"
                      role="menuitemradio"
                      aria-checked="false"
                      aria-disabled="true"
                      title="This track needs the server stream."
                    >
                      <span class="option-label">{track.label}</span>
                      <span class="option-meta">
                        <span class="burn-in-tag">Server burn-in</span>
                      </span>
                    </button>
                  {/each}
                  <p class="menu-foot">
                    Native subtitles render in the player. Server burn-in only
                    works in the web stream.
                  </p>
                {/if}
                {#if !nativeMode}
                  <p class="menu-head size-head">Text size</p>
                  <div class="cue-size" role="group" aria-label="Subtitle text size">
                    {#each SUBTITLE_SIZES as size}
                      <button
                        class="cue-size-option"
                        class:active={subtitleSize === size.value}
                        type="button"
                        role="menuitemradio"
                        aria-checked={subtitleSize === size.value}
                        onclick={() => setSubtitleSize(size.value)}
                      >
                        {size.label}
                      </button>
                    {/each}
                  </div>
                {/if}
              </div>
            {/if}
          </div>

          {#if nativeMode && native.audio.length > 0}
            <div class="cc-wrap">
              <button
                class="control cc-control"
                bind:this={audioButtonEl}
                aria-label={audioHint}
                title={audioHint}
                aria-haspopup="menu"
                aria-expanded={audioMenuOpen}
                onclick={() => void toggleAudioMenu()}
              >
                <AudioTrackIcon size={20} />
                {#if native.defaultAudioId}
                  <span class="cc-dot" aria-hidden="true"></span>
                {/if}
              </button>
              {#if audioMenuOpen}
                <div
                  class="menu cc-menu audio-menu"
                  bind:this={audioMenuEl}
                  role="menu"
                  aria-label="Audio"
                  tabindex="-1"
                  onkeydown={(event) => onMenuKeydown(event, "audio")}
                  in:menuIn
                  out:menuOut
                >
                  <p class="menu-head">Audio</p>
                  {#each native.audio as track, index (track.id)}
                    <button
                      class="menu-option"
                      class:active={native.defaultAudioId === track.id}
                      type="button"
                      role="menuitemradio"
                      aria-checked={native.defaultAudioId === track.id}
                      onclick={() => void setAudio(track.id)}
                    >
                      <span class="option-label">
                        {nativeAudioLabels[index] ?? track.label}
                      </span>
                      {#if native.defaultAudioId === track.id}
                        <span class="option-check">
                          <Icon name="check" size={14} />
                        </span>
                      {/if}
                    </button>
                  {/each}
                  {#if native.audio.length === 1}
                    <p class="menu-hint">This stream has one audio track.</p>
                  {/if}
                </div>
              {/if}
            </div>
          {/if}

          {#if !nativeMode}
            <button
              class="control pip-control"
              onclick={() => void togglePip()}
              disabled={!pipSupported}
              aria-label={inPip ? "Exit picture in picture" : "Picture in picture"}
              title={pipSupported
                ? inPip
                  ? "Exit picture in picture"
                  : "Picture in picture"
                : "Picture in picture is not available in this window"}
            >
              <Icon name="pip" size={20} />
            </button>
          {/if}
          <button
            class="control"
            onclick={() => void toggleFullscreen()}
            aria-label={fullscreen ? "Exit fullscreen" : "Fullscreen"}
            title={fullscreen ? "Exit fullscreen (F)" : "Fullscreen (F)"}
          >
            <Icon name={fullscreen ? "fullscreen-exit" : "fullscreen"} size={20} />
          </button>
        </div>
      </div>
    </div>
  {/if}

  {#if challenge}
    <div
      class="plan-error challenge-panel"
      role="dialog"
      aria-modal="true"
      aria-labelledby="challenge-title"
    >
      <span class="error-mark"><Icon name="alert" size={24} /></span>
      <p class="eyebrow">{challenge.sourceName}</p>
      <h1 id="challenge-title">{challenge.sourceName} needs a browser check</h1>
      {#if challenge.state === "waiting"}
        {#if webChallenge}
          <p class="error-copy">
            Open the challenged page in your browser and finish the check
            there.
          </p>
          <p class="error-hint">
            Then copy the cf_clearance cookie value for that host (in your
            browser developer tools, under Application, Cookies) and paste
            only that value here. Marquee asks the source once through the
            server to confirm it, keeps it only in server memory for this
            source while the check is open, and never shows it back. Marquee
            does not solve the challenge for you.
          </p>
          {#if challengePageUrl}
            <div class="error-actions">
              <a
                class="button-paper challenge-link"
                href={challengePageUrl}
                target="_blank"
                rel="noopener noreferrer"
              >
                <Icon name="external" size={16} />
                <span>Open the challenged page</span>
              </a>
            </div>
            <form
              class="challenge-cookie-form"
              onsubmit={(event) => {
                event.preventDefault();
                void submitChallengeCookie();
              }}
            >
              <label class="challenge-cookie-field" for="challenge-cookie">
                <span>cf_clearance cookie value</span>
                <span class="challenge-cookie-input">
                  <input
                    id="challenge-cookie"
                    type="password"
                    autocomplete="off"
                    autocapitalize="off"
                    spellcheck="false"
                    placeholder="The cf_clearance value, or cf_clearance=value"
                    bind:value={challengeCookie}
                    bind:this={challengeCookieEl}
                    disabled={challengeBusy}
                  />
                </span>
              </label>
              {#if challengeCookieError}
                <p class="error-hint" role="alert">{challengeCookieError}</p>
              {/if}
              <div class="error-actions">
                <button
                  type="submit"
                  class="button-paper"
                  disabled={challengeBusy || !challengeCookie.trim()}
                >
                  <span>{challengeBusy ? "Checking" : "Check cookie"}</span>
                </button>
                <button
                  type="button"
                  class="button-line"
                  onclick={() => void cancelChallenge()}
                >
                  Cancel
                </button>
              </div>
            </form>
          {:else}
            <div class="error-actions">
              <button
                class="button-paper"
                bind:this={challengeButtonEl}
                onclick={() => void cancelChallenge()}
              >
                Cancel
              </button>
            </div>
          {/if}
        {:else}
          <p class="error-copy">
            Waiting for the browser check. Finish it in the window that opened.
          </p>
          <p class="error-hint">
            The check runs in a private window at the source's own page. Marquee
            keeps only the cookie it needs, in memory, and deletes it from the
            window when it closes.
          </p>
          <div class="error-actions">
            <button
              class="button-paper"
              bind:this={challengeButtonEl}
              onclick={() => void cancelChallenge()}
            >
              Cancel
            </button>
          </div>
        {/if}
      {:else if challenge.state === "failed"}
        <p class="error-copy">
          {challengeError ||
            (webChallenge
              ? "The challenged page link could not be prepared."
              : "The browser check window could not open.")}
        </p>
        <p class="error-hint">
          Try again, or go back and pick another source.
        </p>
        <div class="error-actions">
          <button
            class="button-paper"
            bind:this={challengeButtonEl}
            onclick={() => void openChallenge()}
          >
            <Icon name="refresh" size={16} />
            <span>Try again</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to item</button>
        </div>
      {:else if challenge.state === "cancelled"}
        <p class="error-copy">The browser check was cancelled.</p>
        <div class="error-actions">
          <button
            class="button-paper"
            bind:this={challengeButtonEl}
            onclick={() => void restartChallenge()}
          >
            <Icon name="refresh" size={16} />
            <span>Browser check</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to item</button>
        </div>
      {:else if challenge.state === "timedOut"}
        <p class="error-copy">The browser check did not finish.</p>
        <p class="error-hint">
          You can try again, or go back and pick another source.
          {#if webChallenge}
            The check ran out of time and any cookie handed back was cleared.
          {/if}
        </p>
        <div class="error-actions">
          <button
            class="button-paper"
            bind:this={challengeButtonEl}
            onclick={() => void restartChallenge()}
          >
            <Icon name="refresh" size={16} />
            <span>Try again</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to item</button>
        </div>
      {:else}
        <p class="error-copy">
          This source asks for a browser check before it will play.
        </p>
        {#if webChallenge}
          <p class="error-hint">
            The next step opens the source page in your own browser. Solve
            the check there, including any checkbox, then hand the one
            clearance cookie back on this panel. Marquee never solves it for
            you.
          </p>
        {:else}
          <p class="error-hint">
            A private window opens at the source's own page. Finish the check
            there, including any checkbox, then come back.
          </p>
        {/if}
        <div class="error-actions">
          <button
            class="button-paper"
            bind:this={challengeButtonEl}
            onclick={() => void openChallenge()}
          >
            <Icon name="external" size={16} />
            <span>Browser check</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to item</button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .watch {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #050403;
    color: var(--ink);
  }

  /* mpv draws under the WebView. Only while the native surface is live does
     the page give up its own paint, down to html and body. */
  .watch.native {
    background: transparent;
  }

  :global(html.native-mpv),
  :global(html.native-mpv body),
  :global(html.native-mpv #app),
  :global(html.native-mpv .app.player),
  :global(html.native-mpv .player-route) {
    background: transparent !important;
  }

  .video {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    background: #000;
    object-fit: contain;
  }

  .video::cue {
    background-color: rgb(18 14 10 / 0.86);
    color: #f7efe2;
    font-family: Inter, sans-serif;
    font-weight: 500;
    text-shadow: 0 1px 2px rgb(0 0 0 / 0.85);
  }

  .video.cue-small::cue {
    font-size: clamp(1rem, 1.7vw, 1.3rem);
  }

  .video.cue-medium::cue {
    font-size: clamp(1.35rem, 2.2vw, 1.75rem);
  }

  .video.cue-large::cue {
    font-size: clamp(1.7rem, 2.8vw, 2.2rem);
  }

  /* The native cue container sits at the bottom edge, under our control bar.
     Lift it while the bar is visible and let it settle back when the bar hides. */
  .video::-webkit-media-text-track-container {
    transform: translateY(0);
    transition: transform 180ms ease;
  }

  .video.subs-up::-webkit-media-text-track-container {
    transform: translateY(-120px);
  }

  @media (prefers-reduced-motion: reduce) {
    .video::-webkit-media-text-track-container {
      transition: none;
    }
  }

  .vignette {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background:
      linear-gradient(180deg, rgb(5 4 3 / 0.72) 0%, transparent 22%),
      linear-gradient(0deg, rgb(5 4 3 / 0.82) 0%, transparent 28%);
  }

  .top {
    position: absolute;
    inset: 0 0 auto;
    z-index: 12;
    display: flex;
    align-items: flex-start;
    gap: 18px;
    padding: 16px 18px 24px;
    opacity: 0;
    pointer-events: none;
    transition: opacity 200ms ease-out;
  }

  .top.visible {
    opacity: 1;
    pointer-events: auto;
  }

  .back {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 14px;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: rgb(14 11 7 / 0.66);
    color: var(--ink);
    font-size: 13px;
    font-weight: 600;
    backdrop-filter: blur(18px);
  }

  .back:hover {
    border-color: var(--line-bright);
    background: rgb(30 23 16 / 0.8);
  }

  .now {
    min-width: 0;
    padding-top: 2px;
  }

  .now h1 {
    overflow: hidden;
    margin-top: 3px;
    font-family: var(--font-display);
    font-size: 23px;
    font-weight: 600;
    line-height: 1.1;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .now .eyebrow {
    color: var(--champagne);
  }

  .license {
    margin-top: 4px;
    color: var(--ink-2);
    font-size: 12px;
  }

  .top :global(.window-controls) {
    margin-left: auto;
  }

  .controls {
    position: absolute;
    right: 24px;
    bottom: 22px;
    left: 24px;
    z-index: 14;
    padding: 10px 14px 12px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-overlay);
    background: rgb(14 11 7 / 0.74);
    box-shadow: var(--shadow-panel);
    backdrop-filter: blur(22px) saturate(1.1);
    opacity: 0;
    pointer-events: none;
    transform: translateY(10px);
    transition:
      opacity 200ms ease-out,
      transform 200ms ease-out;
  }

  .controls.visible {
    opacity: 1;
    pointer-events: auto;
    transform: translateY(0);
  }

  /* mpv is not in the WebView compositor, so a native bar uses a solid
     translucent fill instead of a blur. */
  .controls.native {
    background: rgb(14 11 7 / 0.88);
    backdrop-filter: none;
  }

  .top.native .back {
    background: rgb(14 11 7 / 0.88);
    backdrop-filter: none;
  }

  .timeline {
    padding: 3px 2px 7px;
  }

  .scrub,
  .volume-slider {
    width: 100%;
    height: 18px;
    margin: 0;
    appearance: none;
    background: transparent;
    cursor: pointer;
  }

  .scrub::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(
      to right,
      var(--ember) 0,
      var(--ember) var(--progress),
      rgb(247 239 227 / 0.22) var(--progress),
      rgb(247 239 227 / 0.22) 100%
    );
  }

  .scrub::-webkit-slider-thumb {
    width: 12px;
    height: 12px;
    margin-top: -4px;
    appearance: none;
    border-radius: 50%;
    background: var(--ember-2);
    box-shadow: 0 0 0 3px rgb(245 165 36 / 0.24);
  }

  .scrub::-moz-range-track {
    height: 4px;
    border-radius: 2px;
    background: rgb(247 239 227 / 0.22);
  }

  .scrub::-moz-range-progress {
    height: 4px;
    border-radius: 2px;
    background: var(--ember);
  }

  .scrub::-moz-range-thumb {
    width: 12px;
    height: 12px;
    border: 0;
    border-radius: 50%;
    background: var(--ember-2);
  }

  .control-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .transport {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .right-cluster {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .control {
    display: grid;
    flex: none;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 10px;
    color: var(--ink-2);
  }

  .control:hover:not(:disabled) {
    background: rgb(247 239 227 / 0.1);
    color: var(--ink);
  }

  .control:disabled {
    opacity: 0.38;
    cursor: default;
  }

  .volume {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .volume-slider {
    width: 84px;
  }

  .volume-slider::-webkit-slider-runnable-track {
    height: 3px;
    border-radius: 2px;
    background: linear-gradient(
      to right,
      var(--ink-2) 0,
      var(--ink-2) var(--level),
      rgb(247 239 227 / 0.2) var(--level),
      rgb(247 239 227 / 0.2) 100%
    );
  }

  .volume-slider::-webkit-slider-thumb {
    width: 9px;
    height: 9px;
    margin-top: -3px;
    appearance: none;
    border-radius: 50%;
    background: var(--ink);
  }

  .volume-slider::-moz-range-track {
    height: 3px;
    border-radius: 2px;
    background: rgb(247 239 227 / 0.2);
  }

  .volume-slider::-moz-range-progress {
    height: 3px;
    background: var(--ink-2);
  }

  .volume-slider::-moz-range-thumb {
    width: 9px;
    height: 9px;
    border: 0;
    background: var(--ink);
  }

  .time {
    color: var(--ink-2);
    font-family: var(--font-ui);
    font-size: 13px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .spacer {
    flex: 1;
  }

  .quality-wrap {
    position: relative;
  }

  .quality-control {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    width: auto;
    min-width: 60px;
    padding: 0 9px;
  }

  .quality-gear {
    flex: none;
  }

  .quality-mark {
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.02em;
    white-space: nowrap;
  }

  .quality-wrap .control:hover .quality-mark,
  .quality-wrap .control[aria-expanded="true"] .quality-mark {
    color: var(--ink);
  }

  .quality-wrap .control[aria-disabled="true"] {
    opacity: 0.62;
    cursor: default;
  }

  .menu {
    position: absolute;
    right: 0;
    bottom: 46px;
    width: 208px;
    max-height: min(46vh, 420px);
    overflow-x: hidden;
    overflow-y: auto;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: rgb(20 16 11 / 0.96);
    box-shadow: var(--shadow-panel);
    backdrop-filter: blur(18px);
  }

  .decoder-tag {
    margin-left: 6px;
    padding: 1px 5px;
    border: 1px solid var(--line);
    border-radius: 4px;
    color: var(--muted);
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .audio-menu {
    width: 240px;
  }

  .menu.source-menu {
    width: 288px;
  }

  .menu-head {
    padding: 10px 14px 6px;
    color: var(--muted);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  .size-head {
    margin-top: 4px;
    border-top: 1px solid var(--line);
  }

  .cue-size {
    display: flex;
    gap: 6px;
    padding: 6px 12px 10px;
  }

  .cue-size-option {
    flex: 1;
    min-height: 30px;
    padding: 0 6px;
    border: 1px solid var(--line-strong);
    border-radius: 8px;
    background: transparent;
    color: var(--ink-2);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  .cue-size-option:hover,
  .cue-size-option.active {
    border-color: var(--ember);
    color: var(--ink);
    background: rgb(247 239 227 / 0.08);
  }

  .cue-size-option:focus-visible {
    outline: 2px solid var(--ember);
    outline-offset: 2px;
  }

  .menu-option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    padding: 9px 14px;
    color: var(--ink-2);
    font-size: 13px;
    text-align: left;
  }

  .menu-option:hover,
  .menu-option.active {
    background: rgb(247 239 227 / 0.09);
    color: var(--ink);
  }

  .menu-option:focus {
    outline: 2px solid var(--ember);
    outline-offset: -2px;
  }

  .menu-option:disabled,
  .menu-option[aria-disabled="true"] {
    cursor: default;
  }

  .menu-option[aria-disabled="true"] {
    opacity: 0.62;
  }

  .menu-option[aria-disabled="true"]:hover {
    background: transparent;
    color: var(--ink-2);
  }

  .option-check {
    display: grid;
    flex: none;
    place-items: center;
    width: 14px;
    color: var(--ember);
  }

  .option-label,
  .source-line1 {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .option-meta {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
  }

  .menu-hint {
    padding: 9px 14px 11px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: 11px;
    line-height: 1.4;
  }

  .menu-foot {
    padding: 8px 14px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: 11px;
    line-height: 1.45;
  }

  .source-option {
    align-items: flex-start;
    gap: 8px;
  }

  .source-option .option-check {
    margin-top: 2px;
  }

  .source-body {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    gap: 2px;
  }

  .source-line2 {
    color: var(--muted);
    font-size: 11px;
    line-height: 1.4;
  }

  .source-checking {
    margin-left: 6px;
    color: var(--muted);
    font-size: 10px;
    font-weight: 600;
    animation: source-checking-pulse 1400ms ease-in-out infinite;
  }

  .source-maywork {
    margin-left: 6px;
    color: var(--muted);
    font-size: 10px;
    font-weight: 600;
  }

  .source-line3 {
    color: var(--muted);
    font-size: 10px;
    line-height: 1.4;
  }

  .menu-unavailable {
    padding: 8px 14px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: 11px;
    line-height: 1.45;
  }

  @keyframes source-checking-pulse {
    0%,
    100% {
      opacity: 0.6;
      transform: translateY(0);
    }
    50% {
      opacity: 1;
      transform: translateY(-1px);
    }
  }

  .cc-wrap {
    position: relative;
  }

  .cc-control {
    position: relative;
  }

  .cc-control[aria-disabled="true"] {
    opacity: 0.38;
    cursor: default;
  }

  .cc-dot {
    position: absolute;
    top: 7px;
    right: 7px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ember);
  }

  .cc-menu {
    width: 224px;
  }

  .burn-in-tag {
    flex: none;
    padding: 2px 6px;
    border: 1px solid rgb(247 239 227 / 0.18);
    border-radius: 999px;
    color: var(--ember);
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .pip-control {
    margin-left: 8px;
  }

  .center-play {
    position: absolute;
    top: 50%;
    left: 50%;
    z-index: 10;
    display: grid;
    place-items: center;
    width: 84px;
    height: 84px;
    border: 1px solid var(--line-bright);
    border-radius: 50%;
    background: rgb(14 11 7 / 0.66);
    color: var(--ink);
    backdrop-filter: blur(18px);
    transform: translate(-50%, -50%);
    transition: transform 150ms ease-out;
  }

  .center-play:hover {
    background: rgb(30 23 16 / 0.86);
    transform: translate(-50%, -50%) scale(1.04);
  }

  .center-play :global(svg) {
    margin-left: 4px;
  }

  .buffer {
    position: absolute;
    top: 50%;
    left: 50%;
    z-index: 10;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border: 1px solid var(--line-strong);
    border-radius: 999px;
    background: rgb(14 11 7 / 0.72);
    color: var(--ink-2);
    font-size: 13px;
    backdrop-filter: blur(18px);
    transform: translate(-50%, -50%);
  }

  .spinner {
    display: inline-block;
    width: 16px;
    height: 16px;
    border: 2px solid rgb(247 239 227 / 0.24);
    border-top-color: var(--ember);
    border-radius: 50%;
    animation: spin 800ms linear infinite;
  }

  .plan-loading {
    position: absolute;
    top: 50%;
    left: 50%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    color: var(--muted);
    font-size: 13px;
    transform: translate(-50%, -50%);
  }

  .resume-chip {
    position: absolute;
    bottom: 112px;
    left: 30px;
    z-index: 11;
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: min(560px, calc(100vw - 60px));
    padding: 8px 12px;
    border: 1px solid var(--line-strong);
    border-radius: 999px;
    background: rgb(14 11 7 / 0.72);
    color: var(--ink-2);
    font-size: 12px;
    backdrop-filter: blur(16px);
  }

  .chip-spinner {
    flex: none;
    width: 12px;
    height: 12px;
    border-width: 1.5px;
  }

  .media-error,
  .ended,
  .plan-error {
    position: absolute;
    top: 50%;
    left: 50%;
    z-index: 13;
    width: min(440px, calc(100vw - 48px));
    padding: 26px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-panel);
    background: rgb(20 16 11 / 0.92);
    box-shadow: var(--shadow-panel);
    backdrop-filter: blur(22px);
    transform: translate(-50%, -50%);
  }

  .plan-error {
    top: 46%;
  }

  .challenge-panel {
    top: 50%;
    z-index: 14;
  }

  .error-mark {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    margin-bottom: 14px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ember);
  }

  .media-error h2,
  .ended h2,
  .plan-error h1 {
    margin: 4px 0 8px;
    font-family: var(--font-display);
    font-size: 26px;
    font-weight: 600;
    line-height: 1.12;
  }

  .media-error p,
  .ended-copy,
  .error-copy {
    color: var(--ink-2);
    font-size: 14px;
    line-height: 1.55;
  }

  .error-hint {
    margin-top: 10px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.5;
  }

  .error-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 18px;
  }

  .error-actions :global(.button-paper),
  .error-actions :global(.button-glass),
  .error-actions :global(.button-line) {
    min-height: 40px;
    white-space: nowrap;
  }

  .challenge-link {
    text-decoration: none;
  }

  .challenge-cookie-field {
    display: block;
    margin-top: 18px;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 600;
  }

  .challenge-cookie-input {
    display: flex;
    align-items: center;
    margin-top: 8px;
    padding: 9px 12px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--bg);
  }

  .challenge-cookie-input input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--ink);
    font-family: var(--font-ui);
    font-size: 13px;
  }

  .challenge-cookie-form .error-hint {
    margin-top: 10px;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (max-width: 1200px) {
    .now h1 {
      max-width: calc(100vw - 360px);
      font-size: 20px;
    }

    .now .license {
      display: none;
    }

    .controls {
      right: 16px;
      left: 16px;
    }
  }

  @media (max-width: 760px) {
    .volume-slider {
      display: none;
    }

    .now .license {
      display: none;
    }

    .controls {
      right: 12px;
      bottom: 12px;
      left: 12px;
    }

    .resume-chip {
      bottom: 104px;
      left: 16px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .controls,
    .top,
    .center-play {
      transition: none;
    }

    .spinner {
      animation: none;
      border-color: var(--muted);
    }

    .source-checking {
      animation: none;
      opacity: 1;
    }
  }
</style>
