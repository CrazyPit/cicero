// The three lists in the header: agent, model and effort.

import * as backend from "./backend.js";
import { find } from "./page.js";
import * as status from "./status.js";

/** The value of the line that leaves the effort to the agent. No agent has an effort without a name. */
const AGENT_DECIDES = "";

export async function load() {
  try {
    render(await backend.getOptions());
  } catch (error) {
    status.failed(error);
  }
}

export function start() {
  onChange("agent", (agent) => ({ agent }));
  onChange("model", (model) => ({ model }));
  onChange("effort", (effort) => ({ effort: effort === AGENT_DECIDES ? null : effort }));
}

function onChange(id, toChange) {
  const list = find(id);
  list.addEventListener("change", async () => {
    // Cursor takes seconds to list its models. A second choice meanwhile would race with the first.
    setEnabled(false);
    status.busy("asking the agent…");
    try {
      render(await backend.choose(toChange(list.value)));
      status.clear();
    } catch (error) {
      await load();
      status.failed(error);
    }
    setEnabled(true);
  });
}

function setEnabled(isEnabled) {
  for (const id of ["agent", "model", "effort"]) {
    find(id).disabled = !isEnabled;
  }
}

function render({ agents, agent, models, model, effort, problem }) {
  fill(
    "agent",
    agents.map(({ id, name, is_installed }) => ({
      value: id,
      label: is_installed ? name : `${name} — not installed`,
      isDisabled: !is_installed,
    })),
    agent,
  );
  fill(
    "model",
    models.map(({ id, label }) => ({ value: id, label })),
    model,
  );
  renderEfforts(models.find(({ id }) => id === model)?.efforts ?? [], effort);
  status.setProblems("models", problem ? [problem] : []);
}

function renderEfforts(efforts, chosen) {
  const lines = efforts.map((effort) => ({ value: effort, label: effort }));
  if (chosen === null) {
    lines.unshift({ value: AGENT_DECIDES, label: "default effort" });
  }
  fill("effort", lines, chosen ?? AGENT_DECIDES);
  find("effort").hidden = efforts.length === 0;
  find("effort-dot").hidden = efforts.length === 0;
}

function fill(id, lines, chosen) {
  const options = lines.map(({ value, label, isDisabled = false }) => {
    const option = new Option(label, value, false, value === chosen);
    option.disabled = isDisabled && value !== chosen;
    return option;
  });
  find(id).replaceChildren(...options);
}
