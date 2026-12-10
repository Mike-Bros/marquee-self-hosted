import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { isTauri } from "../ipc";

import {
  playerNativeCommand,
  playerNativeOpen,
  type NativePlayerCommand,
  type NativeSessionInfo,
  type NativeTrack,
} from "../api";

export interface NativeStateEvent {
  sessionId: string;
  positionSec: number;
  durationSec: number;
  paused: boolean;
  buffering: boolean;
  ended: boolean;
  volume: number;
  muted: boolean;
}

export interface NativeTracksEvent {
  sessionId: string;
  subtitles: NativeTrack[];
  audio: NativeTrack[];
  defaultSubtitleId: string | null;
  defaultAudioId: string | null;
}

export interface NativeErrorEvent {
  sessionId: string;
  code: "init" | "decode" | "network" | "upstream";
  status: number | null;
}

const EVENT_STATE = "player_native_state";
const EVENT_TRACKS = "player_native_tracks";
const EVENT_ERROR = "player_native_error";

/**
 * One native surface. Rust owns mpv; this class only tracks the sanitized
 * events for one opaque session id and sends typed intents back.
 */
export class NativeSession {
  sessionId = $state<string | null>(null);
  positionSec = $state(0);
  durationSec = $state(0);
  paused = $state(true);
  buffering = $state(false);
  ended = $state(false);
  volume = $state(1);
  muted = $state(false);
  subtitles = $state.raw<NativeTrack[]>([]);
  audio = $state.raw<NativeTrack[]>([]);
  defaultSubtitleId = $state<string | null>(null);
  defaultAudioId = $state<string | null>(null);
  onError: ((error: NativeErrorEvent) => void) | null = null;
  onEnded: (() => void) | null = null;

  private unlisten: UnlistenFn[] = [];
  private generation = 0;

  async open(
    sessionId: string,
    startPositionSec: number | null,
  ): Promise<NativeSessionInfo> {
    const generation = ++this.generation;
    await this.releaseListeners();
    this.reset();
    this.sessionId = sessionId;
    try {
      await this.listenFor(sessionId, generation);
      const info = await playerNativeOpen(sessionId, startPositionSec);
      if (generation === this.generation) this.applyInfo(info);
      return info;
    } catch (error) {
      if (generation === this.generation) {
        await this.releaseListeners();
        this.sessionId = null;
      }
      throw error;
    }
  }

  async command(command: NativePlayerCommand): Promise<void> {
    const sessionId = this.sessionId;
    if (!sessionId) return;
    await playerNativeCommand(sessionId, command);
  }

  async close(sendCommand = true): Promise<void> {
    const sessionId = this.sessionId;
    this.generation += 1;
    await this.releaseListeners();
    this.sessionId = null;
    this.reset();
    if (sendCommand && sessionId) {
      try {
        await playerNativeCommand(sessionId, { action: "close" });
      } catch {
        // The Rust session may already be gone; the surface is still cleared.
      }
    }
  }

  applyInfo(info: NativeSessionInfo): void {
    this.positionSec = info.positionSec;
    this.durationSec = info.durationSec;
    this.paused = info.paused;
    this.subtitles = info.subtitles;
    this.audio = info.audio;
    this.defaultSubtitleId = info.defaultSubtitleId;
    this.defaultAudioId = info.defaultAudioId;
  }

  private applyTracks(payload: NativeTracksEvent): void {
    this.subtitles = payload.subtitles;
    this.audio = payload.audio;
    this.defaultSubtitleId = payload.defaultSubtitleId;
    this.defaultAudioId = payload.defaultAudioId;
  }

  private reset(): void {
    this.positionSec = 0;
    this.durationSec = 0;
    this.paused = true;
    this.buffering = false;
    this.ended = false;
    this.volume = 1;
    this.muted = false;
    this.subtitles = [];
    this.audio = [];
    this.defaultSubtitleId = null;
    this.defaultAudioId = null;
  }

  private async listenFor(sessionId: string, generation: number): Promise<void> {
    // Native events are a desktop shell feature. In web mode there are no
    // Tauri listeners to register; the open command still goes to the
    // server, which answers honestly for a session it cannot serve.
    if (!isTauri()) return;
    const stale = () => generation !== this.generation || this.sessionId !== sessionId;
    const state = await listen<NativeStateEvent>(EVENT_STATE, (event) => {
      if (stale()) return;
      const payload = event.payload;
      this.positionSec = payload.positionSec;
      this.durationSec = payload.durationSec;
      this.paused = payload.paused;
      this.buffering = payload.buffering;
      this.volume = payload.volume;
      this.muted = payload.muted;
      const wasEnded = this.ended;
      this.ended = payload.ended;
      if (payload.ended && !wasEnded) this.onEnded?.();
    });
    const tracks = await listen<NativeTracksEvent>(EVENT_TRACKS, (event) => {
      if (stale()) return;
      this.applyTracks(event.payload);
    });
    const error = await listen<NativeErrorEvent>(EVENT_ERROR, (event) => {
      if (stale()) return;
      this.onError?.(event.payload);
    });
    if (stale()) {
      state();
      tracks();
      error();
      return;
    }
    this.unlisten.push(state, tracks, error);
  }

  private async releaseListeners(): Promise<void> {
    const listeners = this.unlisten;
    this.unlisten = [];
    for (const unlisten of listeners) {
      try {
        unlisten();
      } catch {
        // A listener that is already gone needs no cleanup.
      }
    }
  }
}
