import test from "node:test";
import assert from "node:assert/strict";

import { backdropUrl, posterUrl, thumbUrl } from "../src/lib/data/tmdb.ts";

test("same-origin media artwork passes through every URL helper unchanged", () => {
  const paths = [
    "/media/jf_1/Items/movie-1/Images/Primary",
    "/media/px_1/library/metadata/1001/thumb",
    "/media/jf_1/Items/episode-2/Images/Primary?tag=abc",
  ];
  for (const path of paths) {
    assert.equal(posterUrl(path), path);
    assert.equal(backdropUrl(path), path);
    assert.equal(thumbUrl(path), path);
  }
});

test("a TMDB path keeps its size prefix", () => {
  assert.equal(
    posterUrl("/abc123.jpg"),
    "https://image.tmdb.org/t/p/w342/abc123.jpg",
  );
});

test("an absolute artwork URL passes through unchanged", () => {
  const url = "https://example.com/artwork.jpg";
  assert.equal(posterUrl(url), url);
  assert.equal(backdropUrl(url), url);
  assert.equal(thumbUrl(url), url);
});

test("an empty artwork path stays empty", () => {
  assert.equal(posterUrl(""), "");
  assert.equal(backdropUrl(""), "");
  assert.equal(thumbUrl(""), "");
});
