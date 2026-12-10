<script lang="ts">
  import type { IconName } from "../icons";

  let {
    name,
    size = 24,
    strokeWidth = 1.5,
    label,
    className = "",
  }: {
    name: IconName;
    size?: number;
    strokeWidth?: number;
    label?: string;
    className?: string;
  } = $props();
</script>

<svg
  class={className}
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : true}
  focusable="false"
>
  {#if name === "marquee"}
    <rect x="3" y="5" width="18" height="14" rx="2" />
    <path d="M3 9h18M7 5v4M12 5v4M17 5v4M7 19v-4M12 19v-4M17 19v-4" />
  {:else if name === "home"}
    <path d="M3 10.5 12 3l9 7.5" />
    <path d="M5 9.5V21h14V9.5" />
    <path d="M9.5 21v-6h5v6" />
  {:else if name === "film"}
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <path d="M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4" />
  {:else if name === "tv"}
    <rect x="3" y="6" width="18" height="12" rx="2" />
    <path d="M8 21h8M12 18v3" />
  {:else if name === "sparkles"}
    <path d="m12 3 1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3Z" />
    <path d="m19 16 .8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8L19 16Z" />
  {:else if name === "bookmark"}
    <path d="M6 3h12v18l-6-4-6 4V3Z" />
  {:else if name === "clock"}
    <circle cx="12" cy="12" r="9" />
    <path d="M12 7v5l3.5 2" />
  {:else if name === "calendar"}
    <rect x="3" y="5" width="18" height="16" rx="2" />
    <path d="M8 3v4M16 3v4M3 10h18" />
    <path d="M8 14h.01M12 14h.01M16 14h.01M8 18h.01M12 18h.01" />
  {:else if name === "settings"}
    <circle cx="12" cy="12" r="3" />
    <path
      d="M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-1.87-.34 1.7 1.7 0 0 0-1.03 1.56V21a2 2 0 1 1-4 0v-.09a1.7 1.7 0 0 0-1.11-1.56 1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.7 1.7 0 0 0 .34-1.87 1.7 1.7 0 0 0-1.56-1.03H3a2 2 0 1 1 0-4h.09A1.7 1.7 0 0 0 4.65 9a1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.7 1.7 0 0 0 9 4.64h.01A1.7 1.7 0 0 0 10 3.09V3a2 2 0 1 1 4 0v.09a1.7 1.7 0 0 0 1.03 1.56 1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.7 1.7 0 0 0-.34 1.87V9c.23.62.8 1.02 1.46 1.03H21a2 2 0 1 1 0 4h-.09A1.7 1.7 0 0 0 19.4 15Z"
    />
  {:else if name === "help"}
    <circle cx="12" cy="12" r="9" />
    <path d="M9.1 9a3 3 0 0 1 5.83 1c0 2-3 2-3 4" />
    <path d="M12 17h.01" />
  {:else if name === "search"}
    <circle cx="11" cy="11" r="7" />
    <path d="m20 20-3.6-3.6" />
  {:else if name === "play"}
    <path d="M8 5.5v13l10.5-6.5L8 5.5Z" fill="currentColor" />
  {:else if name === "pause"}
    <rect x="7" y="5" width="3.5" height="14" rx="1" fill="currentColor" stroke="none" />
    <rect x="13.5" y="5" width="3.5" height="14" rx="1" fill="currentColor" stroke="none" />
  {:else if name === "rewind-10"}
    <path d="M4 4v6h6" />
    <path d="M4.5 10a8 8 0 1 1 1.2 6.5" />
  {:else if name === "forward-10"}
    <path d="M20 4v6h-6" />
    <path d="M19.5 10a8 8 0 1 0-1.2 6.5" />
  {:else if name === "volume"}
    <path d="M4 9v6h4l5 4V5L8 9H4Z" />
    <path d="M16 8.5a5 5 0 0 1 0 7M18.5 6a8.5 8.5 0 0 1 0 12" />
  {:else if name === "volume-muted"}
    <path d="M4 9v6h4l5 4V5L8 9H4Z" />
    <path d="m16 9 5 6M21 9l-5 6" />
  {:else if name === "subtitles"}
    <rect x="3" y="5" width="18" height="14" rx="2" />
    <path d="M7 10h3M12 10h5M7 14h5M14 14h3" />
  {:else if name === "pip"}
    <rect x="3" y="5" width="18" height="14" rx="2" />
    <rect x="12" y="11" width="7" height="6" rx="1" />
  {:else if name === "fullscreen"}
    <path d="M8 3H3v5M16 3h5v5M21 16v5h-5M3 16v5h5" />
  {:else if name === "fullscreen-exit"}
    <path d="M3 8h5V3M21 8h-5V3M16 21v-5h5M8 21v-5H3" />
  {:else if name === "check"}
    <path d="m5 12.5 4.5 4.5L19 7" />
  {:else if name === "minus"}
    <path d="M5 12h14" />
  {:else if name === "maximize"}
    <rect x="5" y="5" width="14" height="14" />
  {:else if name === "restore"}
    <path d="M8 8V4h12v12h-4" />
    <rect x="4" y="8" width="12" height="12" />
  {:else if name === "close"}
    <path d="m6 6 12 12M18 6 6 18" />
  {:else if name === "plus"}
    <path d="M12 5v14M5 12h14" />
  {:else if name === "chevron-left"}
    <path d="m14.5 6-6 6 6 6" />
  {:else if name === "chevron-right"}
    <path d="m9.5 6 6 6-6 6" />
  {:else if name === "arrow-left"}
    <path d="M19 12H5M11 6l-6 6 6 6" />
  {:else if name === "arrow-right"}
    <path d="M5 12h14M13 6l6 6-6 6" />
  {:else if name === "info"}
    <circle cx="12" cy="12" r="9" />
    <path d="M12 11v5M12 8h.01" />
  {:else if name === "alert"}
    <path d="M12 3 2.8 20h18.4L12 3Z" />
    <path d="M12 9v5M12 17h.01" />
  {:else if name === "trash"}
    <path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" />
    <path d="M10 11v6M14 11v6" />
  {:else if name === "moon"}
    <path d="M20 15.5A8.5 8.5 0 0 1 8.5 4 8.5 8.5 0 1 0 20 15.5Z" />
  {:else if name === "globe"}
    <circle cx="12" cy="12" r="9" />
    <path d="M3 12h18" />
    <path d="M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18" />
  {:else if name === "key"}
    <circle cx="8" cy="15" r="3" />
    <path d="m10.5 12.5 9-9M17 4h3v3M14.5 6.5 17 9" />
  {:else if name === "server"}
    <rect x="3" y="4" width="18" height="7" rx="2" />
    <rect x="3" y="13" width="18" height="7" rx="2" />
    <path d="M7 7.5h.01M7 16.5h.01" />
  {:else if name === "layers"}
    <path d="m12 3 9 5-9 5-9-5 9-5Z" />
    <path d="m3 13 9 5 9-5" />
    <path d="m3 17.5 9 5 9-5" />
  {:else if name === "external"}
    <path d="M14 4h6v6" />
    <path d="M20 4 11 13" />
    <path d="M18 13v5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h5" />
  {:else if name === "refresh"}
    <path d="M20 11a8 8 0 0 0-14-4L3 10" />
    <path d="M3 5v5h5" />
    <path d="M4 13a8 8 0 0 0 14 4l3-3" />
    <path d="M21 19v-5h-5" />
  {:else if name === "download"}
    <path d="M12 3v12" />
    <path d="m7 10 5 5 5-5" />
    <path d="M4 21h16" />
  {/if}
</svg>
