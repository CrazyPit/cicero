// The stage of the README's recording: a drawn mail window, and above it the real window of Cicero.
// This file plays the Rust side for it. `record.js` asks for one step at a time and photographs each.
// stage.html?play in a browser shows the same at its own pace.

import { ANSWER, SOURCE } from "./answers.js";

const scene = new URLSearchParams(location.search).get("scene") ?? "demo";
const find = (id) => document.getElementById(id);

const ACTIONS = [
  ["en", "Translate → English", "Translate to natural, idiomatic English. Preserve meaning and tone."],
  ["ru", "Translate → Russian", "Translate to natural Russian."],
  ["fix", "Fix grammar", "Fix grammar and spelling. Keep the voice intact."],
  ["pro", "Professional tone", "Rewrite in a professional, clear tone. No fluff."],
  ["short", "Shorten", "Make this ~30% shorter without losing meaning."],
  ["bullets", "Bullet points", "Convert to crisp bullet points."],
  ["casual", "Casual", "Rewrite casually, like talking to a friend."],
  ["reply", "Draft reply", "Treat the input as a message; draft a polite reply."],
].map(([id, name, prompt]) => ({ id, name, prompt }));

const EFFORTS = ["low", "medium", "high", "xhigh", "max"];
const OPTIONS = {
  agents: ["Claude", "Codex", "Cursor", "Grok"].map((name) => ({
    id: name.toLowerCase(),
    name,
    is_installed: true,
  })),
  agent: "claude",
  models: [{ id: "opus", label: "Opus", efforts: EFFORTS, default_effort: "medium" }],
  model: "opus",
  effort: "medium",
  problem: null,
};

// --- the Rust side, as the window sees it ---

const listeners = new Map();
let captured = null;
let question = 0;

const commands = {
  take_captured: () => {
    const taken = captured;
    captured = null;
    return taken;
  },
  get_problems: () => [],
  get_actions: () => ACTIONS,
  get_options: () => OPTIONS,
  ask: (asked) => {
    question = asked.question;
  },
  paste: ({ text }) => pasteBack(text),
};

window.backend = {
  core: { invoke: async (name, wish) => commands[name]?.(wish) ?? null },
  event: {
    listen: async (name, handle) => {
      listeners.set(name, handle);
      return () => {};
    },
  },
};

const emit = (name, payload) => listeners.get(name)?.({ payload });
const settle = (time = 60) => new Promise((done) => setTimeout(done, time));

// --- what happens on the stage ---

function writeLetter(text, look = "") {
  const sentences = text.match(/[^.!?]+[.!?]+\s*/g) ?? [text];
  const spans = sentences.map((sentence) => {
    const span = document.createElement("span");
    span.textContent = sentence;
    span.className = look;
    return span;
  });
  find("letter").replaceChildren(...spans);
}

function showKeys(...keys) {
  const caps = keys.map((key) => {
    const cap = document.createElement("kbd");
    cap.textContent = key;
    return cap;
  });
  find("keys").replaceChildren(...caps);
  find("keys").classList.toggle("away", keys.length === 0);
}

function summon() {
  find("cicero").classList.remove("away");
  captured = { text: SOURCE, origin: "selection", problem: null };
  emit("selection-ready", {});
}

function pasteBack(text) {
  find("cicero").classList.add("away");
  writeLetter(text, "fresh");
}

function press(app, key, more = {}) {
  const event = new app.defaultView.KeyboardEvent("keydown", {
    key,
    bubbles: true,
    cancelable: true,
    ...more,
  });
  app.dispatchEvent(event);
}

/** The real pauses between the pieces, but none too short to see or long enough to bore. */
function* answer(pieces) {
  for (const [index, [since, text]] of pieces.entries()) {
    emit("answer", { question, type: "chunk", text });
    const next = pieces[index + 1]?.[0] ?? since + 100;
    yield Math.min(Math.max(next - since, 60), 140);
  }
  emit("answer", { question, type: "done" });
}

/** The recording. Each number is how long the picture after this step stays, in milliseconds. */
function* demo(app) {
  yield 1100;
  for (const sentence of find("letter").children) {
    sentence.className = "selected";
    yield 110;
  }
  yield 500;
  showKeys("⌃", "⌘", "Space");
  yield 550;
  summon();
  yield 1100;
  showKeys();
  yield 500;
  showKeys("⌘", "3");
  press(app, "3", { metaKey: true });
  yield 900;
  showKeys();
  yield* answer(ANSWER);
  yield 2400;
  showKeys("⏎");
  press(app, "Enter");
  yield 700;
  showKeys();
  yield 900;
  writeLetter(find("letter").textContent);
  yield 2600;
}

/** A screenshot: the window alone, in the state the scene names. Returns where it is. */
async function still(app) {
  document.body.classList.add("still");
  summon();
  await settle();
  if (scene === "settings") {
    app.getElementById("settings-open").click();
  } else {
    press(app, "3", { metaKey: true });
    for (const _hold of answer(ANSWER)) {
      // All pieces at once: a screenshot has no time.
    }
  }
  await settle(200);
  const { x, y, width, height } = find("cicero").getBoundingClientRect();
  return { x: x - 50, y: y - 30, width: width + 100, height: height + 110 };
}

async function openWindow() {
  const page = await (await fetch("/dist/index.html")).text();
  const backend = '<base href="/dist/"><script>window.__TAURI__ = parent.backend;</script>';
  const frame = find("window");
  const loaded = new Promise((done) => frame.addEventListener("load", done, { once: true }));
  frame.srcdoc = page.replace("<head>", `<head>${backend}`);
  await loaded;
  await settle(200);
  return frame.contentDocument;
}

async function start() {
  writeLetter(SOURCE);
  const app = await openWindow();
  if (scene !== "demo") {
    return still(app);
  }
  const steps = demo(app);
  window.stage.next = async () => {
    const { value, done } = steps.next();
    await settle();
    return done ? -1 : value;
  };
  if (new URLSearchParams(location.search).has("play")) {
    for (let hold = 0; hold >= 0; hold = await window.stage.next()) {
      await settle(hold);
    }
  }
  return null;
}

window.stage = {};
window.stage.ready = start();
