// The settings view: a list of the actions and an editor for one of them.

import * as backend from "./backend.js";
import { Draft } from "./draft.js";
import { actionButton, find } from "./page.js";
import * as rewrite from "./rewrite.js";
import { badge } from "./words.js";

let draft = null;
/** Esc with unsaved changes warns first. A system dialog does not open in this kind of window. */
let isWarned = false;

export const isOpen = () => document.body.dataset.view === "settings";

export async function open() {
  if (rewrite.now().isAnswering) {
    return;
  }
  say("");
  // Changes from before are still here when the hotkey took the user away from them.
  if (!draft?.isChanged) {
    try {
      draft = new Draft(await backend.getActions());
    } catch (error) {
      draft = new Draft([]);
      say(error);
    }
  }
  document.body.dataset.view = "settings";
  render();
}

/** Shows the main view and keeps the changes for later. */
export function hide() {
  document.body.dataset.view = "main";
}

/** Closes the settings. With unsaved changes only the second time. */
export function leave() {
  if (draft.isChanged && !isWarned) {
    say("Not saved. Once more to throw the changes away.");
    isWarned = true;
    return;
  }
  discard();
}

function discard() {
  draft = null;
  hide();
}

async function save() {
  try {
    await backend.saveActions(draft.tidy());
  } catch (error) {
    say(error);
    return;
  }
  discard();
  await rewrite.loadActions();
}

function say(text) {
  find("settings-message").textContent = String(text);
  find("settings-message").title = String(text);
  isWarned = false;
}

function change(work) {
  work(draft);
  say("");
  render();
}

function render() {
  renderList();
  const action = draft.current;
  find("editor").hidden = !action;
  find("editor-empty").hidden = Boolean(action);
  for (const field of ["name", "id", "prompt"]) {
    const input = find(`edit-${field}`);
    // Writing the same text again would move the cursor to the end.
    if (action && input.value !== action[field]) {
      input.value = action[field];
    }
  }
}

function renderList() {
  const buttons = draft.actions.map(({ name }, index) =>
    actionButton(badge(index), name || "(no name)", index === draft.selected, () => {
      draft.selected = index;
      render();
    }),
  );
  find("settings-actions").replaceChildren(...buttons);
  find("settings-count").textContent = String(draft.actions.length);
}

export function start() {
  for (const field of ["name", "id", "prompt"]) {
    const input = find(`edit-${field}`);
    input.addEventListener("input", () => change((edited) => edited.edit({ [field]: input.value })));
  }
  find("settings-open").addEventListener("click", open);
  find("settings-close").addEventListener("click", leave);
  find("settings-cancel").addEventListener("click", discard);
  find("settings-save").addEventListener("click", save);
  find("action-add").addEventListener("click", () => change((edited) => edited.add()));
  find("action-remove").addEventListener("click", () => change((edited) => edited.remove()));
}
