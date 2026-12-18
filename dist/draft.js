// The actions while the user edits them in the settings. Nothing is kept before Save.

export class Draft {
  /** The action in the editor, or -1 without one. */
  selected;
  isChanged = false;

  constructor(actions) {
    this.actions = actions.map((action) => ({ ...action }));
    this.selected = this.actions.length > 0 ? 0 : -1;
  }

  get current() {
    return this.actions[this.selected];
  }

  /** @param fields some of `name`, `id` and `prompt` */
  edit(fields) {
    Object.assign(this.current, fields);
    this.isChanged = true;
  }

  add() {
    this.actions.push({ id: this.#freeId(), name: "New action", prompt: "" });
    this.selected = this.actions.length - 1;
    this.isChanged = true;
  }

  remove() {
    this.actions.splice(this.selected, 1);
    this.selected = Math.min(this.selected, this.actions.length - 1);
    this.isChanged = true;
  }

  /** The actions to save. Whether they can be told apart is checked in Rust. */
  tidy() {
    return this.actions.map(({ id, name, prompt }) => ({
      id: id.trim(),
      name: name.trim() || id.trim(),
      prompt,
    }));
  }

  #freeId() {
    const taken = new Set(this.actions.map((action) => action.id));
    let id = "new";
    for (let number = 2; taken.has(id); number += 1) {
      id = `new-${number}`;
    }
    return id;
  }
}
