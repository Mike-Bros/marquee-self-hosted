import type { AetherMeta, ExtensionInfo } from "./api";

/**
 * Small Aether pack helpers. Rust owns pack fetch, validation, storage and
 * playback plans. The WebView never supplies a playback URL and never opens a
 * pack link directly. Handoff uses extension_open on desktop.
 */

export function validateAetherPackSource(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return "Enter the pack URL.";
  if (trimmed.length > 2048) return "That pack URL is too long.";
  if (/[\s\u0000-\u001F\u007F]/.test(trimmed)) {
    return "A pack URL cannot contain spaces or control characters.";
  }
  let url: URL;
  try {
    url = new URL(trimmed);
  } catch {
    return "That pack URL is not valid. Paste the full https pack link.";
  }
  if (url.protocol !== "https:") return "A pack URL must use https.";
  if (url.username.length > 0 || url.password.length > 0) {
    return "A pack URL cannot include a username or password.";
  }
  if (url.port.length > 0) {
    return "A pack URL must use the default https port.";
  }
  const host = url.hostname.trim().toLowerCase().replace(/\.$/, "");
  if (host.length === 0) return "A pack URL needs a host.";
  if (isPrivatePackHost(host)) {
    return "That pack host is private. Packs must live on a public host.";
  }
  return null;
}

export function isAetherExtension(extension: ExtensionInfo): boolean {
  if (extension.aether) return true;
  return extension.id.startsWith("app.marquee.aether-");
}

export function aetherSourceLabel(extension: ExtensionInfo): string {
  return isAetherExtension(extension) ? "Aether" : "P-Stream";
}

export function aetherMarks(meta: AetherMeta | null | undefined): string[] {
  if (!meta) return [];
  const marks: string[] = [];
  if (meta.fourK) marks.push("4K");
  if (meta.dualAudio) marks.push("Dual audio");
  if (meta.subtitles) marks.push("Subs");
  marks.push(meta.ads ? "Ads" : "Ad free");
  return marks;
}

export function isPrivatePackHost(rawHost: string): boolean {
  const host = rawHost.trim().toLowerCase();
  if (
    host === "localhost" ||
    host.endsWith(".localhost") ||
    host === "local" ||
    host.endsWith(".local")
  ) {
    return true;
  }
  if (host === "[::1]" || host === "::1") return true;
  if (/^127\./.test(host)) return true;
  if (/^10\./.test(host)) return true;
  if (/^192\.168\./.test(host)) return true;
  if (/^169\.254\./.test(host)) return true;
  if (/^172\.(1[6-9]|2\d|3[01])\./.test(host)) return true;
  if (/^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\./.test(host)) return true;
  if (!host.includes(".")) return true;
  return false;
}
