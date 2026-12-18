// The line in the header that says what is going on, and the bar below it that says what is wrong.

import { find, make } from "./page.js";

const COPIED_FOR = 1200;

let timer = null;

/** Shows nothing. */
export function clear() {
  clearInterval(timer);
  timer = null;
  find("status").replaceChildren();
}

export const busy = (text) => show("status", text);
export const failed = (error) => show("status error", String(error));

/** Shows a text with the seconds that have passed. */
export function waiting(text) {
  const started = performance.now();
  const label = show("status", `${text} 0s`);
  timer = setInterval(() => {
    label.textContent = `${text} ${Math.floor((performance.now() - started) / 1000)}s`;
  }, 500);
}

/** Shows a text for a moment. */
export function flash(text) {
  show("status", text);
  timer = setTimeout(clear, COPIED_FOR);
}

function show(className, text) {
  clear();
  const line = make("span", className);
  const label = make("span", "status-text", text);
  label.title = text;
  line.append(make("span", "pulse"), label);
  find("status").append(line);
  return label;
}

const problems = new Map();

/**
 * Shows what is wrong until it is right again or the user closes the bar.
 * @param place who says it. Each place has its own line.
 * @param texts the lines. An empty list takes them away.
 */
export function setProblems(place, texts) {
  problems.set(place, texts);
  const lines = new Set([...problems.values()].flat());
  find("problem-lines").replaceChildren(...[...lines].map((line) => make("p", "", line)));
  find("problems").hidden = lines.size === 0;
}

export function start() {
  find("problems-close").addEventListener("click", () => {
    problems.clear();
    find("problems").hidden = true;
  });
}
