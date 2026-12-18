// Editing the quick actions.

import assert from "node:assert/strict";
import { test } from "node:test";

import { Draft } from "../../dist/draft.js";

const action = (id) => ({ id, name: id.toUpperCase(), prompt: "" });

test("a new action has an id of its own", () => {
  const draft = new Draft([action("new"), action("new-2")]);

  draft.add();

  assert.equal(draft.current.id, "new-3");
  assert.equal(draft.isChanged, true);
});

test("the actions it was made from stay as they are", () => {
  const actions = [action("a")];
  const draft = new Draft(actions);
  assert.equal(draft.isChanged, false);

  draft.edit({ name: "Other" });

  assert.equal(draft.current.name, "Other");
  assert.equal(actions[0].name, "A");
});

test("after a removal the next action is in the editor, and in the end none", () => {
  const draft = new Draft([action("a"), action("b")]);

  draft.remove();
  assert.equal(draft.current.id, "b");
  draft.remove();
  assert.equal(draft.current, undefined);
});

test("what is saved has no stray spaces and always a name", () => {
  const draft = new Draft([{ id: " a ", name: " ", prompt: " keep " }]);

  assert.deepEqual(draft.tidy(), [{ id: "a", name: "a", prompt: " keep " }]);
});
