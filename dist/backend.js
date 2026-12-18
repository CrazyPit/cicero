// The way to the Rust side. Each function is one command of `src/commands.rs`.
// A command that fails throws a sentence for the user.

const { core, event } = window.__TAURI__;

export const takeCaptured = () => core.invoke("take_captured");
export const getProblems = () => core.invoke("get_problems");
export const getActions = () => core.invoke("get_actions");
export const saveActions = (actions) => core.invoke("save_actions", { actions });
export const getOptions = () => core.invoke("get_options");
/** @param change one of `{agent}`, `{model}` and `{effort}` */
export const choose = (change) => core.invoke("choose", { change });
export const ask = (question, instruction, source) => core.invoke("ask", { question, instruction, source });
export const stop = () => core.invoke("stop");
export const copy = (text) => core.invoke("copy", { text });
export const paste = (text) => core.invoke("paste", { text });
export const close = () => core.invoke("close");

export const onAnswer = (handle) => event.listen("answer", ({ payload }) => handle(payload));
export const onSummoned = (handle) => event.listen("selection-ready", handle);
