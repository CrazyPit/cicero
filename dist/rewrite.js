// The main view: the source, the prompt and the answer.

import * as backend from "./backend.js";
import { actionButton, find } from "./page.js";
import * as status from "./status.js";
import { badge, invitation, keyRange, promptHint, sourceNote } from "./words.js";

const source = find("source");
const prompt = find("prompt");
const output = find("output");

let actions = [];
let activeId = null;
let origin = "empty";
let isAnswering = false;
let answer = "";
/** Goes up with every question. Events of an earlier one still arrive after it was stopped. */
let question = 0;

/** What the keys depend on. */
export const now = () => ({
  isAnswering,
  hasOutput: answer !== "",
  isInPrompt: document.activeElement === prompt,
  isPromptEmpty: prompt.value.trim() === "",
});

export async function loadActions() {
  try {
    actions = await backend.getActions();
  } catch (error) {
    status.failed(error);
  }
  render();
}

/** Takes the text the hotkey found, if there is a new one. */
export async function takeCaptured() {
  let captured = null;
  try {
    captured = await backend.takeCaptured();
  } catch (error) {
    status.failed(error);
  }
  if (!captured) {
    return;
  }
  // Rust has stopped the answer to the text before.
  question += 1;
  isAnswering = false;
  answer = "";
  activeId = null;
  source.value = captured.text;
  origin = captured.origin;
  prompt.value = "";
  status.clear();
  status.setProblems("selection", captured.problem ? [captured.problem] : []);
  render();
  // Without a text to work on, the user writes that first.
  (captured.text.trim() ? prompt : source).focus();
}

/** Runs a quick action, by its place in the list. */
export function run(index) {
  const action = actions[index];
  if (!action || isAnswering) {
    return;
  }
  prompt.value = action.prompt;
  activeId = action.id;
  send();
}

/** Asks what the user typed. */
export function ask() {
  activeId = null;
  send();
}

async function send() {
  question += 1;
  const asked = question;
  isAnswering = true;
  answer = "";
  status.waiting("thinking…");
  render();
  try {
    await backend.ask(asked, prompt.value.trim(), source.value);
  } catch (error) {
    if (asked === question) {
      finish();
      status.failed(error);
    }
  }
}

/** Handles one event of an answer. `src/commands.rs` has their form. */
function receive(event) {
  if (event.question !== question || !isAnswering) {
    return;
  }
  if (event.type === "chunk") {
    if (answer === "") {
      status.busy("writing…");
    }
    answer += event.text;
    render();
    output.scrollTop = output.scrollHeight;
  } else if (event.type === "retrying") {
    status.busy(`trying again: ${event.reason}`);
  } else {
    finish();
    end(event);
  }
}

function end({ type, message }) {
  if (type === "error") {
    status.failed(message);
  } else if (type === "done" && answer === "") {
    status.failed("the answer is empty");
  } else if (type === "done") {
    prompt.value = "";
    render();
  }
}

function finish() {
  isAnswering = false;
  status.clear();
  render();
  prompt.focus();
}

export const stop = () => attempt(backend.stop);
export const close = () => attempt(backend.close);
export const paste = () => attempt(() => backend.paste(answer));
export const copy = () =>
  attempt(async () => {
    await backend.copy(answer);
    status.flash("copied");
  });

async function attempt(work) {
  try {
    await work();
  } catch (error) {
    status.failed(error);
  }
}

function render() {
  const buttons = actions.map(({ id, name }, index) =>
    actionButton(badge(index), name, id === activeId, () => run(index)),
  );
  find("actions").replaceChildren(...buttons);
  find("key-range").textContent = keyRange(actions.length);
  find("output-action").textContent = actions.find(({ id }) => id === activeId)?.name ?? "";
  find("invitation").textContent = invitation(actions.length);
  find("invitation").hidden = isAnswering || answer !== "";
  output.textContent = answer;
  prompt.readOnly = isAnswering;
  renderNotes();
}

function renderNotes() {
  find("source-note").textContent = sourceNote(source.value, origin);
  find("prompt-hint").textContent = promptHint(now());
}

export function start() {
  source.addEventListener("input", renderNotes);
  prompt.addEventListener("input", renderNotes);
  backend.onAnswer(receive);
  render();
}
