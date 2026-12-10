import { isPrivatePackHost } from "./aether";

/**
 * Fork registry URL helpers. Rust owns the fetch, the static all.ts parse,
 * validation, storage and playback plans. The WebView never runs registry
 * code and never opens a registry link directly.
 */

export function validateForkRegistrySource(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return "Enter the fork registry URL.";
  if (trimmed.length > 2048) return "That fork registry URL is too long.";
  if (/[\s\u0000-\u001F\u007F]/.test(trimmed)) {
    return "A fork registry URL cannot contain spaces or control characters.";
  }
  let url: URL;
  try {
    url = new URL(trimmed);
  } catch {
    return "That fork registry URL is not valid. Paste the full https repo or npm link.";
  }
  if (url.protocol !== "https:") return "A fork registry URL must use https.";
  if (url.username.length > 0 || url.password.length > 0) {
    return "A fork registry URL cannot include a username or password.";
  }
  if (url.port.length > 0) {
    return "A fork registry URL must use the default https port.";
  }
  const host = url.hostname.trim().toLowerCase().replace(/\.$/, "");
  if (host.length === 0) return "A fork registry URL needs a host.";
  if (isPrivatePackHost(host)) {
    return "That fork host is private. Registries must live on a public host.";
  }
  if (host === "github.com") {
    const parts = url.pathname.split("/").filter((part) => part.length > 0);
    if (parts.length < 2) return "That repo URL needs an owner and a repo name.";
    return null;
  }
  if (host === "www.npmjs.com" || host === "registry.npmjs.org") {
    const parts = url.pathname.split("/").filter((part) => part.length > 0);
    const withoutPackage = parts[0] === "package" ? parts.slice(1) : parts;
    if (withoutPackage.length === 0) return "That npm URL needs a package name.";
    return null;
  }
  return "That registry host is not supported. Use a github.com repo or an npm package URL.";
}
