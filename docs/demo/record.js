// Makes the recording and the screenshots of the README from the stage in this folder: `just demo`.
// It needs Google Chrome and ffmpeg, and nothing from npm: Chrome is driven over its own protocol.

import { spawn } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, resolve, sep } from "node:path";

const ROOT = resolve(import.meta.dirname, "../..");
const ASSETS = join(ROOT, "docs/assets");
const CHROME = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const TYPES = {
  ".css": "text/css",
  ".html": "text/html",
  ".js": "text/javascript",
  ".png": "image/png",
  ".svg": "image/svg+xml",
};
/** The stage in CSS pixels, and how many pixels of a picture make one of them. */
const STAGE = { width: 840, height: 612 };
/** Room for the window and its shadow. A clip that leaves the page is drawn at the wrong size. */
const ALONE = { width: 880, height: 680 };
const SHARPNESS = { recording: 1.5, screenshot: 2 };
const SCREENSHOTS = ["answer", "settings"];
/** How long Chrome may take for one command, in milliseconds. */
const PATIENCE = 30_000;
/** One palette for the whole recording, made from what changes, so that text stays sharp. */
const AS_GIF =
  "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle";

/** Serves the repository to Chrome: the window loads its scripts as modules, and a file cannot. */
function serve() {
  const server = createServer(async (request, response) => {
    const path = resolve(ROOT, `.${new URL(request.url, "http://localhost").pathname}`);
    try {
      if (!path.startsWith(ROOT + sep)) {
        throw new Error("outside the repository");
      }
      const body = await readFile(path);
      response.writeHead(200, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" });
      response.end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  return new Promise((listening) => server.listen(0, "127.0.0.1", () => listening(server)));
}

function startChrome(profile) {
  const flags = ["--headless=new", "--remote-debugging-port=0", "--no-proxy-server", "--hide-scrollbars"];
  const chrome = spawn(CHROME, [...flags, `--user-data-dir=${profile}`, "about:blank"], {
    stdio: ["ignore", "ignore", "pipe"],
  });
  const address = new Promise((found, failed) => {
    let said = "";
    chrome.stderr.on("data", (piece) => {
      said += piece;
      const match = /DevTools listening on (ws:\S+)/.exec(said);
      if (match) {
        found(match[1]);
      }
    });
    chrome.once("error", failed);
    chrome.once("exit", () => failed(new Error(`Chrome ended: ${said}`)));
  });
  return { chrome, address };
}

/** Opens a tab. Returns a function that sends it a command of the DevTools protocol. */
async function openTab(address) {
  const socket = new WebSocket(address);
  await new Promise((opened, failed) => {
    socket.addEventListener("open", opened, { once: true });
    socket.addEventListener("error", () => failed(new Error("Chrome does not answer")), { once: true });
  });
  const waiting = new Map();
  let last = 0;
  socket.addEventListener("message", ({ data }) => {
    const { id, result, error } = JSON.parse(data);
    const answer = waiting.get(id);
    waiting.delete(id);
    if (error) {
      answer?.failed(new Error(error.message));
    } else {
      answer?.done(result);
    }
  });
  const sender =
    (sessionId) =>
    (method, params = {}) =>
      new Promise((done, failed) => {
        last += 1;
        waiting.set(last, { done, failed });
        socket.send(JSON.stringify({ id: last, method, params, sessionId }));
        // A command that gets no answer must not keep the recording waiting for ever.
        setTimeout(() => failed(new Error(`${method} got no answer`)), PATIENCE).unref();
      });
  const browser = sender();
  const { targetId } = await browser("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await browser("Target.attachToTarget", { targetId, flatten: true });
  return sender(sessionId);
}

async function evaluate(tab, expression) {
  const { result, exceptionDetails } = await tab("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (exceptionDetails) {
    throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  }
  return result.value;
}

/** Loads a scene of the stage and waits until it is set. Returns what the scene says about itself. */
async function load(tab, url, sharpness, size = STAGE) {
  await tab("Emulation.setDeviceMetricsOverride", { ...size, deviceScaleFactor: sharpness, mobile: false });
  await tab("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
  await tab("Page.navigate", { url });
  for (let tries = 0; tries < 200; tries += 1) {
    if (await evaluate(tab, `location.href === ${JSON.stringify(url)} && Boolean(window.stage?.ready)`)) {
      return evaluate(tab, "stage.ready");
    }
    await new Promise((later) => setTimeout(later, 50));
  }
  throw new Error(`${url} did not load`);
}

async function photograph(tab, clip) {
  const { data } = await tab("Page.captureScreenshot", {
    format: "png",
    ...(clip && { clip: { ...clip, scale: 1 } }),
  });
  return Buffer.from(data, "base64");
}

function run(program, flags) {
  return new Promise((done, failed) => {
    const running = spawn(program, flags, { stdio: "inherit" });
    running.once("error", failed);
    running.once("exit", (code) => (code === 0 ? done() : failed(new Error(`${program} failed`))));
  });
}

async function record(tab, stage, folder) {
  await load(tab, stage, SHARPNESS.recording);
  const list = [];
  for (let frame = 0; ; frame += 1) {
    const hold = await evaluate(tab, "stage.next()");
    if (hold < 0) {
      break;
    }
    const name = `${String(frame).padStart(4, "0")}.png`;
    await writeFile(join(folder, name), await photograph(tab));
    list.push(`file '${name}'`, `duration ${hold / 1000}`);
  }
  // The list wants the last picture twice, or its time is lost.
  list.push(list.at(-2));
  await writeFile(join(folder, "frames.txt"), list.join("\n"));
  const flags = ["-v", "error", "-y", "-f", "concat", "-i", join(folder, "frames.txt")];
  await run("ffmpeg", [...flags, "-vf", AS_GIF, "-fps_mode", "vfr", join(ASSETS, "demo.gif")]);
  return (list.length - 1) / 2;
}

const folder = await mkdtemp(join(tmpdir(), "cicero-demo-"));
const server = await serve();
const { chrome, address } = startChrome(join(folder, "chrome"));
try {
  const tab = await openTab(await address);
  const stage = `http://127.0.0.1:${server.address().port}/docs/demo/stage.html`;
  const frames = await record(tab, stage, folder);
  process.stdout.write(`docs/assets/demo.gif: ${frames} pictures\n`);
  for (const scene of SCREENSHOTS) {
    const clip = await load(tab, `${stage}?scene=${scene}`, SHARPNESS.screenshot, ALONE);
    await writeFile(join(ASSETS, `shot-${scene}.png`), await photograph(tab, clip));
    process.stdout.write(`docs/assets/shot-${scene}.png\n`);
  }
} finally {
  chrome.kill();
  server.close();
  await rm(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
