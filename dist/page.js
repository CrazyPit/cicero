// Small helpers for the page. Text from outside goes in as text, never as HTML: an error can quote
// anything, and so can an answer.

export const find = (id) => document.getElementById(id);

export function make(tag, className, text = "") {
  const element = document.createElement(tag);
  element.className = className;
  element.textContent = text;
  return element;
}

/** A button of an action: its keys and its name. */
export function actionButton(badge, name, isActive, onClick) {
  const button = make("button", isActive ? "action active" : "action");
  button.append(make("span", "badge", badge), make("span", "label", name));
  button.addEventListener("click", onClick);
  return button;
}
