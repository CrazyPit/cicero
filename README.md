# Cicero

A hotkey-driven text transformer for macOS. Select text in any application, press a global hotkey, and a floating window opens with the selection already loaded. Type an instruction or press ⌘1–⌘9 to fire a preconfigured action (translate, fix grammar, rewrite, shorten, …). The output streams in; plain Enter pastes it back over the original selection.

Built in Rust on top of Tauri 2. The LLM backend shells out to one of three console agents — **Claude Code**, **OpenAI Codex**, or **Cursor Agent** — picked from a dropdown in the header. No API key needed: Cicero reuses whichever subscription you have already logged into for each CLI. The agent-driver code lives in a sibling crate, [`agentmux`](https://github.com/CrazyPit/agentmux), so the same machinery can be reused by other Rust tools.

## Build & run

Requirements:

- macOS 12 or later.
- A recent stable Rust toolchain (`rustup install stable`).
- At least one of the supported agent CLIs on `$PATH`, signed in once interactively:
  - [`claude`](https://docs.claude.com/claude-code) — `claude /login`
  - [`codex`](https://github.com/openai/codex) — `codex login`
  - [`cursor-agent`](https://docs.cursor.com/en/cli/overview) — `cursor-agent login`

```sh
cargo run
```

The first launch creates `~/.cicero/config.yml` from the bundled default. Edit that file (or use the in-app Settings via ⌘,) to customise the system prompt and quick-action library.

## Switching agent / model / effort

The header carries three dropdowns:

```
● Cicero    [claude ▾]  ·  [opus ▾]  ·  [medium ▾]    ⚙
```

Click any pill to change it. Every change is persisted to `~/.cicero/config.yml` immediately and used on the next prompt.

- **Agent** — `claude`, `codex`, `cursor`. Switching the agent resets the model and effort to that agent's defaults so an incompatible model never carries across.
- **Model** — depends on the agent. Claude and Codex have small curated lists; Cursor's list is fetched live via `cursor-agent models` (≈100 model variants from Anthropic, OpenAI, Google, xAI, Moonshot).
- **Effort** — Claude: `low | medium | high | xhigh | max`. Codex: `minimal | low | medium | high`. Hidden for Cursor, which encodes the same idea as a model-name suffix (`-thinking`, `-high`, `-fast`, …).

### Codex on a ChatGPT subscription

When the `codex` CLI is signed into a ChatGPT account (as opposed to an OpenAI API key), the OpenAI backend currently only accepts **`gpt-5.5`** as the model — every other id we tested (`gpt-5`, `gpt-5-codex`, `o3`, `o4-mini`, …) is rejected with `invalid_request_error`. Cicero detects this from `~/.codex/auth.json` and limits the model picker accordingly. To unlock the full surface, log Codex out and back in with `codex login --api-key …`.

## Distribution build

To produce a draggable macOS bundle (`.app` plus a `.dmg` with the standard "drag the icon into Applications" layout), install the Tauri CLI once and then run the `dist` alias:

```sh
cargo install tauri-cli --version "^2.0" --locked   # one-time
cargo dist
```

`cargo dist` is an alias defined in `.cargo/config.toml` that runs `cargo tauri build`. Output (all under `target/`, which is gitignored):

- `target/release/bundle/macos/Cicero.app` — the application bundle. Drag into `/Applications`.
- `target/release/bundle/dmg/Cicero_<version>_<arch>.dmg` — the disk image. Open it and drag `Cicero.app` onto the `Applications` shortcut as you would for any other Mac app.

The build is unsigned. On first launch macOS shows the "from an unidentified developer" dialog — right-click the app → **Open** → **Open** once and the warning goes away for that copy. Code signing and notarisation are on the polish list.

## Permissions

Cicero captures the user's selection by posting a synthetic ⌘C against the frontmost application and reading the resulting pasteboard, then pastes the transformed result back the same way. macOS therefore requires two privileges to be granted to the running binary in **System Settings → Privacy & Security**:

- **Accessibility** — to read the frontmost application's identity.
- **Input Monitoring** — to post synthetic keystrokes.

The first time Cicero needs either, macOS will prompt. Unsigned dev builds lose these permissions on every rebuild; signing the app is on the polish list.

## Default hotkey

`⌃⌘ Space` — chosen to avoid collisions with Spotlight (`⌘ Space`), Siri (`⌥ Space`), and the usual Alfred binding. Rebinding currently requires editing the source.

## Key bindings inside the window

| Key | Action |
| --- | --- |
| `⌘1`–`⌘9` | Run the corresponding quick action |
| `Enter` (prompt has text) | Submit prompt |
| `Enter` (prompt empty, output present) | Paste output back & close |
| `Shift+Enter` | Newline in prompt |
| `Esc` (idle) | Close and return focus to source app |
| `Esc` (generating) | Cancel generation |
| `⌘,` | Open / close Settings |

## Project layout

```
src/
  domain/      Pure data types (QuickAction).
  config/      ~/.cicero/config.yml loader / writer.
  platform/    macOS I/O: clipboard, synthetic keystrokes, NSWorkspace.
  app/         AppState shared across handlers.
  ui/          Tauri commands exposed to the WebView.
  lib.rs       Composition root.
  main.rs      Binary entry point.
config/default.yml          Bundled default config (copied on first run).
capabilities/default.json   Tauri 2 capability grants for the WebView.
dist/index.html             The frontend — vanilla HTML/CSS/JS, no build step.
```

Agent invocation (Claude / Codex / Cursor argv, stream parsers, model
listing, auth detection, subprocess driver) lives in the
[`agentmux`](https://github.com/CrazyPit/agentmux) sibling crate.

See [`CLAUDE.md`](./CLAUDE.md) for the engineering rules this codebase follows, [`DESIGN.md`](./DESIGN.md) for the product rationale, and [`CHANGELOG.md`](./CHANGELOG.md) for the per-iteration history.

## Status

Prototype. The core capture → transform → paste-back loop works across all three agents. Streaming output, cancellation, quick actions, in-app settings editor, and header agent/model/effort pickers are wired up. What is deliberately not done yet: recent-inputs history, light/warm themes, refine flow, in-app system-prompt editing, per-action model / shortcut overrides, code signing.

## Licence

Unlicensed prototype — not yet open to external contribution.
