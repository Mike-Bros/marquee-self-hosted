import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
  arch: string;
  demo: boolean;
}

interface IpcMap {
  app_info: { args: Record<string, never>; result: AppInfo };
}

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Web mode for the self-hosted build: the frontend is served by the sibling
 * server, so every command goes to the same origin. There is no desktop
 * shell in this deployment.
 */
export const isWebBackend = (): boolean =>
  typeof window !== "undefined" && !isTauri();

/** True when a command can reach a backend: the desktop shell or the web server. */
export const hasBackend = (): boolean => isTauri() || isWebBackend();

export interface InvokeErrorEnvelope {
  code: string;
  message: string;
  diagnosticsId: string;
  retryAfterSec?: number;
  externalUrl?: string;
}

function isInvokeErrorEnvelope(value: unknown): value is InvokeErrorEnvelope {
  if (typeof value !== "object" || value === null) return false;
  const record = value as Record<string, unknown>;
  return (
    typeof record.code === "string" &&
    typeof record.message === "string" &&
    typeof record.diagnosticsId === "string"
  );
}

function codeForStatus(status: number): string {
  switch (status) {
    case 400:
      return "VALIDATION";
    case 401:
      return "UNAUTHORIZED";
    case 404:
      return "NOT_FOUND";
    case 501:
      return "NOT_IMPLEMENTED";
    case 503:
      return "DB_BUSY";
    default:
      return "INTERNAL";
  }
}

/**
 * One command transport. In the desktop shell this is the Tauri bridge. In
 * web mode it posts `{ command, args }` to the same origin `/api/invoke`
 * endpoint and throws the server error envelope unchanged, so the caller
 * normalizes it to the shared ApiCallError. A missing backend surfaces as
 * an INTERNAL envelope instead of demo data. No credential is added here:
 * the front proxy signs the user in and adds its proof before the request
 * reaches the app server.
 */
export async function invokeCommand<T>(
  command: string,
  args: Record<string, unknown>,
): Promise<T> {
  if (isTauri()) {
    return invoke<T>(command, args);
  }

  let response: Response;
  try {
    response = await fetch("/api/invoke", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ command, args }),
    });
  } catch {
    throw {
      code: "NETWORK_OFFLINE",
      message:
        "The server could not be reached. Check that Marquee Self-Hosted is running, then try again.",
      diagnosticsId: "web-transport",
    } satisfies InvokeErrorEnvelope;
  }

  const text = await response.text();
  let body: unknown = null;
  if (text.length > 0) {
    try {
      body = JSON.parse(text) as unknown;
    } catch {
      body = null;
    }
  }

  if (!response.ok) {
    if (isInvokeErrorEnvelope(body)) {
      throw body;
    }
    throw {
      code: codeForStatus(response.status),
      message: `The server answered HTTP ${response.status} without a usable error detail.`,
      diagnosticsId: "web-transport",
    } satisfies InvokeErrorEnvelope;
  }

  return body as T;
}

export async function ipc<K extends keyof IpcMap>(
  command: K,
  args: IpcMap[K]["args"],
): Promise<IpcMap[K]["result"]> {
  return invokeCommand<IpcMap[K]["result"]>(command, args);
}

const previewInfo: AppInfo = {
  name: "Marquee",
  version: __APP_VERSION__,
  platform: "browser preview",
  arch: "web",
  demo: true,
};

export async function getAppInfo(): Promise<AppInfo> {
  if (!hasBackend()) return previewInfo;
  return ipc("app_info", {});
}
