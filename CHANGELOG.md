# Changelog

All notable changes to Cicero are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project intends to follow [Semantic Versioning](https://semver.org/)
once it carries a real version.

## [0.3.0] — 2026-05-23

### Changed

- **Agent invocation extracted to a separate crate, [`agentmux`].**
  Everything that used to live in `src/llm/` (Claude / Codex / Cursor
  subprocess drivers, the shared `process::run` loop, stream parsers,
  `AgentKind`, model / effort metadata, dynamic Cursor model fetch,
  Codex auth-mode detection) is now a reusable library at
  <https://github.com/CrazyPit/agentmux>. Cicero depends on it via git.
  No user-visible behaviour change — but the codebase is ~700 lines
  lighter and the agent surface is independently testable and reusable.
- `AgentKind` now comes from `agentmux` instead of `crate::domain`.
  The serialised form is unchanged (lower-case `claude` / `codex` /
  `cursor`); existing `~/.cicero/config.yml` files keep working.
- Per-agent model entries are now `agentmux::Model` (same JSON shape:
  `{id, label}`) instead of the in-tree `ModelEntry`.

[`agentmux`]: https://github.com/CrazyPit/agentmux

## [0.2.0] — 2026-05-22

### Added

- **Multi-agent support.** The LLM backend can now be switched at
  runtime between three console agents: Anthropic's `claude`, OpenAI's
  `codex` (`codex exec --json …`), and `cursor-agent`. Each is driven
  in its own non-interactive mode; selection is persisted to
  `~/.cicero/config.yml`.
- **Header pickers for agent / model / effort.** Three clickable pills
  in the window header replace the static "claude-opus · effort medium"
  label. Changes save immediately and take effect on the next prompt.
  Switching the agent resets the model and effort to that agent's
  defaults to avoid carrying an incompatible pairing across.
- **Dynamic Cursor model list.** `cursor-agent models` is invoked on
  first use, parsed (ANSI escapes stripped), and cached in `AppState`.
  About 100 model variants — Anthropic, OpenAI, Google, xAI, Moonshot —
  show up as `(id, label)` pairs in the picker.
- **Codex auth-mode detection.** `~/.codex/auth.json` is read to decide
  which model list to surface: a single-model list (`gpt-5.5`) for
  ChatGPT-subscription accounts (the only id we found that the backend
  accepts), or a broader curated list for API-key auth.
- **Structured error propagation.** The shared subprocess driver now
  understands a `ParseOutcome::Error(message)` variant. Codex's
  `{"type":"error","message":"…"}` JSONL events are unwrapped and
  surfaced to the UI as a red status pill ("the 'gpt-5' model is not
  supported …") instead of a generic "exit status 1".
- **Cursor stream parser** for `--stream-partial-output`. Per-token
  `assistant` events (carrying `timestamp_ms`) are emitted as chunks;
  the final consolidation event (no `timestamp_ms`) that duplicates the
  full text is now correctly suppressed.
- **In-app settings window** (⌘,). Editor for the quick-action library
  with add / delete / inline name+id+prompt fields. Save writes
  `~/.cicero/config.yml` and refreshes the rail.
- **`cargo dist` alias** for producing a draggable macOS bundle
  (`.app` + `.dmg` with the standard drag-to-Applications layout)
  via `cargo tauri build`.
- **README** documenting all of the above.

### Changed

- **Config schema extended** with `agent`, `model`, and `effort` fields.
  Old configs (only `system_prompt` + `actions`) keep working: missing
  fields fall back to the bundled defaults via `#[serde(default)]`.
- **`llm` module refactored.** All three agents share a single
  subprocess driver (`llm::process::run`) parameterised by a
  `ProcessSpec` (binary, argv, stdin payload, per-line parser, label).
  Adding a fourth agent now means writing one small file.
- **Strict lint policy.** `Cargo.toml` denies `warnings`, `missing_docs`,
  `unsafe_code`, every clippy group (`all`, `pedantic`, `cargo`), and
  the panic family (`unwrap_used`, `expect_used`, `panic`, `todo`,
  `unimplemented`, `dbg_macro`, `print_stdout`, `print_stderr`).
  Cargo aliases in `.cargo/config.toml` (`cargo lint`, `cargo
  deps-unused`, `cargo audit-strict`) make the policy machine-checkable.
- **README** restructured: agent-picker section, Codex/ChatGPT caveat,
  expanded project layout reflecting the new `llm/` files.

### Fixed

- **`llm-event` IPC** now reaches the WebView. A Tauri 2 capability
  (`capabilities/default.json`) explicitly grants `core:event:listen`
  to the main window; without it the JS listener silently dropped every
  event Rust emitted.
- **Stale clipboard contents** are no longer mistaken for a captured
  selection. When the pasteboard's `changeCount` advances but the
  contents are byte-for-byte the same as what was already on the
  clipboard, the capture now returns empty instead of pretending a
  selection happened.
- **Focus return after Esc.** Cancelling the window now explicitly
  re-activates the source application via `NSRunningApplication.
  activateWithOptions`, fixing the case where Cicero stayed frontmost
  and the next hotkey-fire captured from its own empty window.

### Removed

- Dead code purge: `Selection` domain type, `LlmError` enum,
  `AppState::peek_source_pid`, `AppState::clear_current_generation` —
  all introduced in earlier prototype iterations and no longer
  reachable.

## [0.1.0] — 2026-05-16

### Added

- Initial Cicero prototype: capture selection on a global hotkey
  (`⌃⌘ Space`), open a floating window, stream a transformed result
  from the `claude` CLI, paste the result back over the original
  selection on plain Enter.
- Quick-action library (`⌘1`–`⌘9`) loaded from a YAML file at
  `~/.cicero/config.yml` (materialised from a bundled default on
  first launch).
- Menu-bar tray icon with a Quit entry; window-close button hides
  rather than destroys.
- Public GitHub repository, MIT-less / unlicensed prototype.
