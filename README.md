# Cicero

A hotkey-driven text transformer for macOS. Select text in any application, press a global hotkey, and a floating window opens with the selection already loaded. Type an instruction or press ⌘1–⌘9 to fire a preconfigured action (translate, fix grammar, rewrite, shorten, …). The output streams in; plain Enter pastes it back over the original selection.

Built in Rust on top of Tauri 2. The LLM backend currently shells out to the [`claude`](https://docs.claude.com/claude-code) CLI (Opus, effort medium), so no API key is needed — the same Claude subscription you log in to in the terminal is reused.

## Build & run

Requirements:

- macOS 12 or later.
- A recent stable Rust toolchain (`rustup install stable`).
- The `claude` CLI on `$PATH`, signed in once interactively (`claude /login`).

```sh
cargo run
```

The first launch creates `~/.cicero/config.yml` from the bundled default. Edit that file (or use the in-app Settings via ⌘,) to customise the system prompt and quick-action library.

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
  llm/         LlmProvider trait + the claude-CLI implementation.
  app/         AppState shared across handlers.
  ui/          Tauri commands exposed to the WebView.
  lib.rs       Composition root.
  main.rs      Binary entry point.
config/default.yml      Bundled default config (copied on first run).
capabilities/default.json   Tauri 2 capability grants for the WebView.
dist/index.html         The frontend — vanilla HTML/CSS/JS, no build step.
```

See [`CLAUDE.md`](./CLAUDE.md) for the engineering rules this codebase follows and [`DESIGN.md`](./DESIGN.md) for the product rationale.

## Status

Prototype. The core capture → transform → paste-back loop works. Streaming output, cancellation, quick actions, and an in-app settings editor are wired up. What is deliberately not done yet: recent-inputs history, light/warm themes, refine flow, in-app system-prompt editing, per-action model / shortcut overrides, code signing.

## Licence

Unlicensed prototype — not yet open to external contribution.
