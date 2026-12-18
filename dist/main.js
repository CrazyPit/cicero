// The start of the window: it connects the keys and the hotkey with the two views.

import * as backend from "./backend.js";
import * as header from "./header.js";
import { wish } from "./keys.js";
import * as rewrite from "./rewrite.js";
import * as settings from "./settings.js";
import * as status from "./status.js";

const wishes = {
  ask: rewrite.ask,
  close: rewrite.close,
  copy: rewrite.copy,
  leaveSettings: settings.leave,
  nothing: () => {},
  openSettings: settings.open,
  paste: rewrite.paste,
  run: ({ index }) => rewrite.run(index),
  stop: rewrite.stop,
};

document.addEventListener("keydown", (press) => {
  const wanted = wish(press, { ...rewrite.now(), isInSettings: settings.isOpen() });
  if (wanted) {
    press.preventDefault();
    wishes[wanted.name](wanted);
  }
});

status.start();
header.start();
rewrite.start();
settings.start();

backend.onSummoned(() => {
  settings.hide();
  rewrite.takeCaptured();
});
window.addEventListener("focus", rewrite.takeCaptured);

rewrite.loadActions();
rewrite.takeCaptured();
header.load();
try {
  status.setProblems("start", await backend.getProblems());
} catch (error) {
  status.failed(error);
}
