import test from "node:test";
import assert from "node:assert/strict";

import { mediaDemoNotice } from "../src/lib/media-demo.ts";

test("a real media server item carries no demo or preview notice", () => {
  for (const provider of ["jellyfin", "plex"] as const) {
    for (const surface of ["library", "detail"] as const) {
      assert.equal(
        mediaDemoNotice(provider, surface, true),
        null,
        `${provider} ${surface} beside a connected real server must not be labelled demo`,
      );
    }
  }
});

test("the sample media catalogue stays clearly labelled", () => {
  const library = mediaDemoNotice("jellyfin", "library", false);
  assert.equal(library?.title, "Preview data");
  assert.match(library?.body ?? "", /sample Jellyfin library/);

  const detail = mediaDemoNotice("plex", "detail", false);
  assert.equal(detail?.title, "Preview data");
  assert.match(detail?.body ?? "", /sample from the browser preview/);
  assert.match(detail?.playbackNote ?? "", /sample clip/);
});
