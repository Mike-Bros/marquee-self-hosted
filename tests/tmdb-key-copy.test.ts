import test from "node:test";
import assert from "node:assert/strict";

import {
  clearKeyMessage,
  keyResultAnnouncement,
  saveKeyMessage,
} from "../src/lib/tmdb-key-copy.ts";

const keyAvailable = { keyPresent: true, keyKind: "api_key", demoMode: false };
const noKey = { keyPresent: false, keyKind: "none", demoMode: true };

test("a cleared caller key does not claim the demo catalogue when a deployment key remains", () => {
  assert.equal(
    clearKeyMessage(keyAvailable),
    "Key cleared. Live TMDB data stays available from the deployment key.",
  );
  assert.equal(clearKeyMessage(noKey), "Key cleared. Using the demo catalogue.");
});

test("a saved key reports live data, and an unusable one keeps the warning", () => {
  assert.equal(saveKeyMessage(keyAvailable), "Key saved. Live data is now on.");
  assert.match(saveKeyMessage(noKey), /not usable yet/);
});

test("the announcement follows the result instead of the action", () => {
  assert.equal(keyResultAnnouncement(keyAvailable), "Live TMDB data is available.");
  assert.equal(keyResultAnnouncement(noKey), "Using the demo catalogue.");
  assert.equal(
    keyResultAnnouncement({ keyPresent: false, keyKind: "none", demoMode: false }),
    "TMDB key is not set.",
  );
});
