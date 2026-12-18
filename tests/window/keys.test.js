// What each key does in each state of the window.

import assert from "node:assert/strict";
import { test } from "node:test";

import { wish } from "../../dist/keys.js";

const idle = {
  isInSettings: false,
  isAnswering: false,
  hasOutput: false,
  isInPrompt: true,
  isPromptEmpty: true,
};
const answered = { ...idle, hasOutput: true };
const answering = { ...answered, isAnswering: true };
const inSettings = { ...answered, isInSettings: true, isInPrompt: false };

const name = (press, now) => wish(press, now)?.name ?? null;
const command = { metaKey: true };

test("Esc stops an answer first and closes the window after that", () => {
  const esc = { key: "Escape" };

  assert.equal(name(esc, answering), "stop");
  assert.equal(name(esc, { ...answering, isInPrompt: false }), "stop");
  assert.equal(name(esc, answered), "close");
  assert.equal(name(esc, inSettings), "leaveSettings");
});

test("Enter sends a prompt, and pastes when there is none", () => {
  const enter = { key: "Enter" };

  assert.equal(name(enter, { ...answered, isPromptEmpty: false }), "ask");
  assert.equal(name(enter, answered), "paste");
  assert.equal(name(enter, idle), "nothing");
  assert.equal(name(enter, { ...answering, isPromptEmpty: false }), "nothing");
  assert.equal(name(enter, { ...answered, isInPrompt: false }), null);
  assert.equal(name(enter, inSettings), null);
  assert.equal(name({ ...enter, shiftKey: true }, answered), null);
});

test("the Enter that picks a word of an input method sends nothing", () => {
  const typed = { ...idle, isPromptEmpty: false };

  assert.equal(name({ key: "Enter", isComposing: true }, typed), null);
  assert.equal(name({ key: "Enter", keyCode: 229 }, typed), null);
  assert.equal(name({ key: "Escape", isComposing: true }, typed), null);
});

test("an answer is not pasted or copied while it is still coming", () => {
  const paste = { ...command, key: "Enter" };
  const copy = { ...command, shiftKey: true, key: "C" };

  assert.deepEqual(
    [answered, answering, idle].map((now) => name(paste, now)),
    ["paste", null, null],
  );
  assert.deepEqual(
    [answered, answering, idle].map((now) => name(copy, now)),
    ["copy", null, null],
  );
  assert.equal(name({ ...command, key: "c" }, answered), null);
});

test("the numbers run the actions, but not in the settings", () => {
  assert.deepEqual(wish({ ...command, key: "1" }, idle), { name: "run", index: 0 });
  assert.deepEqual(wish({ ...command, key: "9" }, idle), { name: "run", index: 8 });
  assert.equal(name({ ...command, key: "0" }, idle), null);
  assert.equal(name({ key: "1" }, idle), null);
  assert.equal(name({ ...command, altKey: true, key: "1" }, idle), null);
  assert.equal(name({ ...command, key: "1" }, inSettings), null);
});

test("⌘, opens the settings and leaves them", () => {
  assert.equal(name({ ...command, key: "," }, idle), "openSettings");
  assert.equal(name({ ...command, key: "," }, inSettings), "leaveSettings");
});
