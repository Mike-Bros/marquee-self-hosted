import { ApiCallError, extensionOpen, type PstreamPickerStream } from "./api";
import { hasBackend } from "./ipc";

export function pstreamQualityLabel(item: PstreamPickerStream): string {
  const kind = item.kind.toUpperCase();
  return `${kind} Stream ${item.streamIndex + 1}`;
}

export function pstreamHasSubtitles(item: PstreamPickerStream): boolean {
  return item.hasCaptions && item.captions.length > 0;
}

export function pstreamNeedsProxyLabel(item: PstreamPickerStream): boolean {
  return item.needsProxy;
}

export function isPublicHttpsUrl(raw: string): boolean {
  let url: URL;
  try {
    url = new URL(raw.trim());
  } catch {
    return false;
  }
  if (url.protocol !== "https:") return false;
  if (url.username.length > 0 || url.password.length > 0) return false;
  if (url.port.length > 0) return false;
  const host = url.hostname.trim().toLowerCase();
  if (host.length === 0) return false;
  if (host === "localhost" || host.endsWith(".localhost")) return false;
  return true;
}

export async function openPstreamExternalUrl(
  extensionId: string,
  rawUrl: string,
): Promise<{ url: string; displayHost: string }> {
  const trimmed = rawUrl.trim();
  if (!isPublicHttpsUrl(trimmed)) {
    throw new ApiCallError({
      code: "EXT_INVALID",
      message: "That source link is not a public https link. It was not opened.",
      diagnosticsId: "pstream-handoff",
    });
  }
  if (!hasBackend()) {
    const opened = window.open(trimmed, "_blank", "noopener,noreferrer");
    if (!opened) {
      throw new ApiCallError({
        code: "OPENER_ERROR",
        message: "The browser blocked the new tab. Allow pop-ups and try again.",
        diagnosticsId: "browser-preview",
      });
    }
    try {
      opened.opener = null;
    } catch {
      // Cross origin windows may refuse the assignment. The tab is open.
    }
    let displayHost = "the source service";
    try {
      displayHost = new URL(trimmed).hostname;
    } catch {
      // Keep the fallback host. Rust validates on desktop.
    }
    return { url: trimmed, displayHost };
  }
  return extensionOpen(extensionId, trimmed);
}
