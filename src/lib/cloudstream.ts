import type { ExtensionInfo } from "./api";

/**
 * Small CloudStream plugins.json helpers. Rust owns list fetch, row
 * validation, mapping to disabled packages and playback plans. The WebView
 * never runs a .cs3 or .jar file and never opens a plugins link directly.
 * Handoff uses extension_open on desktop.
 */

export function validateCloudstreamSource(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return "Enter the plugins list URL.";
  if (trimmed.length > 2048) return "That plugins list URL is too long.";
  if (/[\s\u0000-\u001F\u007F]/.test(trimmed)) {
    return "A plugins list URL cannot contain spaces or control characters.";
  }
  let url: URL;
  try {
    url = new URL(trimmed);
  } catch {
    return "That plugins list URL is not valid. Paste the full https plugins.json link.";
  }
  if (url.protocol !== "https:") return "A plugins list URL must use https.";
  if (url.username.length > 0 || url.password.length > 0) {
    return "A plugins list URL cannot include a username or password.";
  }
  if (url.port.length > 0) {
    return "A plugins list URL must use the default https port.";
  }
  const host = url.hostname.trim().toLowerCase().replace(/\.$/, "");
  if (host.length === 0) return "A plugins list URL needs a host.";
  if (isPrivateCloudstreamHost(host)) {
    return "That plugins host is private. Lists must live on a public host.";
  }
  return null;
}

export function isCloudstreamExtension(extension: ExtensionInfo): boolean {
  return extension.id.startsWith("app.marquee.cloudstream-");
}

export function isPrivateCloudstreamHost(rawHost: string): boolean {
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
