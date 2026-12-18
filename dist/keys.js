// What a key press means. One function decides for the whole window, so that no key does two things.

/**
 * @param press the `keydown` event
 * @param now what the window is doing: `isInSettings`, `isAnswering`, `hasOutput`, `isInPrompt`,
 *   `isPromptEmpty`
 * @returns the wish as `{ name }`, with the `index` of an action for `run`, or null when the key is not ours
 */
export function wish(press, now) {
  // The Enter that picks a word in a Japanese or Chinese keyboard is not ours. WebKit ends the
  // composition before that press and leaves only the code 229.
  if (press.isComposing || press.keyCode === 229) {
    return null;
  }
  if (press.key === "Escape") {
    return leave(now);
  }
  if (press.metaKey && !press.altKey && !press.ctrlKey) {
    return command(press, now);
  }
  const isEnter = press.key === "Enter" && !press.shiftKey && now.isInPrompt;
  return isEnter && !now.isInSettings ? enter(now) : null;
}

function leave({ isInSettings, isAnswering }) {
  if (isInSettings) {
    return { name: "leaveSettings" };
  }
  return { name: isAnswering ? "stop" : "close" };
}

function command({ key, shiftKey }, { isInSettings, isAnswering, hasOutput }) {
  if (key === "," && !shiftKey) {
    return { name: isInSettings ? "leaveSettings" : "openSettings" };
  }
  if (isInSettings) {
    return null;
  }
  if (!shiftKey && /^[1-9]$/.test(key)) {
    return { name: "run", index: Number(key) - 1 };
  }
  // Not while it is still coming: pasted over the source, a half would look like a whole.
  return hasOutput && !isAnswering ? useAnswer(key, shiftKey) : null;
}

function useAnswer(key, shiftKey) {
  if (shiftKey) {
    return key.toLowerCase() === "c" ? { name: "copy" } : null;
  }
  return key === "Enter" ? { name: "paste" } : null;
}

function enter({ isAnswering, hasOutput, isPromptEmpty }) {
  if (!isAnswering && !isPromptEmpty) {
    return { name: "ask" };
  }
  // Also when there is nothing to do: the key must not put an empty line into the prompt.
  return { name: !isAnswering && hasOutput ? "paste" : "nothing" };
}
