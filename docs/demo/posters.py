"""Draws the banner and the three posters of the README. `just demo` runs it."""
import pathlib

OUT = pathlib.Path(__file__).resolve().parent.parent / "assets"
SANS = "-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif"
MONO = "ui-monospace, SFMono-Regular, 'SF Mono', Menlo, Consolas, 'Liberation Mono', monospace"
SERIF = "Georgia, 'Times New Roman', serif"
DARK, IVORY, RED, SOFT, MUTED = "#2B110B", "#FFF6E2", "#A32A17", "#F2B79F", "#C9A893"

def text(x, y, s, size, fill, family=SANS, weight=500, anchor="start", extra=""):
    s = s.replace("&", "&amp;").replace("<", "&lt;")
    return f'<text x="{x}" y="{y}" font-family="{family}" font-size="{size}" font-weight="{weight}" text-anchor="{anchor}" fill="{fill}" {extra}>{s}</text>'

def svg(name, height, label, body, bg):
    (OUT / name).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 {height}" width="1600" height="{height}" role="img" aria-label="{label}">\n<rect width="1600" height="{height}" rx="22" fill="{bg}"/>\n' + "\n".join(body) + "\n</svg>\n")

ICON = '''<svg x="1384" y="48" width="150" height="150" viewBox="100 100 824 824">
  <defs><linearGradient id="tile" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFF8E8"/><stop offset="1" stop-color="#EBDDBD"/></linearGradient></defs>
  <rect x="100" y="100" width="824" height="824" rx="186" fill="url(#tile)"/>
  <g fill="#A32A17"><rect x="262" y="236" width="500" height="96" rx="28"/><rect x="312" y="364" width="112" height="296" rx="12"/><rect x="456" y="364" width="112" height="296" rx="12"/><rect x="600" y="364" width="112" height="296" rx="12"/><rect x="262" y="692" width="500" height="96" rx="28"/></g>
</svg>'''

def anim(values, times, dur="7s"):
    return f'<animate attributeName="opacity" values="{values}" keyTimes="{times}" dur="{dur}" repeatCount="indefinite"/>'

def cap(x, w, label, lit):
    return (f'<g><rect x="{x}" y="233" width="{w}" height="56" rx="12" fill="#5A2B20"/>'
            f'<rect x="{x}" y="233" width="{w}" height="56" rx="12" fill="{RED}" opacity="0">{anim(*lit)}</rect>'
            + text(x + w / 2, 271, label, 28, IVORY, weight=600, anchor="middle") + '</g>')

FIT = 'textLength="{}" lengthAdjust="spacingAndGlyphs"'
banner = [
    text(70, 160, "Cicero", 124, IVORY, SERIF, 700, extra='letter-spacing="-2"'),
    ICON,
    '<rect x="70" y="215" width="1464" height="92" rx="18" fill="#3D1A12"/>',
    f'<rect x="92" y="233" width="676" height="56" rx="6" fill="#5B8DEF" opacity="0">{anim("0;0;0.75;0.75;0;0", "0;0.17;0.17;0.46;0.46;1")}</rect>',
    f'<rect x="92" y="233" width="676" height="56" rx="6" fill="{RED}" opacity="0">{anim("0;0;0.9;0;0", "0;0.46;0.46;0.66;1")}</rect>',
    text(102, 275, "We was planning to ship on friday.", 40, IVORY, extra=FIT.format(656)).replace("</text>", anim("1;1;0;0", "0;0.46;0.46;1") + "</text>"),
    text(102, 275, "We were planning to ship on Friday.", 40, IVORY, extra=FIT.format(656) + ' opacity="0"').replace("</text>", anim("0;0;1;1", "0;0.46;0.46;1") + "</text>"),
    cap(1150, 190, "⌃ ⌘ Space", ("0;0;1;0;0", "0;0.22;0.22;0.33;1")),
    cap(1354, 86, "⌘ 3", ("0;0;1;0;0", "0;0.33;0.33;0.46;1")),
    cap(1454, 62, "⏎", ("0;0;1;0;0", "0;0.46;0.46;0.58;1")),
    text(74, 366, "Select text in any Mac app, press a key, and it comes back rewritten.", 34, SOFT),
]
svg("banner.svg", 420, "Cicero. A sentence with mistakes is selected, three keys are pressed, and the corrected sentence stands in its place. Select text in any Mac app, press a key, and it comes back rewritten.", banner, DARK)

def headline(lines, fill):
    return [text(64, 128 + 86 * i, line, 80, fill, weight=700, extra='letter-spacing="-2.5"') for i, line in enumerate(lines)]

# 1: nine steps become three
steps = ["select", "copy", "switch app", "paste", "type a prompt", "wait", "copy", "switch back", "paste"]
chips, x, y = [], 730, 84
for i, step in enumerate(steps):
    w = 26 + 12.4 * len(step)
    if x + w > 1540:
        x, y = 730, y + 54
    chips.append(f'<rect x="{x}" y="{y}" width="{w:.0f}" height="42" rx="21" fill="none" stroke="#7C4A3C" stroke-width="2"/>' + text(x + w / 2, y + 28, step, 20, MUTED, MONO, anchor="middle"))
    x += w + 12
keys, x = [], 730
for label, w, what in [("⌃ ⌘ Space", 214, "summon"), ("⌘ 3", 110, "ask"), ("⏎", 84, "paste back")]:
    keys.append(f'<rect x="{x}" y="252" width="{w}" height="76" rx="16" fill="{RED}"/>' + text(x + w / 2, 303, label, 36, IVORY, weight=700, anchor="middle") + text(x + w / 2, 362, what, 22, SOFT, anchor="middle"))
    x += w + 46
p1 = headline(["Nine steps", "become", "three."], IVORY) + [text(730, 62, "by hand", 22, MUTED)] + chips + [text(730, 232, "with Cicero", 22, MUTED)] + keys
svg("p1-steps.svg", 400, "Nine steps become three. By hand: select, copy, switch app, paste, type a prompt, wait, copy, switch back, paste. With Cicero: Control Command Space summons it, Command 3 asks, Enter pastes back.", p1, DARK)

# 2: the agents you already pay for
cards = []
for i, (name, program, models) in enumerate([("Claude Code", "claude", "Opus, Sonnet, Haiku, Fable"), ("Codex", "codex", "asked with codex debug models"), ("Cursor", "cursor-agent", "asked with cursor-agent models"), ("Grok", "grok", "asked with grok models")]):
    x, y = 730 + 412 * (i % 2), 44 + 138 * (i // 2)
    cards.append(f'<rect x="{x}" y="{y}" width="392" height="118" rx="14" fill="#fff"/><rect x="{x}" y="{y}" width="10" height="118" rx="5" fill="{RED}"/>'
                 + text(x + 34, y + 46, name, 28, DARK, weight=700) + text(x + 358, y + 46, program, 22, RED, MONO, 600, "end") + text(x + 34, y + 86, models, 20, "#6A5346"))
p2 = headline(["The agents", "you already", "pay for."], DARK) + cards + [text(730, 362, "No API key and no second bill. Cicero starts the program you are signed in to.", 22, "#6A5346")]
svg("p2-agents.svg", 400, "The agents you already pay for: Claude Code, Codex, Cursor and Grok. No API key and no second bill. Cicero starts the program you are signed in to, and each agent is asked for its own list of models.", p2, "#F4EAD3")

# 3: a stranger's text stays text
rows = []
for i, (key, title, sub) in enumerate([("no tools", "The agent cannot act", "it starts without tools, in an empty folder"), ("no HTML", "An answer is shown as text", "nothing in it can script the window"), ("no log", "Your text is written nowhere", "a log line has sizes, times and names"), ("clipboard", "Left as it was", "pictures and files too, also after an error")]):
    y = 34 + 86 * i
    rows.append(f'<rect x="730" y="{y}" width="806" height="72" rx="10" fill="#3D1A12"/><rect x="730" y="{y}" width="10" height="72" rx="5" fill="{RED}"/>'
                + text(766, y + 45, key, 26, SOFT, MONO, 600) + text(940, y + 31, title, 23, IVORY, weight=700) + text(940, y + 58, sub, 20, MUTED))
p3 = headline(["A stranger's", "text stays", "text."], IVORY) + rows
svg("p3-text.svg", 400, "A stranger's text stays text. No tools: the agent starts without tools, in an empty folder. No HTML: an answer is shown as text. No log: your text is written nowhere. Clipboard: left as it was, pictures and files too, also after an error.", p3, DARK)
