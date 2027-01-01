import test from "node:test";
import assert from "node:assert/strict";

import { reserveTab } from "../src/lib/open-tab.ts";

function browserWith(click: () => void) {
  const link = { href: "", rel: "", click };
  const tab = {
    opener: {} as unknown,
    closed: false,
    close: () => void (tab.closed = true),
    document: { createElement: () => link, body: { append: () => {} } },
  };
  Object.defineProperty(globalThis, "window", { value: { open: () => tab }, configurable: true });
  return { tab, link };
}

test("the opened page gets no opener and no referrer, and stays open", () => {
  const { tab, link } = browserWith(() => {});
  const reserved = reserveTab();
  assert.equal(reserved?.open("https://jf/"), true);
  reserved?.closeUnused();
  assert.deepEqual([tab.opener, tab.closed], [null, false]);
  assert.deepEqual([link.href, link.rel], ["https://jf/", "noreferrer"]);
});

test("a tab that never opened a page is closed", () => {
  const { tab } = browserWith(() => {});
  reserveTab()?.closeUnused();
  assert.equal(tab.closed, true);
});

test("a tab that cannot open the page is closed", () => {
  const { tab } = browserWith(() => {
    throw new Error("blocked");
  });
  assert.equal(reserveTab()?.open("https://jf/"), false);
  assert.equal(tab.closed, true);
});

test("a tab the person closed is not reported as opened", () => {
  const { tab } = browserWith(() => {});
  const reserved = reserveTab();
  tab.close();
  assert.equal(reserved?.open("https://jf/"), false);
});
