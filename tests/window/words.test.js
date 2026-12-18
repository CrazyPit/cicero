// The texts of the window.

import assert from "node:assert/strict";
import { test } from "node:test";

import { badge, invitation, keyRange, promptHint, sourceNote } from "../../dist/words.js";

test("only the first nine actions have keys", () => {
  assert.deepEqual([0, 8, 9].map(badge), ["⌘1", "⌘9", "·"]);
  assert.deepEqual([0, 1, 2, 12].map(keyRange), ["", "⌘1", "⌘1–2", "⌘1–9"]);
});

test("without actions the window asks for a prompt only", () => {
  assert.equal(invitation(0), "Type a prompt below");
  assert.equal(invitation(8), "Pick ⌘1–8, or type a prompt below");
});

test("the source has its origin and its length", () => {
  assert.equal(sourceNote(" two\nwords ", "selection"), "· from selection · 2w");
  assert.equal(sourceNote("one", "clipboard"), "· from clipboard · 1w");
  assert.equal(sourceNote("typed", "empty"), "· 1w");
  assert.equal(sourceNote("  ", "selection"), "");
});

test("the hint names the keys that work now", () => {
  const hint = (isAnswering, hasOutput, isPromptEmpty) =>
    promptHint({ isAnswering, hasOutput, isPromptEmpty });

  assert.equal(hint(true, true, false), "esc stop");
  assert.equal(hint(false, false, true), "⏎ send · esc close");
  assert.equal(hint(false, true, true), "⏎ paste · ⌘⇧C copy · esc close");
  assert.equal(hint(false, true, false), "⏎ send · ⌘⏎ paste · ⌘⇧C copy · esc close");
});
