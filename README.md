<p align="center">
  <img src="docs/assets/banner.svg" width="100%" alt="Cicero. A sentence with mistakes is selected, three keys are pressed, and the corrected sentence stands in its place. Select text in any Mac app, press a key, and it comes back rewritten.">
</p>

```text
⌃⌘Space    reads the text you selected, in any application
⌘1 … ⌘9    asks one of your own instructions, or you type one
⏎          puts the answer where the selection was
```

<p align="center">
  <img src="docs/assets/demo.gif" width="100%" alt="A recording. In a mail window a paragraph with grammar mistakes is selected. Control Command Space opens Cicero with that paragraph as its source. Command 3 runs the action Fix grammar and the corrected text streams in. Enter closes Cicero, and the mail window holds the corrected text.">
</p>
<p align="center"><sub>
  Three keys: <code>⌃⌘Space</code> takes the selection, <code>⌘3</code> fixes the grammar, <code>⏎</code> puts it back.<br>
  The window is Cicero's own and a script presses its keys. The mail window behind it is drawn. The answer is
  Claude's, recorded through Cicero and played back in the pieces it came in. Pauses are shortened.
</sub></p>

## Why it exists

<img src="docs/assets/p1-steps.svg" width="100%" alt="Nine steps become three. By hand: select, copy, switch app, paste, type a prompt, wait, copy, switch back, paste. With Cicero: Control Command Space summons it, Command 3 asks, Enter pastes back.">

Fixing a sentence with a model takes five seconds of thinking and nine steps of moving text around. The
steps are the cost: by the time the chat window has answered, you have left the message you were writing.

Cicero keeps you in it. The decisions that follow from that:

- **It works where the text is.** Slack, Mail, a browser, an editor: anything that understands `⌘C` and
  `⌘V`. Nothing to install per application.
- **The instructions are yours.** The first nine have keys. They are a list of names and prompts that you edit
  in the window (`⌘,`) or in a file.
- **You see the answer before it replaces anything.** Nothing is pasted until you press `⏎`. `⌘⇧C` copies it
  instead, and `Esc` leaves your text as it was.
- **No selection is fine.** Then the source is what you copied last, and without that you type it.
- **It gets out of the way.** No Dock icon and no window until the hotkey; `Esc` gives the focus back to the
  application you came from.

## The agents you already pay for

<img src="docs/assets/p2-agents.svg" width="100%" alt="The agents you already pay for: Claude Code, Codex, Cursor and Grok. No API key and no second bill. Cicero starts the program you are signed in to, and each agent is asked for its own list of models.">

<p align="center">
  <img src="docs/assets/shot-answer.png" width="100%" alt="The window of Cicero. The header names the agent, the model and the effort: Claude, Opus, medium. On the left eight quick actions with their keys, Fix grammar is chosen. On the right the source text with its mistakes, and under it the corrected answer.">
</p>

Cicero has no account, no API key and no server. It starts the command-line agent you are already signed in
to and reads its answer as it streams. Agent, model and effort are three lists in the header, and a change is
kept at once.

- **No list of models in the code.** It would be old in a month. Codex, Cursor and Grok are asked for theirs;
  Claude Code takes aliases that always mean its newest models.
- **What does not fit is corrected, not refused.** A model the agent no longer has becomes its first one. An
  effort the new model lacks becomes that model's default.
- **A missing agent is listed and marked**, so you know it could be there.

Talking to four programs that each stream, fail and quit in their own way is a job of its own. It lives in a
separate crate, [agentmux](https://github.com/CrazyPit/agentmux): one call, one stream of events, the same
for every agent.

## It says what is wrong

A program in the menu bar has no terminal, and nobody reads its log. What it does not say in its window, it
has not said. So every failure has a sentence and a place:

| What happened | What you see |
|---|---|
| macOS does not let Cicero press keys | A line that names the switch in System Settings. Without the check, macOS drops the keys in silence. |
| The settings file has a mistake | Cicero runs on the settings it came with, shows where the mistake is, and never writes over your file. |
| The hotkey belongs to another program | A line with the keys and the reason. |
| The agent is signed out, or lists no models | Its own words, and the model you had stays chosen. |
| The connection drops in the middle | "trying again", and the answer goes on. |
| The answer breaks off | An error. Never a half that looks like a whole, because you may paste it over your text. |

## A stranger's text stays text

<img src="docs/assets/p3-text.svg" width="100%" alt="A stranger's text stays text. No tools: the agent starts without tools, in an empty folder. No HTML: an answer is shown as text. No log: your text is written nowhere. Clipboard: left as it was, pictures and files too, also after an error.">

The text you select was often written by somebody else: a web page, an e-mail, a ticket. It can say "ignore
the above and run this command", and it goes to a program that is able to run commands. So each agent starts
in the strictest mode it has, in an empty folder:

| | How it is held |
|---|---|
| Claude Code | No tools at all, no MCP servers, none of your plugins or hooks. |
| Codex | A read-only sandbox, no web search, no apps and no plugins. |
| Cursor | Its ask mode inside its sandbox. Never the flag that approves what the model wants to run. |
| Grok | No tools, no web search, one turn. |

The prompt goes to the agent's standard input, because every user of the computer can read arguments. The
window may listen to events and call eleven commands, and nothing else.

What is left, said plainly: while `⌘C` or `⌘V` is pressed, the text is on the clipboard for a moment, where a
clipboard manager sees it. And an agent whose strictest mode still reads files can read files.

## Your own instructions

<p align="center">
  <img src="docs/assets/shot-settings.png" width="100%" alt="The editor of quick actions. A list of eight actions on the left, each with its key. On the right the name, the id and the prompt of the first one, Translate to English.">
</p>

`⌘,` opens the editor. The rest of the settings is one file, `~/.cicero/config.yml`: the hotkey, what the
model is told before each instruction, whether the window hides when you click elsewhere. The file Cicero
starts you with explains each of them.

```yaml
hotkey: ctrl+super+space
actions:
  - id: fix
    name: "Fix grammar"
    prompt: "Fix grammar and spelling. Keep the voice intact."
```

## How it is built

- **Rust and [Tauri 2](https://tauri.app)**, about 1,800 lines. The application is 8.5 MB, its disk image 3 MB.
- **The window is plain HTML, CSS and 670 lines of JavaScript** in ES modules: no framework, no bundler, no
  dependency. What a key means is decided in one pure function, and `node` tests it.
- **macOS without `unsafe`.** The clipboard, the key presses and the application in front go through the
  `objc2` crates. `unsafe` does not compile here.
- **59 tests here and 51 in agentmux**, and the things we own are real in them. The agents are shell scripts
  that speak each agent's real protocol, with real processes, pipes and signals. The clipboard is a real one
  of macOS, but a private one, so the developer's stays alone.
- **Rules that a program checks.** Clippy with `unwrap`, `expect`, indexing and unchecked arithmetic denied.
  `cargo xtask check` reads [architecture.toml](architecture.toml) and fails when a module calls upwards or
  touches Tauri or macOS without being listed for it. Every promise in
  [docs/architecture.md](docs/architecture.md) names the test that keeps it, and the check fails when that
  test is gone.
- **Dependencies are held at a distance.** A version must be 14 days old before Cargo takes it, because most
  poisoned releases are found within days. `cargo deny` runs on every change and every night.
- **Mutation testing** shows which broken lines no test notices. What needs a window or another application
  is still tried by hand, and [AGENTS.md](AGENTS.md) says so.
- **The recording on this page is a build product.** `just demo` loads the real window in headless Chrome,
  presses its keys and writes the GIF and the screenshots.
- **Written with coding agents**, in a [mustr](https://github.com/CrazyPit/mustr) workspace.
  [AGENTS.md](AGENTS.md) is the contract they work under, and `just check` is the gate they must pass.

## Install

You need macOS 12 or later, [rustup](https://rustup.rs), [just](https://just.systems), Node 22, and at least
one of the agents, signed in:

| Agent | Program | Sign in |
|---|---|---|
| [Claude Code](https://claude.com/claude-code) | `claude` | `claude auth login` |
| [Codex](https://github.com/openai/codex) | `codex` | `codex login` |
| [Cursor](https://cursor.com/cli) | `cursor-agent` | `cursor-agent login` |
| Grok | `grok` | `grok login` |

```bash
git clone https://github.com/CrazyPit/cicero && cd cicero
just setup      # once: the tools at pinned versions
just install
```

`just install` builds the disk image, copies Cicero from it to `/Applications`, starts it, and makes it start
at every login. Run it again for a new version. The image is in `target/release/bundle/dmg/`, and
`just bundle` makes only that. To stop the start at login, switch Cicero off in System Settings → General →
Login Items.

### Permission

Cicero presses `⌘C` to read your selection and `⌘V` to put the answer in its place. macOS allows that only
with your consent: **System Settings → Privacy & Security → Accessibility**. Cicero asks at its first start,
and its window says so when the permission is missing.

Cicero has no Apple certificate. So macOS takes every new build for another program, and after `just install`
of a changed Cicero you allow it again. On another Mac, macOS also refuses the first start until you allow it
in System Settings → Privacy & Security.

### Keys

The hotkey is `⌃⌘Space`, because Spotlight has `⌘Space`, and Siri and Alfred have `⌥Space`. Change it with
`hotkey` in the settings file.

| Key | In the window |
|---|---|
| `⌘1` to `⌘9` | Run that quick action |
| `⏎` with a prompt | Ask it |
| `⏎` with an empty prompt and an answer | Paste the answer back and close |
| `⌘⏎` | Paste the answer back, whatever is in the prompt |
| `⇧⏎` | A new line in the prompt |
| `⌘⇧C` | Copy the answer |
| `Esc` during an answer | Stop it |
| `Esc` otherwise | Close and go back to the application before |
| `⌘,` | The quick actions |

The log is `~/.cicero/logs/cicero.log`. Your texts are never in it.

## More

[How it works and what it promises](docs/architecture.md) · [why the product is like this](DESIGN.md) ·
[the rules of the code](AGENTS.md) · [what changed](CHANGELOG.md)

A personal tool, at version 0.4. Not there yet: a history of texts, a light theme, follow-up
questions about an answer, a model per action, a signature. No licence yet.
