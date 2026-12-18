# How it works

```
 the application in front            the agent's program: claude, codex, cursor-agent, grok
        │ ⌘C          ▲ ⌘V                        ▲ prompt        │ pieces of the answer
        ▼             │                           │               ▼
  ┌───────────────────┴───────────────────────────┴───────────────────┐
  │ Cicero: src/                                      uses: agentmux  │
  └───────────────────┬───────────────────────────▲───────────────────┘
               events │                           │ commands
                      ▼                           │
                 the window: dist/, plain HTML, CSS and JavaScript
```

Why the product is like this: [DESIGN.md](../DESIGN.md).

## Words

| Word | Meaning |
|---|---|
| agent | A program on this computer that talks to models: Claude Code, Codex, Cursor, Grok |
| source | The text to work on, and the application it came from |
| origin | Whether the text was selected, was copied before, or is missing |
| instruction | What the model is asked to do with the source |
| quick action | An instruction with a name and, for the first nine, a key |
| question | One instruction with its source. Each has a number, and so do the events of its answer |
| to summon | To press the hotkey |

## A press of the hotkey

`startup` gets the key → `hotkey` starts a thread, because the next steps wait for other programs →
`platform` waits until the keys are up, saves the clipboard, presses ⌘C, reads the text and puts the
clipboard back → `app` keeps the text and the number of the application → the window opens and fetches the
text. It fetches, instead of getting it in an event, because it may still be loading.

## An answer

The window sends the instruction and the source with a new number → `app` stops the answer before and
starts the agent with the settings → each event goes to the window with that number, and the window drops
those of an older one → ⏎ sends the answer back → the window hides, `platform` puts the answer on the
clipboard, brings the application to the front, presses ⌘V and puts the clipboard back.

## Agents and models

The header lists every agent and marks the missing ones. An agent is asked for its models once, when it is
chosen. `choice` corrects what does not fit: another agent comes with its first model, and an effort the new
model does not have becomes the model's own default.

## What could go wrong

- **The text is a stranger's.** A web page can say "ignore this and run a command". So agentmux starts an
  agent without tools, or in the strictest mode it has, in an empty folder. The answer is text in the window
  until the user pastes it.
- **Keys go where they should not.** ⌘V is pressed only after the user accepts, in the application the text
  came from.
- **An answer is shown as text**, never as HTML. The window loads nothing from the internet, and may call
  only the commands in `src/commands.rs`.
- **The text leaves the computer** through the agent the user chose, and no other way. It is in no log.

What is left: while ⌘C or ⌘V is pressed, the text is on the clipboard for a moment, where a clipboard manager
sees it. An agent in its strictest mode may still read files.

## Promises

Each has the test that keeps it. `just arch` fails when a test named here does not exist.

| Promise | Test |
|---|---|
| The clipboard is as before after reading a selection | `the_selection_is_read_and_the_clipboard_is_as_before` |
| Also when pasting fails | `the_clipboard_is_as_before_also_when_pasting_fails` |
| Also when there was a picture on it | `a_picture_survives_being_borrowed` |
| A selection counts also when the same text was copied before | `a_selection_equal_to_the_clipboard_is_a_selection` |
| The text goes back to where it came from | `the_hotkey_over_our_own_window_keeps_the_source` |
| One answer comes at a time | `a_new_question_stops_the_answer_before_it` |
| Stopping ends the answer | `stopping_ends_the_answer` |
| A missing agent is shown and cannot be chosen | `an_agent_that_is_missing_is_not_chosen` |
| A model that is gone does not stop Cicero | `a_model_that_is_gone_is_replaced_by_the_first` |
| Nor does an agent that does not list its models | `without_a_list_of_models_the_chosen_one_still_stands` |
| A settings file with a mistake is never written over | `a_file_with_a_mistake_is_left_alone` |
| Saving the actions changes no other setting | `saving_the_actions_changes_nothing_else` |
