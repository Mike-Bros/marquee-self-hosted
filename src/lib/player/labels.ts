import type {
  PlaybackDecoder,
  PlaybackFormatHint,
  PstreamPickerStream,
} from "../api";

export type SourcePlayLabel =
  | "Plays here"
  | "Plays in native player"
  | "May not play";

type StreamEvidence = Pick<PstreamPickerStream, "verifyState"> & {
  decoder?: PlaybackDecoder;
  format?: PlaybackFormatHint;
};

/**
 * One label from the same evidence the plan uses. A native route is certain.
 * A web route only promises a play when the container and both codecs were
 * actually read; a declared-only row may still fail in the HTML5 player.
 */
export function sourcePlayLabel(stream: StreamEvidence): SourcePlayLabel {
  if (stream.decoder === "native") return "Plays in native player";
  const format = stream.format;
  if (
    stream.decoder === "web" &&
    format?.confidence === "known" &&
    format.container !== null &&
    format.videoCodec !== null &&
    format.audioCodec !== null
  ) {
    return "Plays here";
  }
  return "May not play";
}

export function sourcePlayTitle(stream: StreamEvidence): string {
  switch (sourcePlayLabel(stream)) {
    case "Plays here":
      return "The built-in player can decode this format.";
    case "Plays in native player":
      return "This format opens in the native player.";
    default:
      return "The format was not identified. It may still play.";
  }
}

const HINT_NAMES: Record<string, string> = {
  mpegts: "MPEG-TS",
  mpeg2: "MPEG-2",
  eac3: "E-AC3",
};

/** "MKV, HEVC, AC3" from the closed hint vocabulary. Empty when unknown. */
export function formatHintText(format?: PlaybackFormatHint): string {
  if (!format) return "";
  return [format.container, format.videoCodec, format.audioCodec]
    .filter((part): part is string => Boolean(part))
    .map((part) => HINT_NAMES[part] ?? part.toUpperCase())
    .join(", ");
}

/** The container tag on a row, with the declared kind as fallback. */
export function formatContainerLabel(
  format?: PlaybackFormatHint,
  fallback = "",
): string {
  const container = format?.container ?? fallback;
  if (!container) return "";
  return HINT_NAMES[container] ?? container.toUpperCase();
}
