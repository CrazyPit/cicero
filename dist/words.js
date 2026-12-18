// What the window says, made from what it knows. Nothing here touches the page, so `node` can test it.

/** The actions that have keys: ⌘1 to ⌘9. */
const MAX_KEYS = 9;

export const badge = (index) => (index < MAX_KEYS ? `⌘${index + 1}` : "·");

/** The keys of so many actions, or nothing without actions. */
export function keyRange(count) {
  const last = Math.min(count, MAX_KEYS);
  if (last === 0) {
    return "";
  }
  return last === 1 ? "⌘1" : `⌘1–${last}`;
}

export function invitation(count) {
  const keys = keyRange(count);
  return keys ? `Pick ${keys}, or type a prompt below` : "Type a prompt below";
}

/** Where the source came from and how long it is. */
export function sourceNote(text, origin) {
  const words = text.trim() === "" ? 0 : text.trim().split(/\s+/).length;
  if (words === 0) {
    return "";
  }
  const from = { selection: "from selection · ", clipboard: "from clipboard · " }[origin] ?? "";
  return `· ${from}${words}w`;
}

/** The keys that do something now. */
export function promptHint({ isAnswering, hasOutput, isPromptEmpty }) {
  if (isAnswering) {
    return "esc stop";
  }
  if (!hasOutput) {
    return "⏎ send · esc close";
  }
  return isPromptEmpty ? "⏎ paste · ⌘⇧C copy · esc close" : "⏎ send · ⌘⏎ paste · ⌘⇧C copy · esc close";
}
