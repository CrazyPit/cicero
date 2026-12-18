# Cicero — design notes

Working title for a fast, hotkey-driven text transformer for macOS. This document captures the requirements, design decisions, and tradeoffs discussed before any code is written. It is the source of truth for "why does the app behave this way" until superseded by code/tests.

It was written before the code and is kept for its reasons. What Cicero does today is in
[docs/architecture.md](docs/architecture.md), and that page wins where the two differ. Decided otherwise since:
a quick action runs at once, the source can be edited, agents on the computer answer instead of an API, and
there is a list of models. Not built: follow-ups on the previous answer, and a window that does not take the
focus.

## Problem

Today, transforming a piece of text via an LLM (fix grammar, translate RU↔EN, rewrite, expand, condense) requires:

1. Select text in Slack/Jira/wherever
2. Cmd+C
3. Switch to ChatGPT/Claude
4. Paste
5. Type a prompt
6. Wait for output
7. Copy output
8. Switch back
9. Paste over original selection

This is too many steps for a high-frequency action. The user wants a tool that collapses this into "select → hotkey → choose preset or type prompt → hotkey to paste back".

## Target UX

### Flow

1. User selects text in any macOS app.
2. User presses a global hotkey (e.g. `⌥Space`).
3. A floating window appears, centered or near the cursor.
   - Top: the captured selection, shown in a non-editable, collapsible block.
   - Middle: a prompt input field, focused.
   - Bottom: an output area (empty until first generation).
   - Left: a list of preset prompts, numbered 1–9.
4. The user chooses one of:
   - **Preset:** Press `⌘1..9`. The corresponding preset prompt is inserted into the prompt field but not yet executed. The user can edit it, then press `Enter` to run.
   - **Manual prompt:** Type a prompt, press `Enter`.
5. Output streams into the output area.
6. After the first generation, the user chooses one of:
   - **Refine via follow-up:** Type a new prompt, `Enter`. The follow-up operates on the **previous output**, not on the original selection. Multiple follow-ups form a chain (output → input for next step).
   - **Replace:** Press `Enter` with an empty prompt field. The output is pasted back into the original app, replacing the original selection. The window closes.
   - **Abort:** Press `Esc`. Window closes, nothing is pasted.
7. If the user wants to hand-edit the result, they do it in the original app after paste-back. The app itself does not provide output editing.

### Specified edge cases

- **Follow-up scope:** Always operates on the previous output. Original selection is not re-used after the first generation.
- **Output editing inside the window:** Not supported. Edit in the source app after paste-back.
- **Empty prompt before first generation:** Pressing `Enter` does nothing. (No default action.)
- **Empty prompt after generation:** Triggers paste-back and close.

## Stack decision

**Tauri v2 + Rust.**

### Why Tauri over alternatives

| Option | Verdict |
|---|---|
| Pure SwiftUI | Most native feel, smallest possible binary, but requires Swift. User wants Rust. |
| Tauri + Rust | Native WKWebView, ~10MB bundle, full Rust backend, easy HTML/CSS UI, mature ecosystem for the macOS-specific work (hotkeys, clipboard, accessibility). **Chosen.** |
| egui / Slint | Pure Rust UI, fast, but immediate-mode (egui) or less mature ecosystem (Slint) for the polish this app needs. |
| Electron | Rejected: bundle size, perf, "not native enough" for a tool that should feel like Spotlight. |
| Raw objc2 + Cocoa | Most native but huge boilerplate for UI. Worth it only if Tauri's WKWebView shell turns out to be a problem. |

### Key crates planned

- `tauri` — windowing + IPC
- `global-hotkey` — system-wide hotkey registration
- `arboard` — clipboard read/write
- `enigo` or direct `CGEventPost` via `core-graphics` — synthetic keystrokes (Cmd+C, Cmd+V)
- `objc2`, `objc2-app-kit` — NSPanel level/style overrides, frontmost-app tracking, paste-back focus restore
- `reqwest` + manual SSE parsing — LLM streaming. Anthropic Rust SDK is too immature as of writing.
- `serde` + `toml` — preset config

### Why not Raycast Pro AI or BoltAI

The user has already considered these. They are general-purpose AI sidekicks; the desired tool is narrower and faster — fewer modes, fewer screens, hotkey-only. Building a focused tool is justified by the latency-of-thought cost of context-switching into a generic assistant for a 5-second transform task.

## The two hard problems

Everything else is shallow. These two carry all the risk:

### 1. Capturing selected text from arbitrary apps

macOS has no "give me the currently selected text" API that works universally.

Two approaches:

- **Clipboard trick** (used by Raycast, PopClip, BoltAI):
  1. Save current clipboard contents.
  2. Post `Cmd+C` via `CGEventPost`.
  3. Wait ~50ms.
  4. Read clipboard — that is the selection.
  5. Restore the saved clipboard.
  - Works in nearly every app. Downside: pollutes clipboard-history managers like Paste/Maccy momentarily.

- **Accessibility API** (`AXUIElementCopyAttributeValue` with `kAXSelectedTextAttribute`):
  - Cleaner, no clipboard pollution.
  - Works only in apps that expose `AXSelectedText`. Most Electron apps don't.
  - Requires Accessibility permission.

**Decision for v1: clipboard trick only.** Accessibility-based capture deferred until clipboard pollution proves to be a real problem.

### 2. Returning focus to the source app for paste-back

When the floating window appears, macOS naturally moves focus to it. Pasting back requires:

1. Remembering the source app before the hotkey fired (via `NSWorkspace.frontmostApplication`).
2. Ensuring the window is an `NSNonactivatingPanel` at `NSFloatingWindowLevel`, so opening it doesn't churn the focus chain more than necessary.
3. On paste-back: hide window → activate source app via `NSRunningApplication.activate(...)` → wait ~80ms → post `Cmd+V`.

Without step 2, paste-back lands in the wrong app. Without the wait in step 3, the keystroke arrives before the target window has finished refocusing.

## Implementation order

The order is deliberately not "easy → hard". It is "risk → not-risk". If the hard parts don't work, the rest is wasted.

1. **Selection capture + paste-back round trip** (no UI yet). A CLI binary that, when its hotkey fires, captures selection, prints it, and 2 seconds later pastes a fixed string back into the source app. Validated against Slack (Electron), Notion (Electron), Safari (WebKit), TextEdit (native Cocoa), Jira in Chrome.
2. **Floating non-activating panel** (Tauri + objc2 overrides). Confirm focus chain survives opening the window.
3. **Hotkey + minimal UI** with preset list, prompt input, output area. Presets from TOML.
4. **LLM streaming**. Default to a fast model (Claude Haiku 4.5 or equivalent). Provider-pluggable via config.
5. **Follow-up chain logic.** In-memory history, prev-output-becomes-next-input.
6. **Polish:** menu bar item, launch-at-login, signing (unsigned apps lose Accessibility permission on every rebuild).

## Things explicitly cut from v1

- No persistent history. No SQLite. Conversation state lives in the window and dies when the window closes.
- No output editing inside the window.
- No multi-profile settings, no prompt templating with variables, no model picker UI.
- No Accessibility-based selection capture.
- No cross-platform. macOS only by design.

## Open questions to resolve before coding

- Final choice of global hotkey default (`⌥Space` collides with Alfred for some users; `⌃⇧Space` is a safer default).
- Default model and how API keys are stored (Keychain vs config file with file-mode restrictions).
- Preset file format detail and shipped defaults.

These do not block starting work on the risk-first prototype.
