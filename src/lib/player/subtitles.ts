/**
 * Jellyfin converts ASS/SSA captions to WebVTT but keeps the ASS override
 * blocks in the cue text, so a cue can read "{\i1}Hello{\i0}". A browser shows
 * those blocks literally. This rewrites the display copy of a VTT document:
 * italic, bold and underline overrides become WebVTT tags and every other
 * override (position, colour, size, fade and the rest) is dropped.
 *
 * The player only uses the result for the blob URL it owns. The caption body
 * from the server is never modified.
 */

const TIMESTAMP_LINE =
  /^\s*(?:\d{1,3}:)?\d{1,2}:\d{2}\.\d{3}\s+-->/;

const OVERRIDE_BLOCK = /\{([^{}]*)\}/g;

export function sanitizeVtt(input: string): string {
  const text = input.replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n");
  return text
    .split(/\n{2,}/)
    .map((block) => {
      const lines = block.split("\n");
      const timestamp = lines.findIndex((line) => TIMESTAMP_LINE.test(line));
      if (timestamp === -1) return block;
      const cue = sanitizeCueText(lines.slice(timestamp + 1).join("\n"));
      return [...lines.slice(0, timestamp + 1), ...cue.split("\n")].join("\n");
    })
    .join("\n\n");
}

export function sanitizeCueText(input: string): string {
  const open: string[] = [];

  function openTag(tag: string): string {
    if (open.includes(tag)) return "";
    open.push(tag);
    return `<${tag}>`;
  }

  function closeTag(tag: string): string {
    const index = open.lastIndexOf(tag);
    if (index === -1) return "";
    let tags = "";
    // Close inner tags first so the cue never emits crossing markup.
    while (open.length > index) {
      const current = open.pop();
      if (current) tags += `</${current}>`;
    }
    return tags;
  }

  function resetStyles(): string {
    let tags = "";
    while (open.length > 0) {
      const current = open.pop();
      if (current) tags += `</${current}>`;
    }
    return tags;
  }

  let output = input.replace(OVERRIDE_BLOCK, (_block, body: string) => {
    let tags = "";
    for (const part of body.split("\\")) {
      const command = part.trim();
      if (command.length === 0) continue;
      const style = /^([ibu])([01])$/i.exec(command);
      if (style) {
        const letter = (style[1] ?? "").toLowerCase();
        const tag = letter === "i" ? "i" : letter === "b" ? "b" : "u";
        const on = style[2] === "1";
        tags += on ? openTag(tag) : closeTag(tag);
        continue;
      }
      if (/^r/i.test(command)) {
        tags += resetStyles();
      }
      // Every other override carries no readable text.
    }
    return tags;
  });

  // A cue can end while a style is still open. Close it before WebVTT does.
  output += resetStyles();
  // ASS line breaks survive the conversion as literal markers.
  return output.replace(/\\[Nn]/g, "\n");
}
