# Below Stairs, Above Stars

A sci-fi visual novel written in Rust, with every image painted in code.

You are Marlowe, head of household to the Honourable Peregrine Varrow, heir to
the Thistlemere estate on the O'Neill cylinder Halcyon Reach. He turns twenty
tomorrow. Lord Solberg has arrived from Meridian Spindle with forty trunks, his
own bottled air and an ultimatum, and both houses have their fists up over a
comet.

Your job is to survive the heir's Views (weightless soup, a swan with a naval
commission, a duel over the word "goose") while working with Lord Solberg's
servants to stop the war: letting the right thing be overheard by the right
lord. Tell a lord what his rival *needs* and he starts naming a price. Tell him
where his rival is *weak* and he reaches for a weapon.

Six chapters, five endings.

| | |
|---|---|
| ![Title](docs/title.png) | ![Pantry](docs/pantry.png) |
| ![Dock](docs/dock.png) | ![Garden](docs/garden.png) |
| ![Choice](docs/choice.png) | ![Summit](docs/summit.png) |

The game comes with a browser story editor, so you can write your own stories
for it: characters with daily schedules and goals, quests, crafting, a map,
places to explore, cutscenes, sound, and 3D places to walk through.

## Contents

- [Quick start](#quick-start)
- [Playing](#playing)
  - [Controls](#controls)
  - [Saves](#saves)
  - [Settings, stats, journal and decisions](#settings-stats-journal-and-decisions)
  - [Where your files go](#where-your-files-go)
- [Writing a story](#writing-a-story)
  - [The editor](#the-editor)
  - [The story file in brief](#the-story-file-in-brief)
  - [Features](#features)
  - [The library, history and files](#the-library-history-and-files)
- [Art, sound and AI](#art-sound-and-ai)
- [3D and VR](#3d-and-vr)
- [Godot export](#godot-export)
- [Command line](#command-line)
- [For developers](#for-developers)
- [Testing](#testing)

## Quick start

**Requirements.**

- Rust 1.88 or newer (the locked dependencies need it; 1.89 for
  `--features world3d` or `vr`). Cargo.toml does not set a `rust-version`.
- On Linux: an X server or XWayland (the window is X11 only), with the X11
  runtime libraries (libX11, libXcursor); `libasound2-dev` and `pkg-config`
  to build with sound; a C compiler.
- `--no-default-features` builds without sound, and then ALSA is not needed:
  `cargo run --release --no-default-features`.
- Release builds use LTO, so the first one is slow to link. The 3D build
  (`--features world3d`) is a large dependency and takes several minutes the
  first time. Debug builds are already optimised (`opt-level = 2`).

**Three commands.**

```bash
cargo run --release                                          # play the built-in story
cargo run --release -- --editor                              # write: the story editor in your browser
cargo run --release -- --story assets/example_adventure.txt  # try the adventure example
```

**Opening an example in the editor.** `--editor --story assets/example_goals.txt`
opens that file as the editor's main story. The editor saves over the example
file itself. Its pictures, sound and 3D places go in `assets/enhanced/`,
`assets/audio/`, `assets/paintings/` and `assets/world/`, and its prompts,
workflows and voices in `assets/art.json`, all shared with `assets/story.txt`. Its saves go in `assets/saves/example_goals/`, and the runs
you start with Play keep theirs in `assets/saves/example_goals/playtest/`.

## Playing

### Controls

F1 (or `?`) shows every key the current story uses. A row marked "if the story
has..." is shown only when the story has that part.

| Does | Window (2D) | In a 3D place | VR controllers |
|---|---|---|---|
| Go on; take the choice that is lit | Enter, Space, Z, click | same | either trigger |
| Light a choice or a row | Up / Down (or W / S), mouse | Up / Down, mouse | right stick up / down |
| Skip lines read before | Ctrl (held) | same | - |
| Skip on and off | K | same | - |
| Auto-advance on and off | A or F2 | F2 (A walks; A still works over a painting) | - |
| Back one line, with everything as it was then | Backspace | same | - |
| History (Page Up / Page Down, Home / End) | H, wheel up, Page Up | same | - |
| Hide the text box | Tab (held), or right click until the next | Tab (held); right click without a drag | - |
| Quick save / quick load | F5 / F9 | same | - |
| Save / load screen (Delete or X deletes) | Shift+F5 / Shift+F9 | same | - |
| Settings | O | same | - |
| Journal: quests and goals (if the story has them) | J | same | - |
| Your decisions so far | L | same | - |
| Who has what (if the story has things) | I | same | - |
| Crafting (if the story has recipes) | C | same | - |
| The map (if the story has one) | M | same | - |
| Sound on and off (if the story has no map) | M | same | - |
| Stats | T | same | - |
| Console: cheats and commands | `` ` `` or F8 | same | - |
| Skip the rest of a cutscene (if the story has cutscenes) | Esc (held 1 s) | same | - |
| Exploring (if the story has places to explore): next, last, nearest hotspot | Tab, Shift+Tab, arrows | same | - |
| Exploring (if the story has places to explore): take an item, put it away | I / right click / Esc | same | - |
| Walk, turn, look round (Shift: run) | - | W A S D, Q / E or Left / Right, right drag | left stick; right stick sideways turns 30 degrees |
| Back; the title (asks first if play would be lost); on the title, quit | Esc | same | - |
| These controls | F1 or ? | same | - |
| Fullscreen / screenshot | F11 / F12 | same | - |

In VR only the controls in the last column are on the controllers; the
keyboard and mouse do everything else (a `travel` map also takes the stick and
trigger).

On the screens the keys open:

- **Map:** the arrows pick the nearest place that way, Enter or a click goes
  there, M or Esc closes it.
- **Journal:** Left / Right or a click on a tab turn the page, Up / Down
  scroll.
- **Crafting:** Up / Down pick a recipe, Enter makes it, C or Esc closes.
- **Console:** type, Enter runs it, Esc closes.
- **Decisions:** Up / Down, Page Up / Page Down and Home / End scroll.
- **History:** Page Up / Page Down move five entries at a time.

- **The quick menu.** Over a line or a choice, a row of buttons along the foot
  of the text box does the same as the keys: Back, History, Skip, Auto, Save,
  Load, Settings, Journal, then Map and Craft if the story has them, and Help.
  A click on a button never moves the story on.
- **Rollback.** Backspace (or Back) goes to the line or choice before, with
  everything as it was then, up to 50 steps back. Nothing is saved, loaded or
  counted. Skip and auto-advance turn off. Loading or going to the title clears
  it.
- **Hiding the text.** A right click hides the text box until the next right
  click; a left click or Enter brings it back without moving on. It cannot be
  hidden on the title, a map, a place being explored, or under a menu.
- **History** keeps the last 200 lines and choices. Up / Down or the wheel move
  through it, Enter replays a line's voice, and Esc, H or Down past the newest
  close it.
- **Skipping** passes only lines read before, in any play-through, and stops at
  the first new one ("Unread text: skip stopped") unless Settings says "All
  text". It never passes a choice.
- **Auto-advance** waits the Auto delay plus 0.02 s a character, and waits for a
  line's voice to end.

The two meters at the top right of the built-in story are **Detente** (how
close the lords are to a deal) and **Suspicion** (how close you are to the
algae vats).

### Saves

There are five slots: **Auto**, **Quick** and **Slot 1** to **Slot 3**.

- The game saves into Auto by itself when a choice is shown, at a map stop, at
  a chapter card, on entering a place to explore, and when the window is
  closed. You cannot save into Auto yourself.
- F5 saves into Quick. F9 loads Quick, or else the newest save. Shift+F5 and
  Shift+F9 open the save and load screens (Load also works on the title). Each
  row shows the chapter, the day and time in a story with a clock, how long
  ago, and the start of the last line.
- Saving over a slot, deleting one (Delete, X or the row's [x]), and loading
  when there is unsaved play all ask first. Y / N, or the Yes and No buttons.
- **Continue** on the title loads the newest save.
- A save keeps the scene and the line, everything the story has changed, the
  camera and stage, the decisions, this run's stats and the last 50 history
  entries. A load brings them all back.
- If the story was edited since, the save resumes at the same command, or the
  same line, or as far into the scene as it can, and says so. A save from
  another story is refused.
- You can save at a line, a choice, the map, a chapter card or a place being
  explored; elsewhere the game says "Cannot save here".

### Settings, stats, journal and decisions

**Settings** (O, or on the title) has Text speed (Slow, Normal, Fast,
Instant), Auto-advance, Auto delay (0.5 to 5 s), Music and Voice volume, Sound,
Fullscreen, Skip ("Read text only" or "All text") and Text box opacity.
Left / Right, a click on `<` or `>`, the wheel, or Enter change a value; Esc or
O closes. Fullscreen uses the screen size it can read on Linux; elsewhere, or
if it is wrong, give `--screen 2560x1440` or `BELOW_STAIRS_SCREEN=2560x1440`.
**Stats** (T, also on the title) shows this run and all runs: time, lines,
words, choices, scenes, endings found (by name, the rest as `???`), goals,
quests, things made, places, cutscenes, cheats, saves and loads. The
**journal** (J) has "Your quests" (under way, completed, failed, not yet taken
up, with objectives ticked and deadlines) and "Others' goals" (what the
characters you know of are up to, and the rumours heard). **Your decisions**
(L, from the journal, or "L: Your decisions" at an ending) lists every choice
made, with the options not taken, and every place gone to, thing made, quest
taken up or ended, person talked to and cheat used, grouped by chapter card.
Saves keep it.

### Where your files go

"The story's folder" is the folder that holds the story file. Run from the
repository, the default story is `assets/story.txt`, so its folder is
`assets/`.

| Path | Written by | Purpose | Safe to delete? |
|---|---|---|---|
| `saves/` in the story's folder (`saves/<name>/` for a file not called `story.txt`) | game | `auto.sav`, `quick.sav`, `slot1-3.sav`, `read.txt`, `stats.txt` | Loses saves, skip memory and lifetime stats |
| `~/.local/share/below-stairs/built-in/` (`$XDG_DATA_HOME`) | game | saves of the built-in story, used when there is no `./assets/story.txt` | As above |
| `.../saves/playtest/` | game started by the editor's Play | test runs' saves, read lines and stats, apart from yours | Yes |
| `read.txt` in the save folder | game | lines already read, for skipping | Yes; every line is unread again |
| `stats.txt` in the save folder | game | totals over all runs | Yes; totals restart |
| `~/.config/below-stairs/settings.txt` (`$XDG_CONFIG_HOME`) | game (not headless runs) | your settings | Yes; defaults return |
| `screenshots/` in the current directory | game, F12 | `screenshot_0001.png` and so on | Yes |
| `<story file>.bak` (e.g. `story.txt.bak`) | editor, first save of each session | the file as it was before | Yes |
| `.history/` in the story's folder (`.history-<name>/` for other names) | editor | earlier versions and `labels.json` | Yes, but they are gone |
| `<story file>.locked` | editor, Manage > Lock | marks the story locked | Deleting it unlocks the story |
| `art.json` in the story's folder | editor | the story's prompts, workflows and voices | Loses those choices |
| `enhanced/` | editor (ComfyUI), `enhance.py` | pictures that replace paintings | The game falls back to its own paintings |
| `audio/`, `audio/samples/` | editor (ComfyUI, uploads) | music, voice lines, voice samples | The story goes silent |
| `paintings/` | editor (AI places) | the story's own painted places | **No**, if a scene uses them: the story will not start |
| `world/`, `world/models/` | editor World view, `--edit-world` | the story's own 3D places and models | Built-in places fall back to the game's own |
| `.removed/` under `enhanced/`, `audio/`, `world/`, `world/models/` | editor (Revert, tidy-up, reset) | files set aside | Yes (Manage's "Free..." does it) |
| `stories/<id>/` (`--stories DIR`) | editor library | other stories, each with its own folders | Deletes that story |
| `stories/.removed/` | editor, removing a story | removed stories, restorable | Yes (Manage deletes them for good) |
| `godot/` beside the main story's folder (`./godot/` for `assets/story.txt`), or `stories/<id>/godot/` | editor Manage > Write the Godot project | the Godot project | Yes (write it again); for `assets/story.txt` it is the repository's template folder |
| `world/<place>.json.unreadable` | `--edit-world` | a place file that could not be read, set aside | Yes |
| `comfyui/guides/` | `enhance.py export` (`--export-guides`) | guide PNGs for ComfyUI | Yes |
| `painting.png` in the current directory | `--render-painting` (default `--out`) | the rendered painting | Yes |
| `comfyui/config.json` (`--comfy-dir`) | editor's Art view | ComfyUI server, checkpoint, ControlNet | Yes; the built-in config returns |

An old `below_stairs.sav` in the working directory is still offered by
Continue; nothing writes it any more.

## Writing a story

### The editor

```bash
cargo run --release -- --editor
```

The editor is a local web page (`http://127.0.0.1:7878/`) that edits the story
file directly; the game reads that file each time it starts, so there is
nothing to rebuild. It listens on 127.0.0.1 only and refuses requests from
other web pages. `--story FILE` chooses the main story (created from the
built-in story if missing), `--port N`, `--no-browser`, `--stories DIR` (the
library, default `stories`), `--comfy-dir DIR` and `--job-timeout SECS` set the
rest.

![Editor: the main graph, one panel per chapter](docs/editor.png)

The graph in the middle shows every scene as a box: gold lines are choices,
blue conditions, grey jumps, dashed a fall-through to the next scene, dotted
green the map and dotted orange exploring. Drag a port onto a scene to reroute
it, or onto empty space to make a new scene. Chapters are panels with a double
border that list their ways in and out and the range of change they pass out;
double-click one to open it. The panel on the right edits the selected scene's
blocks. The top bar opens the other views:

| View | What it is for |
|---|---|
| Graph | Scenes, chapters, consequences, "Comes from" under each scene's name |
| Cast | Name, colour, portrait, look, own properties; 3D appearance; schedule and interruptions; goals; ✦ Create with AI |
| Properties | Every property, where it changes, start value, meter; what characters have, and who starts with what |
| Quests | The player's quests and objectives, and the recipes |
| Scenes | This story (title, player, clock, 2D or 3D places, cheat codes), the scene list, ✦ New place with AI |
| Art | Backgrounds and portraits through ComfyUI |
| Sound | Voices per speaker, music tracks |
| World | The 3D place editor, with its own undo and save; ✦ Make with AI |
| Map | Place pins, paths, journey times, when places are shown or open |
| Hotspots | A place's painting: draw clickable boxes, uses, who can be talked to |
| Manage | Figures, earlier versions, Lock, every story, the Godot project, removed stories |

![Editor: inside a chapter](docs/editor-chapter.png)

The help panel (`?` or F1) lists these keys:

| Keys | What |
|---|---|
| Ctrl+S | Save the story (in the World view: save the place) |
| Ctrl+Z / Ctrl+Shift+Z | Undo / redo (in the World view, the place's own undo and redo; Ctrl+Y redoes there too) |
| Ctrl+F | Find and replace; Enter / Shift+Enter step to the next / previous match |
| Ctrl+P or Ctrl+K | Jump to a scene or chapter by part of its name, its chapter or its first line |
| Alt+← / Alt+→ | Back / forward through the scenes visited |
| F8 / Shift+F8 | The next / previous problem |
| ? or F1 | This help |
| Esc | Close a dialog; in the Map, Hotspots or World, let go of what is picked; then back to the graph |
| ↑ / ↓ | Select the block above / below (not while typing) |
| Alt+↑ / Alt+↓ | Move the selected block up / down |
| Ctrl+D | Duplicate the selected block (with none selected, the scene) |
| Delete | Remove the selected block (with none selected, the scene); in the Map, Hotspots and World, what is picked |
| Ctrl+C / Ctrl+V | Copy the selected block or scene / paste it after the selected block or as a new scene, in this story or another |
| Ctrl+Enter | In a line: start the next line, spoken by the other person in the exchange |
| Arrows (Shift: farther) | In the Map and Hotspots: nudge what is picked |
| G | In the World view: snapping to the grid on or off (hold Alt while dragging to place freely) |

- **Find** (Ctrl+F) searches lines, choices, cards, endings, notes, goals,
  cheat codes, quests, recipes, hotspots and map places, and the names of the
  story, characters, things, properties, chapters and music. Options: Match
  case, Whole word, Regex (the replacement may use `$1`, `$2` and `$&`), and
  Whole story / This chapter / This scene. Ids are found but never replaced.
  Replace all is one undoable step.
- **Problems** are checked as you type, by the same checks the game runs. The
  problems button counts them; click a row to go there, or step with F8 /
  Shift+F8. "Errors only" leaves warnings out.
- **Undo** covers every change (up to 200 steps). If the file changed on disk
  since you opened it, saving asks before replacing it. Unsaved work is kept in
  the browser and offered back if the page closes. Renaming an id changes
  everything that uses it, and a quest, recipe or property still in use cannot
  be deleted. The editor reopens the story, scene, chapter, zoom and tab you
  left.
- **▶ Play** saves and starts the game at the scene called `start`. **▶ Play
  from here** starts at the selected scene. **with...** beside it first sets the
  state to start in: properties, the clock, events, who has what, goals,
  quests and objectives, places visited, recipes made, hotspots taken, and the
  place to start in (remembered per story in the browser). **▶ Play here**, on
  a map place or beside a place's hotspots, starts in that place. Play refuses
  while there are errors. To playtest 3D places, start the editor from a 3D
  build: `cargo run --release --features world3d -- --editor`.

### The story file in brief

A story is a plain text file, one element per line, fields split by `|`. The
header declares the cast and properties; each scene starts with `*label`; the
story begins at the scene called `start`. `n` is the narrator. This one plays
as it stands:

```
# A short story: two characters, a property, a choice and an ending.
title The Cellar Key | a short example

character m | Marlowe | #96e6a0 | -
character q | Quince | #ffd27f | q

var trust | Trust | 0 | meter=3 good

*start
bg pantry
show q neutral left
n: The pantry. Quince has the cellar key.
choice
- [trust >= 1] Remind Quince of the favour => favour
- Ask nicely => ask
*ask
q: Ask me again tomorrow.
add trust 1
if trust >= 1 goto start
*favour
end The key | Quince hands it over.
```

The first option is offered only once `trust` is at least 1. A condition is
always **one comparison** (`name op number`, with `==`, `!=`, `>=`, `<=`, `>`
or `<`); there is no `and` or `or`. A line that cannot be read is kept as an
`UNPARSED:` comment and reported. `--format-story` rewrites a file in the
editor's layout.

[docs/story-format.md](docs/story-format.md) is the full reference: every kind
of line, the scene blocks, the names a condition can test (`clock`,
`event.x`, `@who`, `who.thing`, `quest.x`, `visited.x` and the rest) and the
actions that goals, cheats, quests, recipes and hotspots share.

### Features

Each feature is optional. The story-file lines are summarised here; see
[docs/story-format.md](docs/story-format.md) for their parts.

| Feature | Story-file lines | In the editor | Example story | What the player sees |
|---|---|---|---|---|
| Chapters | `chapter`, `# @chapter` | Graph panels; a scene's Chapter menu | `assets/story.txt` | Nothing: they only organise the editor |
| Schedules | `clock`, `schedule`, `interrupt`; `time`, `pass`, `event` | Cast: Schedule, Interruptions; Scenes > This story: clock | `example_schedule.txt` | The clock; people arrive and leave on their own |
| Holdings | `attribute`, `item`, `info`, `holds`; `give`, `copy`, `grant`, `trade` | Properties > What characters have | `example_holdings.txt` | Changes announced; I shows who has what |
| Goals | `goal`, `step`, `on` | Cast: Goals | `example_goals.txt` | "Quince sets out: ...", rumours; the journal |
| Cheats and the console | `cheat` | Scenes > This story > Cheat codes | `example_goals.txt` | `` ` `` / F8 console; counted in stats |
| Player | `player` | Scenes > This story > plays as | `example_adventure.txt` | Their things are the inventory |
| Quests | `quest`, `about`, `objective`, `on quest`; `quest start/done/fail/meet` | Quests tab; Quest block | `example_adventure.txt` | "New quest: ..."; the journal's Your quests |
| Crafting | `recipe` | Quests tab: Recipes | `example_adventure.txt` | C screen; putting two items together |
| Map and travel | `map`, `map_place`, `map_path`; `travel` | Map view | `example_adventure.txt` | M map, locked places, journey minutes |
| Explore and hotspots | `spot`, `use`, `talk`; `explore`, `return` | Hotspots view | `example_adventure.txt` | Clickable painting, inventory strip |
| Cutscenes and staging | `cutscene`; `camera`, `shake`, `letterbox`, `wait`, `fade`, `walk` | The tick under a scene's name; Staging blocks | `example_adventure.txt` | Plays by itself; HOLD ESC: SKIP |
| Sound | `track`; `music` | Sound view; Music block | `assets/story.txt` | Music loops; voiced lines |
| 3D places | `render`, `model` | World view; Places are shown as; Cast > In a 3D place | none | A room to walk through (3D build only) |

The example stories are in `assets/`. Try one with
`cargo run --release -- --story assets/example_schedule.txt`.

**Schedules.** A character is at the place of the latest schedule entry that
has come, and goes `away` when it says so. An interrupt overrides the schedule
while its condition holds (the first listed wins). A scene's own `show` and
`hide` win over a schedule. Arrivals and departures are announced; in a 3D
place the people stand in the room.

**Holdings.** An attribute is a number about a person, an item how many of
something they carry, and information something they know. `give` hands it
over (nobody gives more of an item or information than they have, an
attribute just shifts by the amount, and nobody is given information they
already know), `copy` duplicates it, `trade` happens
only if both have what they offer. Conditions read `who.thing`. Things marked
`hidden` are tracked but never shown.

| | |
|---|---|
| ![Two characters in the pantry because their schedules say so](docs/schedule_game.png) | ![The game's "who has what" panel](docs/holdings_game.png) |
| ![A character's schedule in the editor](docs/editor_schedule.png) | ![Defining things in the editor](docs/editor_holdings.png) |

**Goals.** A character works through a goal's steps in order as the story's
time passes (a minute at a time on the clock, or a line at a time without
one). A goal can start on a condition, succeed when its `done` conditions
hold, fail on a condition or a deadline, and have outcomes either way.
Conditions read `goal.who.id` (0 not over, 1 succeeded, -1 failed).

**Cheats and the console.** The console accepts the story's cheat codes (case
and spaces do not count), and these commands: `help`, `set <id> <n>`,
`add <id> <n>`, `give <who> <thing> <n>`, `time <HH:MM>`, `goto <scene>`,
`travel <place>`, `cutscene <scene>`, `quest <id> start|done|fail`,
`meet <quest> <objective>`, `craft <recipe>`, `finish` (or `done`)
`<who> <goal>`, `fail <who> <goal>`, `goals` (the journal with hidden goals
too) and `reveal` (everything in the ledger). Every cheat code or command that works (not
`help`) marks the run as cheated and is logged as a Cheat decision.

**Quests and crafting.** A quest succeeds when every objective that is not
`optional` is met and its `done` conditions hold. A recipe uses up what it
`needs`, keeps its `tools`, and can be limited to a place and to when it is
`known`; making one takes its minutes. Recipes, and taking or using things
while exploring, need a `player` line. In the
explore strip, putting two items together makes a known recipe that uses both.

**Map and explore.** A `travel` block stops for the player to pick an open
place; while the map's `roam` condition holds, M opens it at any line or
choice. An `explore` block shows the place's painting with its hotspots until
a hotspot, a use or a talk leads on. If nothing there can lead on, the story
goes straight past.

**Cutscenes.** A scene whose first line is `cutscene <condition>` plays by
itself when the condition holds, once (or `every` time), the highest
`priority` first, and then the story comes back to where it was. Lines move on
by themselves; holding Esc for a second skips the rest. Of the staging blocks,
only `wait` and a timed `fade` hold the story.

**Chapters** organise the editor only; the game plays the same without them.
Put a scene in one with the Chapter menu at the top of its panel, or drag it
from the Scenes list onto a chapter panel. **+ Chapter** adds one, and
**Chapters from chapter cards** groups a story that has none. Dissolving a
chapter returns its scenes to the main graph.

### The library, history and files

The story menu switches between stories. The main story is the `--story` file;
the others are `stories/<id>/story.txt` (`--stories DIR`), each with its own
cast, art and sound. **+ New story...**, **Duplicate** (art, sound, places and
paintings too) and **Remove** (to `stories/.removed/`, restorable; not the
main story) are in the menu. A story's title and subtitle are shown on the
game's title screen. To play a library story:
`cargo run --release -- --story stories/<id>/story.txt`.

![The Manage view](docs/editor_manage.png)

**Manage** has:

- **Figures** for the open story: scenes, lines, words, choices, endings and
  lines per speaker.
- **Earlier versions**, kept in `.history/`: one automatically at most every
  five minutes (the newest 30 kept), one whenever a save replaces the story
  wholesale, and named ones ("Take a snapshot now") that are never thinned.
  Restore shows a version as an unsaved, undoable change.
- **Lock**, which writes `<story file>.locked`. A locked story cannot be saved
  or removed, and its pictures, recordings, voices, 3D places and history
  cannot be changed; snapshots and exports still work. The game ignores it.
- **Every story** with its size (story, art, sound, set aside) and last save:
  Open, Duplicate, **Free...** (delete the set-aside files and the session's
  `.bak`) and Remove. Then **Write the Godot project**, and the removed
  stories, to restore or delete for good.

The menu's **Files** group moves stories in and out as single files. Unsaved
changes are saved first.

| Entry | File | Holds |
|---|---|---|
| Export this story | `<name>.story.json` | the story, its art and sound choices, and its own paintings |
| Export with its art and sound | `<name>.bundle.json` | the same, plus pictures, recordings, voice samples, 3D places and models |
| Export as a story text file | `<name>.story.txt` | the plain text the game reads |
| Godot game (three entries) | `<name>.godot.zip`, `<name>.godot-2d.zip`, `<name>.godot-3d.zip` | see [Godot export](#godot-export) |
| Import a story from a file | any `.json` above, or a `.txt` | always a **new** story |

```json
{
  "format": "below-stairs-story",
  "version": 1,
  "story": { "title": "...", "characters": [], "vars": [], "scenes": [] },
  "prefs": { "prompts": {}, "workflows": {}, "voices": {} },
  "files": { "enhanced/bg_vista.png": "<base64>" }
}
```

`story` is exactly what the editor edits. On import, `files` may carry only
`enhanced/*.png`, `audio/*`, `audio/samples/*`, `paintings/*.json`,
`world/*.json` and `world/models/*.glb|gltf`, with plain names; anything else is
left out and reported. A file from a newer version or another format is
refused, pictures over 8192 pixels a side are left out (and reported), and one
file can be up to 500 MB. An import cannot write outside its own new folder, but read a story
from elsewhere before you play it.

## Art, sound and AI

**Paintings.** All the game's art is painted in code: seven places (pantry,
axis, dock, vista, vista_night, ballroom, study), seven characters (`p v s q t
c a`, the last a swan) with six expressions each (neutral, smile, worried,
angry, smug, shock). A story's own places are painting files,
`paintings/<name>.json` beside the story: layers of simple shapes (gradient,
rect, soft, ellipse, poly, line, glow, stars) and hand-painted marks (stroke,
wash, hatch, dabs). The brush engine (`src/brush.rs`, after
[aibrush](https://github.com/neokrasav4ik/aibrush)) has nine brushes: flat,
narrow_flat, round, soft, dry, liner, fan, ragged and knife, with pressure, and
a paint load from 0 (a clean brush that only blends) to 1.

```bash
cargo run -- --render-painting stories/<id>/paintings/<name>.json --out <name>.png --style oil
```

(a painting file that the editor's ✦ New place with AI made for a story).

**Art styles** decide how a model is told to paint a place, the surface the
game gives the finished painting (relief, canvas weave, paper grain, or a few
dithered colours), and the words added to ComfyUI prompts. `--style` takes the
id: `matte`, `oil`, `impressionist`, `watercolor`, `ink`, `pixel`, `poster` or
`woodblock`.

**The AI dialog** makes a character (Cast: ✦ Create with AI), a place
(Scenes: ✦ New place with AI, optionally also built as a 3D room), or an
object for the open 3D place (World: ✦ Make with AI). It asks Claude or a model you run
with [Ollama](https://ollama.com). A character comes back as one of the six
human figures, recoloured and reshaped, with its description kept as its
ComfyUI prompt. A place comes back as a painting file. An object is up to 200
parts and 4 lights. Everything is checked and cleaned before use. While it
works, **Stop** gives up; **Try again** keeps the earlier tries as thumbnails.

| Variable | Does |
|---|---|
| `ANTHROPIC_API_KEY` | the Claude key (sent only in a request header) |
| `ANTHROPIC_AUTH_TOKEN` | used as a Bearer token when there is no API key |
| `ANTHROPIC_BASE_URL` | send Claude requests elsewhere (default `https://api.anthropic.com`) |
| `OLLAMA_HOST` | where Ollama is (default `127.0.0.1:11434`) |

```bash
ANTHROPIC_API_KEY=... cargo run --release -- --editor
```

The default Claude model is the code's `CLAUDE_MODEL`, `claude-opus-5-5`; type
another model id in the dialog to use it. For Ollama, pull a model first; the
dialog lists the ones it has. Larger models paint better places.
`python3 tools/mock_ai_server.py` runs a stand-in for both; point
`ANTHROPIC_BASE_URL` and `OLLAMA_HOST` at the address it prints.

**ComfyUI.** The editor's **Art** view sends any background or character
expression through ComfyUI, and the **Sound** view makes music and voice lines
the same way. Set the server address at the top of the Art view; it, the
checkpoint and the ControlNet are written to `comfyui/config.json` (or
`--comfy-dir DIR`), shared by every story. Jobs run one at a time (neutral
portraits before expressions; each job limited by `--job-timeout`, default
1800 s). **Revert** sets a picture aside in `enhanced/.removed/`. Per-story
choices go in `art.json`. Eleven workflows come built in, as
`comfyui/workflows/*.json`: three for backgrounds (faithful, reimagined,
refined), two for portraits, one for expressions (from the enhanced neutral),
two for music (Stable Audio Open, ACE-Step) and three for voices (ElevenLabs
stock or cloned, both paid partner nodes, and a local F5-TTS clone).

A workflow file needs a `title`, a `kind` (background, sprite, expression,
voice or music), a `prompt` graph with `$placeholders`, and an `output_node`.
`COMFY_ORG_API_KEY`, when set, is added to every job the editor queues (the
partner nodes need it). `python3 tools/mock_comfy_server.py` runs a stand-in.
For the built-in story, `comfyui/enhance.py` does the image jobs in bulk:

```bash
python3 comfyui/enhance.py export    # guides, via --export-guides comfyui/guides
python3 comfyui/enhance.py run       # results into assets/enhanced
```

No workflow has been run on a real GPU; see [comfyui/README.md](comfyui/README.md).

**Where the game looks for enhanced art** (`bg_<place>.png`,
`spr_<character>_<expression>.png`, any size), first match wins:

1. `--procedural`: none, every picture is painted.
2. `--art-dir DIR`.
3. With `--story FILE`: `enhanced/` beside the file, else none.
4. Without `--story`: `$BELOW_STAIRS_ART`, then `./assets/enhanced`, then
   `assets/enhanced` beside the executable.

So `BELOW_STAIRS_ART` is ignored whenever `--story` is given, and by the
editor and its Play runs.

**Sound** is read from `audio/` beside the story: `music_<track>.<ext>` loops
from a `music <track>` block until the next (`music off` stops it), and
`voice_<who>_<hash>.<ext>` plays with that speaker's exact words (reword a line
and it needs recording again). FLAC, MP3, Ogg and WAV are read; anything
missing is silent. In the Sound view each speaker gets a stock voice or one
cloned from a sample you upload (kept in `audio/samples/`), and music tracks
are described and generated. "Tidy up old recordings" sets aside the files of
lines that were cut or reworded.

| | |
|---|---|
| ![The Art view](docs/editor-art.png) | ![The Sound view](docs/editor_sound.png) |

## 3D and VR

A story's places can be shown as paintings or as 3D rooms to walk through,
drawn by [Bevy](https://bevyengine.org). The story plays the same way; in a 3D
place the cast stand in the room as cut-outs that turn to face you, or as 3D
figures or glTF models.

```bash
cargo run --release --features world3d -- --story mystory.txt
cargo run --release --features vr -- --vr
```

| | |
|---|---|
| ![The servants' hall](docs/world_pantry.png) | ![Breakfast at the axis](docs/world_axis.png) |
| ![The arrivals dock](docs/world_dock.png) | ![The terrace](docs/world_vista.png) |
| ![The ballroom](docs/world_ballroom.png) | ![A place left as a painting](docs/world_study.png) |

- The 3D presenter starts only for a story with a `render` line that makes a
  place 3D (or with `--vr` or `--edit-world`). Neither `assets/story.txt` nor
  the examples have one, so add `render 3d` to try it. A build without the
  feature shows the paintings and says so once; `--2d` does that on purpose.
- The seven built-in places have 3D builds in `assets/places/`. A story keeps
  its own in `world/<place>.json`, with models in `world/models/` (a `.glb`, or
  a self-contained `.gltf`; animations are not played).
- A character is a cut-out by default; `model q | figure` builds a 3D figure
  from their look, and `model q | quince.glb | 1.2` uses a model file.
- Keys that differ from 2D: see the table under [Controls](#controls). Left /
  Right turn, except while a menu, the history, a question, the console or the
  map is open, or in a painted place being explored. Nobody walks while a menu
  or the map is open.
- **Known limits.** A place being explored shows its painting. `camera`,
  `shake` and `walk` do nothing in a 3D place (the walker simply stands in the
  new place); letterbox, fade and wait work.
- **VR** goes through OpenXR (SteamVR, Monado and others). The 2D frame hangs
  as a panel about two metres ahead and comes round once you turn well away;
  painted places and the title are shown on a large screen in a dark room.
  Real steps move you; on Vive wands, press the left trackpad to walk. Bindings are suggested for Oculus Touch, Valve Index,
  HTC Vive, Windows Mixed Reality and the simple controller. Without a runtime
  it falls back to the desktop view. On Linux the loader must be findable as
  `libopenxr_loader.so` (the `libopenxr-dev` package provides it). It has been run only against Monado's simulated
  headset (`tools/vr_check.sh`), not on real hardware. The 3D pictures here
  were made on a software renderer (`tools/world3d_shots.sh`).

| | |
|---|---|
| ![3D figures standing in for the cast](docs/world_figures.png) | ![A story's own place, with a model file and a 3D figure](docs/world_own.png) |
| ![The ballroom in the headset](docs/world_vr.png) | ![A painted scene in the headset](docs/world_vr_painting.png) |

**The World view** in the editor builds a place from boxes, cylinders,
spheres, capsules, lamps, a sun, no-go areas and model files. The green post
is where you start, the red, yellow and blue posts where the cast stand, the
green outline the walkable floor. Snapping (G, on by default; Alt while
dragging places freely) keeps to a grid of 0.1, 0.25, 0.5 (default) or 1 m
and turns of 15, 45 or 90 degrees. Parts named alike before a colon
(`clock: case`, `clock: face`) move together. Click to select; drag to move
across the floor (Shift: up and down); drag empty space to look around, scroll
to zoom, right-drag to slide. "See in" (on by default) hides a ceiling or wall
between you and the room. The panel sets position, size, turn, colour, glow,
roughness, metal, solid and shadow. "The game's own" goes back to the built-in
place, setting this story's version aside.

| | |
|---|---|
| ![The World view on one of the game's own places](docs/editor_world.png) | ![Building a room in the World view](docs/editor_world_new.png) |

**Editing a place from inside it.** `--edit-world [PLACE]` (a world3d build,
add `--vr` for a headset) stops the story and lets you walk about and edit;
with no place named it edits the first 3D place the story reaches (`--start`
a scene to choose). Saving
writes the story's `world/<place>.json`, the same file the World view edits.
If that file cannot be read the game's own place opens, and the first save
sets the bad file aside as `<place>.json.unreadable`.

| Desktop | Headset | Does |
|---|---|---|
| hold left mouse | hold grip | carry what you point at |
| wheel while carrying | turn your hand | turn it |
| + / - | the other stick up / down, while carrying | a tenth bigger / smaller |
| Ctrl+D | A or X while carrying | copy |
| Delete | B or Y | delete what you point at |
| 1 2 3 4 | trigger (A or X when not carrying picks the shape) | add a box, cylinder, sphere or capsule |
| Ctrl+Z | menu | undo (100 steps) |
| Ctrl+S | hold menu | save |
| G | thumbstick click | grid snapping on / off |
| [ / ] | thumbstick click, while carrying | finer / coarser grid |
| T | | turn step 15, 45 or 90 degrees |
| W A S D, Q / E, right drag | as when playing | walk and look |
| Esc (twice with unsaved changes) | | leave |

On an Index controller the left B is the menu button (so only the right B
deletes); a Vive wand has only grip, trigger and menu.

![Editing the study from inside it](docs/world_edit.png)

## Godot export

The game can be written as a Godot 4.3+ project:

```bash
cargo run --release -- --story assets/story.txt --export-godot out/below-stairs --godot-mode 2d   # or 3d, or story
```

or from the editor: the story menu's **Godot game** entries download a zip (as
the story sets places, all 2D, or all 3D), and **Manage > Write the Godot
project** writes `godot/` (for the main story, beside its folder: `./godot/`
for `assets/story.txt`) or `stories/<id>/godot/`. It always rewrites
`story/story.json` and `README.txt`. `project.godot`, the scenes and GDScript,
the `art/bg/` and `art/portraits/` pictures, each 3D place as
`places/<place>.tscn` (with `Spawn`, `CastLeft`, `CastCentre` and `CastRight`
markers to keep), the models and the audio are written only if missing, or
again with `--force`. FLAC is converted to WAV, again when the recording is
newer (a build without sound cannot, and says so). Play it with
`godot --path DIR`, or open it with `godot --path DIR --editor`. `scenes/`
holds the 2D stage and HUD to restyle; `scripts/story_vm.gd` runs the story
and `game.gd` presents it.

The Godot game plays only part of a story. The export prints notes, and the
project's `README.txt` lists under "Not in this Godot build" what that story
has that Godot skips; conditions on `quest.`, `goal.`, `visited.`, `crafted.`,
`seen.` and `spot.` read 0 there. Its keys are Enter to go on, Esc for the
title, I for who has what and M to mute. `tools/godot_check.sh` compares its
runs with the Rust game's; Godot was not available where this README was
checked, so that has not been run.

| | 2D window | 3D presenter | VR | Godot |
|---|---|---|---|---|
| Saves | yes | yes | keyboard | no |
| History, rollback | yes | yes | keyboard | no |
| Skip / auto | yes | yes (auto on F2) | keyboard | no |
| Schedules | yes | yes | yes | yes |
| Holdings | yes | yes | yes | yes, with the I panel |
| Goals | yes | yes | yes | no |
| Cheats, console | yes | yes | keyboard | no |
| Quests | yes | yes | yes | no |
| Crafting | yes | yes | keyboard | no |
| Map | yes | yes | yes (M to roam: keyboard) | no |
| Explore | yes | as the painting | as the painting | no |
| Cutscenes | yes | no camera, shake or walk | as 3D | no |
| Journal, stats, decisions | yes | yes | keyboard | no |
| Sound | yes | yes | yes | yes |
| 3D figures and models | no (portraits) | yes | yes | yes |

The `godot/` folder in the repository holds the template the exporter builds
in (`project.godot`, `main.tscn`, `scenes/`, `scripts/`, `tests/`) and an export
of the built-in story that is out of date; re-export to refresh it.

## Command line

`--help` prints these, by group. An unknown flag (with the nearest name
suggested) or a missing value exits 2.

| Flag | Does |
|---|---|
| **play** | |
| `--story FILE` | the story to play (default `assets/story.txt`, else the one built in) |
| `--save-dir DIR` | keep saves in DIR |
| `--silent` | no music or voices |
| `--window WxH` | the window's starting size (at least 160x90; it can be resized) |
| `--screen WxH` | the screen's size, for fullscreen |
| `--procedural` | paint every picture, ignoring enhanced art |
| `--art-dir DIR` | load enhanced art from DIR |
| `--help`, `-h` | the list |
| **starting state** | |
| `--start LABEL` | begin at this scene |
| `--set ID=N` | a property, `event.X`, `goal.WHO.ID`, `quest.ID`, `quest.ID.OBJ`, `visited.P`, `crafted.R`, `seen.S`, `spot.P.ID` or `WHO.THING` (repeatable) |
| `--time HH:MM` | the time of day |
| `--has WHO:THING=N` | someone holding N of a thing (repeatable) |
| `--place NAME` | the place to begin in |
| **headless & testing** | |
| `--autoplay LIST` | play with no window, taking these options (0,1,2...), then 0 |
| `--shots DIR` | with `--autoplay`, save screenshots into DIR |
| `--warnings` | print warnings as well as errors (stderr) |
| `--format-story` | rewrite the story file in the editor's layout |
| **editor** | |
| `--editor` | open the story editor |
| `--port N` | its port (default 7878) |
| `--no-browser` | do not open a browser |
| `--stories DIR` | the library (default `stories`) |
| `--comfy-dir DIR` | the ComfyUI folder (default `comfyui`) |
| `--job-timeout SECS` | the longest one ComfyUI job may take (default 1800) |
| **export** | |
| `--export-godot DIR` | write a Godot 4 project |
| `--godot-mode MODE` | `2d`, `3d` or `story` |
| `--force` | write the Godot project's scenes and pictures again |
| **3D & VR** | |
| `--2d` | paintings even where the story asks for 3D |
| `--vr` | in a VR headset (`--features vr`) |
| `--edit-world [PLACE]` | edit a place from inside it (`--features world3d`) |
| **art tools** | |
| `--render-painting FILE` | a painting file as a picture |
| `--out FILE` | where it goes (default `painting.png`) |
| `--style NAME` | the art style to paint it in |
| `--export-guides DIR` | every painting as a PNG guide for ComfyUI |
| **internal** | |
| `--playtest` | a run the editor starts; its saves go in `playtest/` |
| `--ledger` | the "who has what" panel open from the start |
| `--world-shot FILE` | a picture of the 3D world, then quit |
| `--world-shot-lines N` | ... after this many lines (default 1) |

A bad `--set` or `--has`, or a name the story lacks, is reported on stderr as
`ignored: ...` and the game still starts.

| Variable | Does |
|---|---|
| `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_BASE_URL`, `OLLAMA_HOST` | the editor's AI dialog (see [Art, sound and AI](#art-sound-and-ai)) |
| `COMFY_ORG_API_KEY` | Comfy account key, added to the editor's ComfyUI jobs |
| `BELOW_STAIRS_ART` | a folder of enhanced art, only when no `--story` is given |
| `BELOW_STAIRS_SCREEN` | the screen size for fullscreen (`--screen` wins) |
| `XDG_CONFIG_HOME` | where `below-stairs/settings.txt` goes (default `~/.config`) |
| `XDG_DATA_HOME` | where the built-in story's saves go (default `~/.local/share`) |
| `BSAS_SHOTS` | tests only: `cargo test every_screen` writes its screens here |
| `BSAS_VR_EDIT` | `tools/vr_check.sh`: try `--edit-world` instead |
| `BSAS_EXE` | `tools/world_edit_check.py`: the build to test |

**Headless runs.** `--autoplay` plays with no window, no settings file, and no
saves unless `--save-dir` is given. It prints `enhanced art: DIR` first if an
art folder was chosen, `picked: <scene> <i> of <n>` at each choice, and at the
ending, each line only when it has something to say: `schedule:`,
`exchanges:`, `goals:`, `sound:`, `ending: <title> | <scene>` (always),
`vars:`, `quests:`, `holdings:`, `clock:`, then one `decision:` line each:

Shortened from a real run:

```
$ below-stairs --story assets/example_adventure.txt --autoplay 0
picked: ball 0 of 2
schedule: 08:00 q is in axis; 08:16 c is in pantry
exchanges: p key +1
goals: 08:04 quest_taken ball; 08:04 quest_taken find; 08:06 c bake taken; ...
ending: Thanks | thanks
vars: trust 2
quests: find done, ball done
holdings: p.key 1, p.cloth 2, p.thread 1, p.needle 1, c.pie 1
clock: day 1 08:33
decision: quest_taken [start 08:04] Took up the quest: Go to the ball
decision: travel [start 08:16] Went to: The pantry
decision: choice [ball 08:31] "You dance until the candles gutter." -> Give Quince back the key (not: Keep the key)
```

| Exit | When |
|---|---|
| 0 | normal end; a headless run reached an ending; an export, render or format worked |
| 1 | a headless run reached no ending (`no ending reached: ...`); the story has errors or cannot be read; an export, render, format or `--edit-world PLACE` failed; no window could be opened |
| 2 | an unknown flag or missing value; a bad `--window`, `--autoplay`, `--port`, `--job-timeout`, `--world-shot-lines` or `--godot-mode`; an unknown `--start` scene; `--edit-world` or `--world-shot` in a build or run that cannot show 3D |

**Screenshots.** F12 writes `screenshots/screenshot_0001.png` (the next free
number) under the current directory. `--shots DIR` writes `000_title.png`, then
`NNN_<kind>.png` (card, say, choice, map, ending, explore, wait...), every
screen but only every fourth line of dialogue.

## For developers

| File | What it is |
|---|---|
| `src/script.rs` | The story: `Doc` (parse, `to_text`, `problems`, also the editor's JSON), `Script::compile`, the `Vm`, and the `LINE_KEYWORDS` and `SPECIAL_VARS` tables |
| `src/game.rs` | Presentation: title, dialogue, choices, menus, saves, history, settings, journal, stats, map, crafting, explore, cutscenes, decisions, console; `Input` and `CONTROLS` |
| `src/main.rs` | Entry point: `FLAGS`, loading and checking the story, the minifb window, headless runs, config folders |
| `src/world3d.rs` | The Bevy 3D presenter, `--edit-world`, and the VR module |
| `src/places.rs`, `src/places/edit.rs` | 3D places as data; the arithmetic of editing them from inside |
| `src/editor.rs`, `src/editor.html` | The editor's local web server and its single page (`EDITOR_KEYS`) |
| `src/painting.rs`, `src/brush.rs` | Painting files and styles; the brush engine |
| `src/art/` | The built-in paintings and portraits, the enhanced-art loader, guide export |
| `src/ai.rs` | Characters, places and objects from Claude or Ollama |
| `src/comfy.rs` | The editor's ComfyUI client and job queue |
| `src/audio.rs` | Music and voices (a stub without the `audio` feature) |
| `src/gfx.rs` | Software renderer: 1152x648 canvas, primitives, PNG, bitmap font |
| `src/godot.rs` | The Godot export and its `unsupported` list |
| `godot/` | The Godot template (compiled in) and a stale export |
| `tools/` | Browser, headless, 3D, VR and Godot tests, and mock servers |

**Data flow.** The story text (`--story`, or the built-in copy) goes through
`Doc::parse`, then `doc.problems` (errors stop the game; the editor shows the
same list), then `Script::compile` into commands, run by a `Vm`. `Game` owns
the `Vm`; `Game::update(&Input, dt)` and `Game::render(&mut Canvas)` run every
frame, presented by the window in `main.rs`, by `world3d.rs`, or by the
headless loop. The editor parses and checks with the same code and starts the
same executable to play.

**Adding a feature**, in the order recent features were built:

1. `script.rs`: the `Doc` fields, `parse`, `to_text`, `problems`, `compile` and
   the `Vm`, with unit tests and an example in `assets/`; add the keyword to
   `LINE_KEYWORDS` and any condition name to `SPECIAL_VARS`; extend
   `settable` / `apply_set` if `--set` or the console must reach it.
2. `game.rs`: the screen, a row in `CONTROLS`, and a shot in
   `every_screen_over_the_game_draws`.
3. The `Input` fields in both presenters: `windowed()` in `main.rs` and
   `world3d.rs`.
4. The editor: blocks and views, help text and `EDITOR_KEYS`, `editor.rs` if
   the server must know, and a `tools/editor_<feature>_e2e.js`.
5. `godot::unsupported`, unless the GDScript learns it.
6. Headless output and `tools/game_start_state_e2e.js` if they change.
7. This README and [docs/story-format.md](docs/story-format.md).

## Testing

```bash
cargo test                      # 178 tests: every path reaches an ending, round trips, the examples
cargo test --features world3d   # 180
cargo build && for t in tools/*_e2e.js; do node "$t" || break; done
python3 -m unittest discover comfyui/tests
BSAS_SHOTS=shots cargo test every_screen
cargo build --features world3d && tools/world3d_shots.sh /tmp/shots   # no argument: overwrites docs/
cargo build --features world3d && python3 tools/world_edit_check.py
cargo build --features vr && tools/vr_check.sh
cargo build && tools/godot_check.sh /path/to/godot
```

The last writes 31 pictures: title, tags, quickmenu, history, settings, load,
overwrite, hidden, confirm, console, journal, ledger_revealed, stats,
map_travel, map_locked, crafting, crafting_cannot, journal_quests,
journal_goals, map_roaming, stats_adventure, help, map_parchment, explore,
explore_keys, cutscene, ending, decisions, decisions_scrolled,
journal_with_decisions and decisions_journal (`history_note` comes from a full
`cargo test`). Every tool runs `target/debug/below-stairs`, so build first, with the
features it needs (each build replaces the last one there). They work on a
copy, never the repository's stories; only `world3d_shots.sh` writes into the
repository, into `docs/`, unless given a folder.

| Script | Needs | Covers |
|---|---|---|
| `editor_e2e.js` | Node, Playwright, Chromium | the main graph, 1500 scenes, a hotspot nudge |
| `editor_adventure_e2e.js` | as above | player, quests, recipes, map, explore, cutscenes, Play with..., Find |
| `editor_ai_e2e.js` | as above, Python 3 | AI characters and places against `mock_ai_server.py` |
| `editor_art_e2e.js` | as above, Python 3 | the library and the Art view against `mock_comfy_server.py` |
| `editor_chapters_e2e.js` | Node, Playwright | chapters |
| `editor_goals_e2e.js` | Node, Playwright | goals and cheat codes |
| `editor_holdings_e2e.js` | Node, Playwright | attributes, items, information, giving and trading |
| `editor_io_e2e.js` | Node, Playwright, Python 3 | export and import, Godot zips |
| `editor_manage_e2e.js` | Node, Playwright | Manage: library, snapshots, lock, drafts, the Godot project |
| `editor_map_spots_e2e.js` | Node, Playwright | the Map and Hotspots views, talks |
| `editor_qol_e2e.js` | Node, Playwright | keys, jump, Comes from, Find options, copy and paste, F8, help, AI Stop |
| `editor_schedule_e2e.js` | Node, Playwright | schedules, interruptions, clock, events |
| `editor_sound_e2e.js` | as above, Python 3 | the Sound view |
| `editor_world_e2e.js` | Node, Playwright | paintings or 3D per story and place, World undo |
| `editor_world3d_e2e.js` | Node, Playwright with WebGL | the World view and 3D models (uses `make_glb.js`) |
| `editor_world_ai_e2e.js` | as above, Python 3 | the World grid and AI objects |
| `game_start_state_e2e.js` | Node only | headless `--set`, `--time`, `--has`, the save folder |
| `make_glb.js` | Node | helper: `node tools/make_glb.js out.glb` writes a box model |
| `mock_ai_server.py` | Python 3 | stand-in for the Claude API and Ollama |
| `mock_comfy_server.py` | Python 3 | stand-in for ComfyUI |
| `godot_check.sh` | Godot 4.3+ (argument, `$GODOT` or `godot`) | exports three stories and compares Godot's `schedule:`, `exchanges:` and `ending:` lines with `--autoplay` |
| `world3d_shots.sh` | `--features world3d`; a display, or xvfb-run and Mesa lavapipe | a picture in each place, into `docs/` |
| `world_edit_check.py` | `--features world3d`, Python 3, Xvfb, libXtst, Mesa lavapipe | `--edit-world` on the desktop: add, carry, undo, delete, save |
| `vr_check.sh` | `--features vr`, Monado, OpenXR loader, xvfb, Mesa Vulkan, xwd, ImageMagick | `--vr` on a simulated headset; `BSAS_VR_EDIT=1` for editing |
