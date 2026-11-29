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

## Running

```bash
cargo run --release
```

Requires a Rust toolchain. On Linux the window uses X11 (`libx11-dev` or your
distribution's equivalent) and sound uses ALSA (`libasound2-dev`); Windows
and macOS need nothing extra. To build without sound, and without the ALSA
requirement: `cargo run --release --no-default-features`.

`--silent` starts the game without music or voices.

The game renders at 1152x648. The window is resizable; `--window 800x450`
sets its starting size.

`--help` lists every flag, by group. A flag the game does not know (it
suggests the nearest one), a flag missing its value, or a bad value for
`--window`, `--port`, `--job-timeout`, `--world-shot-lines` or `--autoplay`
stops it with exit code 2.

`--start LABEL` begins at a scene, and these flags (each may be repeated)
begin it in a chosen state, which is how the editor's "play from here
with..." launches it:

| Flag | Starting state |
|---|---|
| `--set ID=N` | a property's value; for an event, `--set event.NAME=1` (or the bare event name) turns it on and `=0` off; `--set WHO.THING=N` is the same as `--has`; `--set goal.WHO.ID=1` (or -1) a goal ended; `--set quest.ID=N` a quest (1 under way, 2 completed, -1 failed, 0 not taken; what follows from its end happens), `quest.ID.OBJ=1` an objective met, `visited.PLACE=N`, `crafted.RECIPE=N`, `seen.CUTSCENE=N`, `spot.PLACE.ID=1` a hotspot already taken from |
| `--place NAME` | the place the run is in from the start (one on the story's map, one a scene goes to, one with hotspots, or a background the game or the story paints), until a scene goes elsewhere |
| `--time HH:MM` | the time of day on the first day (for a story that keeps a clock) |
| `--has WHO:THING=N` | how much of an attribute, item or piece of information a character has |

A name the story does not have, or a value that is not a whole number, is
reported on stderr and left out; the game still starts.

## Controls

| Key | Action |
|---|---|
| Enter / Space / Z / left click | advance text, confirm |
| Up / Down (or W / S), mouse | pick a choice |
| Ctrl (hold) | skip text already read |
| K | skip on / off, without holding a key |
| A or F2 | auto-advance on / off |
| Backspace | back one line (or choice), with everything as it was then |
| F1 or ? | every key there is, for this story |
| H, Page Up, mouse wheel up | history of what was said and chosen (kept in saves: a load brings it back) |
| Tab (hold), right click (on / off) | hide the text box to look at the picture (a click shows it again) |
| F12 | screenshot, to `screenshots/screenshot_NNNN.png` |
| O | settings |
| F11 | fullscreen on / off |
| M | the map, in a story that has one and while it lets you roam; sound off / on in a story without a map |
| C | crafting: make things from what you hold (in a story with recipes) |
| I | who has what (in a story where characters have things) |
| J | the journal: your quests, what the people around you are up to, and what you have heard |
| L | your decisions: every choice made this run, and where you went, what you made and more (also at an ending) |
| T | stats for this play-through and for every one (also **Stats** on the title screen) |
| ` (grave) or F8 | the cheat console |
| F5 / F9 | quick save / quick load |
| Shift+F5 / Shift+F9 | save screen / load screen (Auto, Quick and three slots); Delete, X or a row's [x] deletes a save |
| Esc | back to title (asking first if something would be lost); quit from title |
| Esc (hold, in a cutscene) | skip the rest of the cutscene |

Saving over a save, deleting one, and loading (F9 too) while there is play
since the last save all ask first, with Yes and No buttons. Over a line or a
choice a row of small buttons along the foot of the text box does the same
as the keys: Back, History, Skip, Auto, Save, Load, Settings, Journal (Map
and Craft in a story that has them) and Help.

In a place being explored, the mouse and Tab / Enter / I / Esc / right click
work as [Exploring a place](#exploring-a-place) says; Shift+Tab lights the
thing before, and the arrow keys the nearest one that way.

In the history, Up / Down or the wheel move through it (Page Up / Page
Down five at a time, Home / End to the oldest and newest), Enter plays the
line's recording again, and Esc, H, or Down past the newest line close it.
The journal and the stats close with their own key, Esc or Enter (Up / Down
scroll a long journal; Left / Right, or a click on a tab, turn between its
pages). In a story with a map, the sound is turned off and on in Settings (O).

### Your decisions

At an ending, under the ending card, **L: Your decisions** (L, or a click
on it) opens a page of every decision made in the run, in order; Enter or
Esc closes it, back to the ending, and Enter there goes on to the title as
ever. During play the same page opens with L, or from the journal (its
**L: Decisions** button, top right), where closing it goes back to the
journal.

At the top it counts them ("7 choices, 2 places, 1 thing made, ..."). Below,
under the name of the chapter card each was made in (where the story has
cards), come:

- **choices**, the most prominent: the last line said before the choice,
  with who said it, then the option picked, on a band, then the options
  not picked, dimmed;
- and, a line each and dimmer, the player's other decisions: places gone
  to on the map (at a `travel` block or roaming), things made at the
  workbench or by putting two items together, quests taken up, completed
  and failed, people talked to while exploring, and cheat codes and
  console commands used (marked as cheats, in red).

In a story with a clock each shows the time it was made (and the day, once
a run goes past its first). Up / Down or the wheel scroll the page, Page Up
/ Page Down a page at a time, Home / End to the top and bottom.

Choices picked by skipping or by `--autoplay` count like any other. Saves
keep the log (every slot, the auto save and the quick save), so the ending
of a loaded game shows the whole run; loading puts back the log as it was
at that save (nothing is counted twice), a new game starts an empty one,
and a save from before the log loads with an empty one. A save of a story
edited since shows its entries as they were, even those naming scenes or
people the story no longer has.

Played without a window (`--autoplay`) the game prints `picked: SCENE I of
N` at each choice and, at the end, `ending: TITLE | SCENE` followed by
`vars:` (the properties the player may see, those with meters first),
`quests:`, `holdings:` and `clock:` lines; it exits 0. A run that comes to
no ending prints `no ending reached: returned to title|step limit|stalled
after N lines, last scene X` and exits 1. With `--warnings` the story's
warnings go to stderr too. Then it prints the log, one entry per line:

```
decision: travel [start 08:16] Went to: The pantry
decision: choice [ball 08:31] "You dance until the candles gutter." -> Give Quince back the key (not: Keep the key)
```

### Stats

**Stats** on the title screen (or T during play) shows two columns, this
play-through and every play-through of the story together: time played,
lines and words read, choices made, scenes visited (out of all the story
has), the ending reached (and how many of the story's endings have ever
been found), characters' goals that succeeded and failed, entries made in
the journal, cheats used and whether the run was cheated, and saves and
loads (the player's own: auto-saves are not counted). A story that has
them adds the player's quests done and failed, things made, places
arrived at by the map (out of all on it) and cutscenes seen (out of all it
has). Below them is every
ending the story has: those found by name, the one this run reached in
gold, the rest as `???`.

A play-through's numbers are kept in its saves and come back when one is
loaded; the totals are kept in `stats.txt` in the story's save folder (so a
playtest run from the editor keeps its own, in `saves/playtest`). A headless
run (`--autoplay`) keeps none unless given `--save-dir`.

### Saving

Each story keeps its own saves, in a `saves` folder beside its story file
(`saves/<name>` for a story file not called `story.txt`; the built-in story,
which has no file, uses `~/.local/share/below-stairs/built-in`). `--save-dir
DIR` puts them elsewhere. The game saves by itself into the **Auto** slot at
each chapter card, before each choice, and when the window is closed;
**Continue** on the title screen loads the newest save. A save records the
scene and how far into it the game was, as well as a fingerprint of the
story, so a story that has been edited since still resumes in the same scene
(at the same line if it is still there, else at the next line, choice, map,
place to explore or card), with a note saying so. It also keeps how the
picture was left: the camera, the letterbox bars and a fade's veil. A save from
a different story is refused. An old `below_stairs.sav` in the working
directory is still offered by Continue until there is a newer save.

A run the story editor starts to try a scene (Play, Play from here, and
"with…") keeps its saves, and the lines it has read, in `saves/playtest`,
apart from the player's: trying a scene with made-up values never replaces
a real Auto save, nor counts its lines as read.

Esc during play asks before going back to the title if anything has
happened since the last save or auto-save.

### Settings

**Settings** on the title screen (or O at any time) sets the text speed
(slow, normal, fast, instant), auto-advance and how long it waits on a
finished page (it also waits for a line's recording to end), music and voice
volume, sound on or muted, fullscreen, whether skipping goes through
text not yet read, and how solid the text box is. Left / Right, a click on a
value's < or >, or the wheel over a row change it. Fullscreen fills the screen the game can find (on Linux
it reads the size of the screen in use); elsewhere, or if it guesses wrong,
give the size with `--screen 2560x1440` or `BELOW_STAIRS_SCREEN=2560x1440`.
They are kept in `~/.config/below-stairs/settings.txt`
(or under `$XDG_CONFIG_HOME`) and read at start-up. A headless run
(`--autoplay`) uses the defaults and keeps no saves unless given
`--save-dir`.

Skipping (Ctrl held, or K) passes only lines read before, in any earlier
play-through, and stops at the first new one ("Unread text: skip stopped")
unless the skip setting is "All text"; it never passes a choice. The lines
read are kept in `read.txt` in the save folder.

In the story editor (none of these act while you are typing in a field):

| Key | Action |
|---|---|
| Ctrl+S / Ctrl+Z / Ctrl+Shift+Z | save / undo / redo |
| Ctrl+F | find and replace; Enter / Shift+Enter step through the matches |
| Ctrl+P or Ctrl+K | jump to a scene by name, chapter or first line |
| Alt+Left / Alt+Right | back / forward through the scenes visited |
| Up / Down | select the block above / below |
| Alt+Up / Alt+Down | move the selected block |
| Ctrl+D | duplicate the selected block (with none selected, the scene) |
| Delete | remove the selected block (with none selected, the scene, after asking) |
| Ctrl+C / Ctrl+V | copy the selected block or scene; paste after the selected block, or as a new scene |
| Ctrl+Enter (in a line) | a new line after it, spoken by the other person in the exchange |
| F8 / Shift+F8 | the next / previous problem |
| ? or F1 | the help panel, with this list of keys |
| Esc | close a panel or dialog; then (with nothing picked) the Map, Hotspots, World, Art, Sound or Manage view |

The two meters top right are **Detente** (how close the lords are to a deal)
and **Suspicion** (how close you are to the algae vats).

## The Godot project

The game is also a [Godot 4](https://godotengine.org) project, in `godot/`.
Godot shows the story, over paintings and in 3D places, and Godot's editor
is where the pictures and places are worked on: every place is an ordinary
scene, every picture an ordinary texture.

```bash
godot --path godot              # play
godot --path godot --editor     # open in the editor
```

It needs Godot 4.3 or later. What is in the project:

| | |
|---|---|
| `places/<place>.tscn` | each 3D place as a scene: meshes with shared materials, lamps and suns, the air (a WorldEnvironment), collision for what you walk around, and markers named `Spawn`, `CastLeft`, `CastCentre`, `CastRight`. Move, restyle, replace or add anything; keep the markers. |
| `art/bg/<place>.png` | the paintings behind the story where a place is 2D. Replace a file to replace the painting. |
| `art/portraits/<who>_<expression>.png` | the cast: shown over paintings, and as cut-outs in 3D places. |
| `scenes/` | the 2D stage (where background and portraits sit), the HUD (dialogue box, choices, meters, clock, the "who has what" panel, cards, endings, title), the player, and a character in 3D: all laid out as scenes to restyle. |
| `scripts/` | the game in GDScript: `story_vm.gd` runs the story by the same rules as the Rust game; `game.gd` presents it. |
| `story/story.json` | the story itself, exactly as the story editor keeps it. |
| `audio/`, `models/` | the story's recordings, music and model files, where it has them. |

The story is still written in the story editor (below); it is data to
Godot, not something edited there. To bring the Godot project up to date
with the story, or to make a project for another story:

```bash
cargo run --release -- --export-godot godot
cargo run --release -- --story stories/my-tale/story.txt --export-godot stories/my-tale/godot
```

or **Manage > Write the Godot project** in the story editor. The story file is
rewritten every time. Scenes and pictures that are already there are left
alone, since you may have changed them in Godot; `--force` writes them
again from the story's own places (the World view's, or the game's) and
painter.

How a place's settings arrive in Godot: parts keep their position, size and
turn as a node transform over a unit mesh, so they can be scaled in the
editor; colour, roughness, metal and glow become a StandardMaterial3D shared
by parts that match; a "solid" part and every no-go area become collision
boxes, and the edge of the walkable floor four more. Light strengths are
converted by a rule of thumb and are worth a look in Godot. Characters
marked as a 3D figure are built by `scripts/character_3d.gd` from their
look; a glTF model is instanced from `models/`. FLAC recordings are not
copied (Godot does not play FLAC): convert them to Ogg, MP3 or WAV under the
same names.

**How far this is tested.** Godot could not be run where this was written.
The exporter is tested (every place becomes a well-formed scene: resources
declared before use, node paths, transforms; and a re-export leaves edited
files alone), and the GDScript passes a syntax check with `gdtoolkit`. That
is all: the project has never been opened in Godot, so expect to fix things
on first contact. `tools/godot_check.sh` is the test that matters and has
not been run: with Godot installed it imports the project, plays each story
with no window along several lines of choices, and compares the endings,
the comings and goings and the exchanges with the Rust game's.

```bash
cargo build && tools/godot_check.sh /path/to/godot
```

The Rust game (its window, the Bevy 3D view, VR) remains as it was and
plays the same stories; the story editor's World view still edits the place
descriptions that the Godot scenes are first made from.

### Exporting a story as a Godot game

From the story editor, the story menu's **Godot game** entries download the
whole game as one zip: a Godot 4 project with every scene and choice of the
story, every painting and portrait (enhanced art where the story has it),
its 3D places as scenes, its sound and its model files. Unzip it and open
`project.godot` in Godot 4.3 or later. Three ways to have it:

| Entry | The game shows |
|---|---|
| Godot game: places as the story sets them | paintings where the story has 2D places, 3D worlds where it has 3D ones |
| Godot game: all 2D | every place as its painting and everyone as their portrait; no 3D places are included |
| Godot game: all 3D | every place as a 3D world, and the cast as 3D figures built from their look (or as their own model where they have one) |

The story itself is not changed by any of these. Recordings in FLAC (what
ComfyUI's audio workflows write) are converted to WAV on the way, since
Godot does not play FLAC. A `README.txt` in the project says which way it
was exported and lists anything worth knowing (a model file that is
missing, say), and, under "Not in this Godot build", what the story has
that the Godot game does not play yet (travel, explore, return and quest
blocks, cutscenes and their camera, shake, letterbox, wait, fade and walk
blocks, goals, quests, recipes, the map, hotspots, talks, cheat codes, and
conditions on `quest.`, `goal.`, `visited.`, `crafted.`, `seen.` or `spot.`),
each with how many and in which scenes; the export prints the same as
notes. The same from the command line:

```bash
cargo run --release -- --export-godot out/my-game --godot-mode 2d    # or 3d, or story
```

Manage's **Write the Godot project** does the same into the story's own
`godot` folder instead of a download, keeping changes made there in Godot.

## Story editor

```bash
cargo run --release -- --editor
```

opens a visual editor for the story in your browser (it prints the address,
`http://127.0.0.1:7878/`, if no browser opens). It edits `assets/story.txt`
directly; the game reads that file each time it starts, so there is nothing
to rebuild.

![Editor: the main graph, one panel per chapter](docs/editor.png)

![Editor: inside a chapter](docs/editor-chapter.png)

- **Chapters** keep a large story manageable. The main graph shows each
  chapter as one panel listing its ways in, its ways out, and what it *passes
  out* to the rest of the story: the range of change it can make to each
  property over every route through it (for example "Quince's trust −1…+2"),
  and the properties its conditions depend on. Double-click a panel to open
  the chapter as a graph of its own; scenes outside it that lead in or out
  appear as dashed portals you can click to follow. The bar at the top left
  leads back up. Edit a consequence inside and the panel outside updates.
- **The graph** shows every scene as a box. Gold lines are choices, blue are
  conditions, grey are jumps, and a dashed line means the scene simply
  continues into the next one. Drag scenes to arrange them; drag the round
  port at the end of a choice, condition or jump on to another scene to
  change where it leads, or on to empty space to make a new scene.
- **Consequences** are changes to a property (Detente +2, Suspicion +1).
  They appear as chips on the scene they happen in and beside every choice
  that leads there.
- **The panel on the right** edits the selected scene: its lines, choices,
  consequences, conditions, backgrounds and who is on screen. Drag a block by
  its grip to reorder it, or drop it on another scene in the graph to move it
  there.
- **Cast** holds each character's name, name colour, portrait and look (hair,
  skin, coat, age and so on, with a live preview), and the properties that
  belong to them. **Properties** lists every property, its starting value,
  whether it has an on-screen meter, and everywhere it is changed or tested.
  **Scenes** lists scenes in file order; drag to reorder.
- Problems are checked as you type by the same validator the game uses.
  **Play** and **Play from here** save and launch the game at that scene.
  **with…**, beside Play from here, first sets the state to start in: any
  property (empty fields keep the story's own starting value), the clock if
  the story keeps one, which events are already on, who has how much of
  what, how goals and quests stand (and which objectives are met), places
  visited, recipes made, hotspots taken, and the place to start in. The game
  is started with `--set ID=N`, `--time HH:MM`, `--has WHO:THING=N` and
  `--place NAME` for those, after the editor has checked every id against
  the story. The values are remembered per story, in the browser.
  **▶ Play here**, on a map place or beside a place's hotspots, starts in
  that place from the scene that explores it.
  F8 / Shift+F8 (or ‹ › beside the problems button) step through the
  problems; "errors only" leaves the warnings out, and Play with errors goes
  to the first. ⧉ duplicates a quest, objective, recipe, goal or cheat code.
- Undo and redo work on everything; the first save of a session keeps the
  previous file as `story.txt.bak`.
- If the story file changes on disk while you have it open (another tab, an
  edit by hand), saving asks before replacing it.

### Quests, recipes and cutscenes in the editor

- **The player character** is chosen under **Scenes > This story** ("plays
  as"). What that character has is the inventory.
- **The Quests tab** lists the player's quests and the recipes, each as a
  card that opens on a click. A quest has its title, id, description, whether
  it is hidden until taken up, when it is taken up (or only by a scene), its
  objectives in order (the journal's text, an id, the condition that meets
  it, "optional" and "after the one before"; arrows reorder them), any extra
  conditions for success, when it fails and by what time, and what follows
  success or failure. A recipe has its label, id, what it uses up, what it
  needs to hand, what it makes, where and how long it takes, when it is
  known, and what else making it does. The ids rename everywhere they are
  used: blocks, conditions and make actions (a hotspot use's included). A
  quest or recipe that is still used, by any condition (the map's, a
  hotspot's and a talk's too) or make action, cannot be removed.
- **Conditions** anywhere can ask how a quest stands ("has succeeded", "is
  under way"...), whether an objective is met, how many times something was
  made, and how often a cutscene has played. A goal's step, a goal's or a
  quest's outcome and a cheat code can **Make** something from a recipe.
- **Blocks**: under the scene's usual buttons, *Adventure* adds a **Quest**
  block (take up, complete, fail, or meet one objective of a quest; a quest
  with no objectives yet cannot be met, so a block switched to it takes it up),
  **Travel** (the map), **Explore** (a place: where the story is, or one
  named) and **Return** (ends a cutscene); *Staging* adds **Camera** (click
  the little picture to aim it; zoom and seconds beside it), **Shake**,
  **Letterbox**, **Wait**, **Fade** and **Walk**. The graph shows where a
  travel or an explore can lead, as dotted green and orange lines; those are
  changed where the map's places and the hotspots are set, not by dragging.
- **Cutscenes**: the top of a scene's panel turns it into a cutscene, with
  its condition, once or every time, and a priority. The graph marks it
  (🎬 CUTSCENE) and shows that it goes back to where the story was instead
  of running on into the next scene.
- Problems with a quest or recipe show on its card (and clicking one in the
  problem list opens it); Find looks in quest titles, descriptions,
  objectives, recipe labels and the notes they give the player.

### Getting about, and editing from the keyboard

- **Jump to a scene** with Ctrl+P (or Ctrl+K): type a few letters of its
  name, its chapter or its first line, pick with the arrow keys and Enter.
  It opens the scene's chapter if need be. Alt+Left and Alt+Right, or the
  arrows at the end of the bar at the top left of the graph, go back and
  forward through the scenes you have visited.
- **Comes from**, under a scene's name, lists every choice, condition, jump
  and fall-through that leads into it ("hall · choice “Ask the cook”",
  "kitchen · if Quince's trust ≥ 3"); click one to go there. A scene nothing
  leads to says so, which catches forgotten scenes.
- **Blocks from the keyboard.** Click a block, then Up / Down select the next
  one, Alt+Up / Alt+Down move it, Ctrl+D duplicates it and Delete removes it
  (with no block selected, Ctrl+D and Delete act on the scene). In a line of
  dialogue, Ctrl+Enter starts the next line, spoken by whoever the line
  answers, and puts the cursor in it.
- **Copy and paste.** Ctrl+C copies the selected block, or the whole scene if
  no block is selected, to the clipboard; Ctrl+V pastes a block after the
  selected one and a scene as a new scene (with a fresh name, in the chapter
  you are in). It works between stories and tabs: a paste says which
  speakers, properties, things, places or scenes the story lacks, and the
  problems list marks them until they are added.
- **The editor remembers where you were.** The bare address reopens the
  story you last edited, and each story opens on the scene, chapter, zoom
  and tab you left it at (kept in the browser).

### Working with chapters

- Put a scene in a chapter with the **Chapter** menu at the top of its panel,
  or drag it from the Scenes list on to a chapter panel. New scenes join the
  chapter you are in.
- **+ Chapter** (top left of the main graph) adds an empty one. For a story
  with none, **Chapters from chapter cards** groups the scenes automatically,
  starting a chapter at each chapter card.
- Drag a chapter's way out on to another chapter (or one of its ways in) to
  reroute the story between chapters without opening either.
- Dissolving a chapter returns its scenes to the main graph; nothing is
  deleted. Chapters are for organising: the game plays the same with or
  without them.
- In the story file a chapter is a `chapter Name | x y | note` line and each
  member scene carries `# @chapter Name` under its label.

### Several stories

The menu at the top of the editor switches between stories and makes,
duplicates or removes them. Every story is independent: its own file, cast,
properties and art.

- The main story is `assets/story.txt`. Others live in
  `stories/<name>/story.txt`.
- A story's title and subtitle (Scenes tab) appear on the game's title screen.
- Removing a story moves its folder to `stories/.removed/`; nothing is deleted.
- To play one: `cargo run --release -- --story stories/<name>/story.txt`, or
  use Play in the editor.

### Creating characters and places with Claude or Ollama

**Cast → ✦ Create with AI** designs a new character from a description, and
**Scenes → ✦ New place with AI** paints a new place. Either can ask Claude
(through the Claude API) or any model you run with
[Ollama](https://ollama.com), on this computer or another.

- **A character** comes back as one of the game's six portrait figures,
  recoloured and reshaped (skin, hair, eyes, coat, face width, jaw, age and
  so on), with a name, a name colour and a short note on who they are. Look
  at it, rename it if you like, and **Add to the cast**. The description it
  was made from is kept as that character's ComfyUI prompt, so the Art view
  can paint a proper portrait of them.
- **A place** comes back as a painting made of layers of simple shapes
  (bands of sky, polygons, soft haze, glowing lamps, stars) and marks made
  by hand (brush strokes, watercolour washes, pen hatching), drawn by the
  game's own renderer, so it works in the game, the editor, the Art view and
  the Godot export like the seven built-in places. Tick **Also build it as a
  3D room** and the model lays out a room to walk through as well (floor,
  walls, furniture, lamps), which opens in the World editor. **Add to the
  story** saves it, and it appears in every Background block's list.
- **Art styles.** Both dialogs offer a choice of style. For a place, the
  style decides how the model is told to paint and the surface the game
  gives the finished painting; for a character, it is the style of the
  portrait ComfyUI is asked to paint (the game's own portrait figure stays
  as it is). The same style words go into the place's ComfyUI prompt.

  | Style | How it is painted |
  |---|---|
  | Matte painting | Layered shapes, haze and glowing light: the game's own look. |
  | Oil painting (bristle brush) | Stroke by stroke with simulated bristle brushes, after [aibrush](https://github.com/neokrasav4ik/aibrush): each hair carries its own paint, which runs out along the stroke (dry brush), picks up the wet paint it passes over and leaves ridges that catch the light (impasto), on a linen weave. The model is told to work as aibrush advises a painter: plan the composition and values, a toned ground, block in with wide brushes at a low load, model the forms, soften edges with a clean brush, details, then thick accents last. |
  | Impressionist | Broken colour in short dabs of thick paint. |
  | Watercolour | Transparent washes that darken what is under them, pool at their edges and bloom when wet, on paper grain; the paper is left for the lights. |
  | Pen and ink | Outlines and hatching (cross-hatched for shadow) on warm paper, with a little wash. |
  | Pixel art | Big 4x4 pixels in a 20-colour dithered palette taken from the painting. |
  | Gouache poster | Flat opaque shapes reduced to nine colours, like a mid-century travel poster. |
  | Woodblock print | Flat inks, bold outlines and paper grain, in seven colours, after Japanese prints. |

  The brush engine is the game's own (`src/brush.rs`), a much smaller model
  than aibrush's, written for this renderer. It offers aibrush's nine brushes
  (flat, narrow flat, round, soft, dry, liner, fan, ragged, palette knife),
  with pressure along each stroke and a paint load from 0 (a clean brush
  that only blends) to 0.9 (impasto).
- A painting file can be looked at while you edit it by hand:
  `cargo run -- --render-painting stories/x/paintings/roof.json --out roof.png`
  (add `--style oil`, say, to see it in another style).
- A story's own places live beside it: `paintings/<name>.json` for the
  painting (plain JSON, easy to edit by hand) and `world/<name>.json` for the
  room. They travel with the story when it is exported, imported or copied.
  The game's own place names cannot be taken.
- Whatever the model sends is checked and cleaned by the game's rules
  before it is used: unknown shapes are left out, numbers are kept within
  what the renderer draws, ids are made unique.

Setting it up:

- **Claude:** start the editor with your API key in its environment:
  `ANTHROPIC_API_KEY=... cargo run --release -- --editor`. The key is only
  ever sent to the Claude API in a request header: it is not written to any
  file, shown on the page, or logged. The default model is
  `claude-opus-5-5`; type another model's id in the dialog to use it.
  `ANTHROPIC_BASE_URL` sends the requests somewhere else (a gateway).
  Requests are streamed and ask for JSON of a fixed shape. For the models
  that support it, server-side fallback is turned on, so a request the
  model declines can be finished by another model instead of failing.
  A refusal, a busy API (retried a few times) and a missing key are
  reported plainly in the dialog.
- **Ollama:** run Ollama and pull a model (`ollama pull qwen3:32b`, say);
  the dialog lists the models it has. `OLLAMA_HOST` points to it if it is
  not at `http://127.0.0.1:11434`. Larger models paint better places: a
  small model may return a sparse painting, and is worth a second try.

While a request is on its way the button becomes **Stop** (with the seconds
so far); stopping, or closing the dialog, gives up on it and adds nothing.
**Try again** keeps every earlier try in a strip of thumbnails, so you can
go back to one you liked and add that instead.

To try it with no key and no Ollama, `python3 tools/mock_ai_server.py`
runs a stand-in for both; point `ANTHROPIC_BASE_URL` and `OLLAMA_HOST` at
the address it prints.

### Art: sending assets through ComfyUI

The **Art** button opens a view of every background and every character
expression in the current story, and sends any of them through ComfyUI.

![Art view](docs/editor-art.png)

- Set the ComfyUI address at the top; the checkpoint and ControlNet lists are
  read from that server.
- Pick a workflow for backgrounds, for neutral portraits and for expressions,
  or send a single image "through" another workflow once. Six come built in:

  | Workflow | For | What it does |
  |---|---|---|
  | Faithful repaint | backgrounds | img2img from the game's painting, composition held by ControlNet |
  | Reimagine | backgrounds | painted from scratch; only the painting's outlines are kept |
  | Refine | backgrounds | a light second pass over the current image, no ControlNet |
  | Faithful portrait | neutral portraits | img2img + ControlNet, cut out with the sprite's own silhouette |
  | Reimagine portrait | neutral portraits | from scratch inside the sprite's outline |
  | Expression | the other five expressions | repaints only the face of the enhanced neutral, so the character stays the same person |

- Each background and character has a text prompt you can replace; a
  character whose look you have changed in the Cast tab will want one.
- Jobs queue up and run one at a time; results appear in place, with a
  click-to-compare against the game's own painting. **Revert** goes back to
  the painting (the file is set aside in `enhanced/.removed`).
- Results are saved beside the story, in its `enhanced/` folder
  (`assets/enhanced/` for the main story), which is where the game looks.
- Workflows are the JSON files in `comfyui/workflows/`. Add your own there:
  give it a `title`, a `kind` (`background`, `sprite` or `expression`) and
  the same `$placeholders` as the built-in ones, and it appears in the menus.

No image has been generated with these workflows on a real GPU; see
[comfyui/README.md](comfyui/README.md) for what was and was not verified, and
for the command-line runner that does the same job in bulk. To try the Art
view without ComfyUI, `python3 tools/mock_comfy_server.py` runs a stand-in
that returns placeholder images.

Options: `--port N`, `--no-browser`, `--story FILE` (the main story),
`--stories DIR`, `--comfy-dir DIR`. The editor listens on your own machine
only and refuses requests from other web pages.

## Schedules: who is where, and when

A story can keep a clock, and its characters can keep a day. Wherever the
story goes, whoever's schedule has them in that place at that time is
simply there, on stage, without the scene having to show them; when their
time comes they leave, and others arrive. Things that happen can pull them
away from it.

![Two characters in the pantry because their schedules say so, the clock above](docs/schedule_game.png)

In the story file:

```
clock 08:00 | 5                                  the day starts at eight; a line takes five minutes

schedule q | 06:00 pantry | 08:20 dock | 12:00 pantry
schedule c | 05:00 pantry | 22:00 away           "away": nowhere to be seen
interrupt c | event fire | vista | flees the kitchen
interrupt q | alarm >= 2 | study | reports upstairs
```

- **The clock** moves as lines are spoken, and when a scene says so:
  `time 09:30` (forward to that time of day; tomorrow's if it has passed)
  and `pass 30` (minutes). It is shown at the top of the screen.
- **A schedule** is a list of times and places for one character; they are
  at the latest one that has come. Before the day's first entry they are
  where the night before left them.
- **An interrupt** overrides the schedule for as long as its condition
  holds, the first listed winning: an event that a scene starts and ends
  (`event fire` ... `event fire off`), a property passing a mark, or the
  clock (`clock >= 22:00`). When it no longer holds they go back to their
  day.
- **Scenes can ask**: conditions on `if` lines and choices can test
  `@q` (is Quince here, where the story is?), `@q.study` (is Quince in the
  study?), `clock`, `day` and `event.fire`, so a choice can be offered only
  while someone is in the room:

  ```
  choice
  - [@c == 1] Ask Cook what happened => asked
  - Say nothing => quiet
  ```

People the scene itself shows or hides are left to the scene: a `show` puts
them where it says, and someone sent off with `hide` stays off until the
story moves to another place. Arrivals and departures while you are in a
place are announced; whoever is already there when you arrive is just
there. In a 3D place, and in VR, they stand in the room like anyone else.

In the editor, a character's card in **Cast** has their Schedule (times,
places, a note on what they are doing) and their Interruptions, and the top
of Cast shows the whole household's day as a table. The clock is under
**Scenes > This story**; **Time**, **Time passes** and **Event** blocks go in
scenes; conditions offer the time, events and "... is here" beside the
properties.

![A character's schedule and interruptions in the editor](docs/editor_schedule.png)

`assets/example_schedule.txt` is a small story that uses all of it:

```bash
cargo run --release -- --story assets/example_schedule.txt
```

Played without a window (`--autoplay 0`) the game prints who came and went:
`schedule: 08:00 q is in pantry; 08:20 q leaves pantry; ...`.

## What characters have: attributes, items, information

Besides the story's own properties, every character can have things of
three kinds, and scenes can move them between characters:

| Kind | Is | Example |
|---|---|---|
| **attribute** | a number about a person | nerve, rank, standing with the Admiral |
| **item** | how many of something they carry (never fewer than none) | coins, the cellar key |
| **information** | something they know, or do not | that the fleet is canvas |

![The game's "who has what" panel](docs/holdings_game.png)

In the story file:

```
attribute nerve | Nerve | 1                    everyone starts with 1
item coin | Coins
item key | Cellar key | 0 | | opens the wine cellar
info canvas | The fleet is canvas
info recipe | Cook's secret recipe | 0 | hidden      never shown to the player
holds m | coin 5
holds q | key | canvas | nerve 3               what one character starts with
```

and in scenes:

| Line | Does |
|---|---|
| `give m c coin 2` | **hands over**: Marlowe loses two coins, Cook gains them. Nobody gives more than they have; information given away is forgotten by the giver. |
| `copy q m canvas` | **duplicates**: Quince tells Marlowe, and both know it. For an item the other gets their own (`copy q p key 2`); for an attribute the other is brought to the same level. |
| `trade m q coin 3 for key 1` | **an exchange**, which happens only if each has what they offer; otherwise nothing changes hands. |
| `grant p coin 1` | one character gains (or with a minus, loses) something from nowhere. |

Conditions on `if` lines, choices and schedule interrupts ask after them as
`who.thing`:

```
choice
- [m.coin >= 3] Buy the key from Quince => buy
- [q.canvas == 1] Ask what Quince knows => ask
```

In the game, changes are announced ("Marlowe: Coins -3", "Marlowe learns:
The fleet is canvas") and the **I** key shows who has what. Things marked
`hidden` are tracked all the same but never shown.

In the editor they are under **Properties > What characters have**: define
attributes, items and information there, and fill in the table of who
starts with what (also on each character's card in Cast). **Give**,
**Copy / tell**, **Gain or lose** and **Trade** blocks go in scenes, and a
condition can be set to "what someone has".

![Defining things and who starts with what, in the editor](docs/editor_holdings.png)

`assets/example_holdings.txt` is a small story that uses all of it. Played
without a window the game prints what changed hands:
`exchanges: m coin -3; q coin +3; q key -1; m key +1; ...`.

## Characters with goals of their own

Besides keeping a day, a character can set out to do things on their own:
find a key, get even with someone, be somewhere by six. Each goal has steps
they take in order, what counts as success or failure, and what follows
either. They work at it as the story's time passes: a minute at a time on
the clock (lines, `time` and `pass` all count), or a line at a time in a
story that keeps no clock.

In the story file, under the cast (each `goal` after its character, each
`step` and `on` after its goal):

```
goal q find_key | Find the cellar key | done q.key >= 1 | by 12:00
step q find_key | note Quince is asking after the cellar key.
step q find_key | go pantry
step q find_key | take key 1 from c
on q find_key done | add trust 1 | event key_found on
goal q deliver | Bring the key to the Young Master | when goal.q.find_key == 1
step q deliver | go axis
step q deliver | give key 1 to p
goal c grudge | Get even with Quince | when event.key_found == 1 | fail clock >= 20:00 | hidden
step c grudge | wait 30
on c grudge done | add trust -1
```

After the id and the label (what the player's journal calls it) come any
of these, in any order:

| Part | Means |
|---|---|
| `when heat >= 1` | when they take it up; without one, from the start |
| `done q.key >= 1` | success once this holds (several `done` parts must all hold); without any, success once every step is carried out |
| `fail event.dawn == 1` | they give up when this holds |
| `by 18:00` | a deadline (the story needs a clock): failed if not done by then. Taken up after that hour, it is the next day's. |
| `hidden` | pursued all the same, but never shown to the player |

Steps, and what follows success (`on ... done`) or failure (`on ... fail`):

| Step | Does |
|---|---|
| `go pantry` | they head there (or `go away`). From that step until the goal ends, it overrides their schedule and interrupts, and they come and go on stage like anyone else. The move takes the rest of the minute (or line). |
| `wait 30` | minutes on the clock; lines in a story without one |
| `take key 1 from c` | only when both are in the same place and Cook has one; until then the step waits |
| `give key 1 to p` | the same: together, and they must have it to give |
| `grant key 1` | they find or make it (`grant key 1 to p`: someone else gets it); no place needed |
| `add trust 1`, `set trust 3` | change a property |
| `event alarm on`, `event alarm off` | start or end an event |
| `note Quince was seen in the pantry.` | a rumour: the player hears it, unless the goal is hidden |

Steps that take no time follow one another at once (a few at a time at
most); `take` and `give` wait until they can be done. What follows success
or failure is done at once (a `take` or `give` that cannot be is skipped).
Every character works on their goals in cast order, each goal in turn, so
the same story always goes the same way.

Conditions anywhere (`if` lines, choices, interrupts, other goals) can ask
how a goal went as `goal.q.find_key`: 0 not yet, 1 succeeded, -1 failed.
A goal's own conditions may ask where someone is (`@c.pantry == 1`), as
well as properties, events, the clock and who has what.

In the editor, each character's card in **Cast** has a **Goals** section
below their Interruptions. A goal shows its label (what the journal calls
it), its id, whether it is hidden, and then:

- **Takes it up**: from the start, or (ticked) only when a condition holds.
- **Succeeds when**: one or more conditions, all of which must hold; with
  none, once every step has been carried out.
- **Gives up**: never, or when a condition holds, and (in a story with a
  clock) if it is not done by a time.
- **Steps, in order**: each step picks its action (Go to, Wait, Take, Give,
  Find or make, Change or Set a property, Event, Rumour) and shows only that
  action's fields: places (and "away"), things, properties, events and
  characters to choose from, numbers, and the rumour's text.
- **When it succeeds** and **When it fails**: what follows, picked the same
  way.

The conditions are the same controls as a Condition block's, and every
condition in the editor offers each goal (with a 🎯) as "has succeeded",
"has failed", "is not over yet" or "is over". Goals and steps can be moved
up and down and removed, and it is all undoable. What the checks find wrong
with a goal is shown on it, and clicking the problem in the problems list
opens it. Renaming a goal, a character, a property or a thing changes
whatever asks after it. The day table at the top of Cast notes where a goal
can take someone ("Quince → pantry for 'Find the cellar key'"), since a go
step overrides their schedule while the goal lasts. **with…**, beside Play
from here, can start a run with goals already succeeded or failed
(`--set goal.q.find_key=1`).

### The journal

J during play opens the journal. In a story with quests of the player's
own (see [Quests](#quests)) it has two pages, **Your quests** and
**Others' goals**: Left / Right or a click on a tab turn between them. The
first lists the quests under way (with a deadline, if they have one, and
what they are about), then those completed and failed, then those not yet
taken up (unless hidden); under each, its objectives, ticked as they are
met, one marked `after` appearing once the one before it is met.

The goals' page lists every goal the player knows of (one that
is not hidden and has been taken up), grouped by character, each marked
pursuing, succeeded or failed, with the rumours (`note` steps) heard about
it underneath. As it happens the game says so briefly at the top left
("Quince sets out: Find the cellar key", "Heard: ...", "... succeeded: ...").
Hidden goals stay out of the journal and say nothing.

Played without a window the game prints what came of them:
`goals: 08:00 q find_key taken; 08:05 q find_key done; ...`.
`assets/example_goals.txt` is a small story that uses all of it.

## Cheat codes

A story can have codes for the player to type into the game's console:

```
cheat ROSEBUD | Every key in the house | grant key 5 to m | add trust 3
cheat late | An hour later | time 60
```

The code is matched in any case, spaces ignored; the label is what the
game says it did. The effects are `grant thing n to who` (who is needed
here), `add`, `set`, `event ... on|off`, `note ...` and `time n` (minutes
pass, with everyone's goals worked on as they do). Two codes that are the
same, an empty code, or an effect naming something the story does not
have is pointed out by the checks.

In the editor they are under **Scenes > This story > Cheat codes**: each
code has what the player types, what the game says it did, and a list of
effects picked like a goal's steps (Grant, Change or Set a property, Event,
Tell the player, Clock on). Find searches their labels too.

### The console

During play, the grave key (`` ` ``) or F8 opens a one-line console at the
bottom of the screen; type, Backspace to rub out, Enter to run it, Esc to
close. It has every key while it is open, and the story waits. A story's
own code does what the story says (the label is shown, with what changed
hands). These commands are always there:

| Command | Does |
|---|---|
| `help` | lists them |
| `set heat 3`, `add heat -1` | change a property (or an event: `set event.alarm 1`; or anything `--set` takes, such as `set quest.find 2` or `set visited.pantry 1`) |
| `quest find start`, `quest find done`, `quest find fail` | take up, complete or fail a quest, with what follows from it |
| `meet find search` | an objective of a quest is met |
| `travel study` | go to a place on the map (it must be open), as if picked there |
| `craft pie` | the player makes it, if they have what it takes |
| `cutscene bell` | that cutscene plays now, and the story comes back to where it was |
| `give q key 2` | Quince gets two keys (a negative number takes them away) |
| `time 18:30` | the clock moves on to then (tomorrow's, if it has passed), with everyone's goals worked on as it does |
| `goto found` | the story goes on from that scene, everything else as it stands |
| `goals` | opens the journal with every goal in it, hidden ones and those not yet taken up too, for this run |
| `finish q find_key` (or `done`), `fail q find_key` | a goal ends now, with what follows from it |
| `reveal` | the ledger (I) shows hidden things and properties too (marked `*`), for this run |

Anything else is answered "Not a command or a code". A code or command
that does something marks the run as cheated: the save keeps it, and the
Stats screen says so and counts it.

## The player character

A story can say which character the player plays:

```
player p
```

What that character holds is the player's inventory: crafting works from
it, and anything else that needs the player's own things (making something,
taking something) points out a problem while the story has no player. In
the editor it is chosen under **Scenes > This story**.

## Quests

Besides the goals characters set themselves, the player can have quests of
their own, kept in the journal: each has objectives to tick off, what counts
as success or failure, and what follows either.

```
quest find | Find the brass key | when event.heard == 1 | by 18:00
about find | Quince lost the brass key somewhere below stairs. Cook may know.
objective find search | Search the pantry | done visited.pantry >= 1
objective find get_key | Get the key from Cook | done p.key >= 1 | after
objective find dress | Sew a disguise for the ball | done crafted.disguise >= 1 | optional
on quest find done | add trust 2 | note Quince will be pleased.
on quest find fail | add trust -1
quest ball | Go to the ball | hidden
objective ball arrive | Get into the ballroom | done visited.ballroom >= 1
objective ball dance | Dance
```

After the id and the title (what the journal calls it), in any order:

| Part | Means |
|---|---|
| `when event.heard == 1` | taken up when this holds; without one, only when a scene's Quest block starts it |
| `done trust >= 3` | an extra condition for success (several may be given; all must hold) |
| `fail event.dawn == 1` | failed when this holds |
| `by 18:00` | a deadline (the story needs a clock): failed if not done by then; taken up after that hour, it is the next day's |
| `hidden` | not listed in the journal until it is taken up |

`about` gives the journal a description. Each `objective` has an id (unique
in its quest), the journal's text, and any of `done <condition>` (met when it
holds; without one, only when a scene says so), `after` (hidden, and not
met, until the objective before it is) and `optional` (not needed for
success). A quest succeeds once every objective that is not optional is met
and its `done` conditions hold. What follows (`on quest ... done` and `on
quest ... fail`) can be `grant` (to the player when nobody is named), `add`,
`set`, `event`, `note` (the player hears it) and `craft` (the player makes
it). The word `quest` after `on` is what tells these from a goal's
(`on q find_key done`), so no character may be called `quest`.

In a scene:

| Block | Does |
|---|---|
| `quest start find` | takes it up now |
| `quest done find` | it succeeds now (taken up first, if it was not) |
| `quest fail find` | it fails now |
| `quest meet find get_key` | that objective is met now (one met before the quest is taken up counts once it is) |

Quests are looked at as the story's time passes, at the same moments as
characters' goals, and also with every line the player moves past (so a
key found in a scene ticks off its objective even when the clock does not
move), in the order the story lists them. Conditions anywhere read
`quest.find` (0 not taken up, 1 under way, 2 succeeded, -1 failed) and
`quest.find.get_key` (1 once met). The game says what happened ("New
quest: ...", "Done: ...", "Quest complete: ...", "Quest failed: ...") and
keeps it on the journal's **Your quests** page (J); a save keeps how every
quest stands.

## Crafting

Things can be made from other things:

```
recipe disguise | A disguise | needs cloth 2, thread 1 | tools needle | makes disguise 1 | at study | takes 30 | known event.heard == 1 | then add trust 1
recipe pie | A pie | needs flour 1 | makes pie 1 | at pantry | takes 20
```

| Part | Means |
|---|---|
| `needs cloth 2, thread 1` | used up |
| `tools needle` | needed to hand, but kept (several, separated by commas); a thing both used up and a tool needs one more than it uses up, and a thing named twice needs both amounts together |
| `makes disguise 1` | what it makes |
| `at study` | only there (the player is where the story is; anyone else where they are); without it, anywhere |
| `takes 30` | minutes on the clock it takes, with everyone's goals and the quests worked on meanwhile |
| `known event.heard == 1` | known only while this holds; without it, known from the start |
| `then add trust 1` | what else follows (several may be given): `grant`, `add`, `set`, `event`, `note` |

The player makes things on the crafting screen (C during play, while the
story waits on a line, a choice or the map, but not in a cutscene), from
what they hold. It lists the recipes known now (one not yet known is not
shown) with whether each can be made; beside the one picked are what it
uses up and needs to hand (held against needed), what it makes, where and
how long. Up / Down or the mouse pick, Enter (or the button) makes it, and
C or Esc close the screen. A recipe that cannot be made says why ("not
known", "must be at the study", "needs 1 more thread", "needs the needle"). A character can make something
as a step of a goal (`step c bake | craft pie`): the step waits until they
can, and then they are busy for its minutes. `craft pie` can also follow a
goal's or a quest's outcome, or be a cheat code's effect (made by the
player). Conditions read `crafted.pie`: how many times it has been made, by
anyone. A story with recipes needs a player character.

## The map

A story can have a map of places for the player to travel between:

```
map Below Stairs | image vista | roam event.heard == 1
map_place ballroom | The ballroom | 0.5 0.2 | scene ball | open p.key >= 1 | minutes 5 | note Locked: you need the brass key.
map_place pantry | The pantry | 0.3 0.7 | scene pantry_visit | show visited.pantry == 0 | minutes 10
map_place study | The study | 0.75 0.45 | scene study_visit | minutes 5
map_path pantry study
map_path study ballroom
```

The `map` line has the map's title, then `image <background>` (a painting
drawn faded under the map; without one, the map is drawn on parchment) and
`roam <condition>` (while it holds the player may open the map with M at any
time and leave the scene for somewhere on it). Each `map_place` names a
place (a background), its label, where it is drawn (two numbers from 0 to 1
across and down the frame), and any of `scene` (where the story goes on on
arriving: needed), `show` (on the map only while this holds), `open` (can be
gone to only while this holds; shown locked otherwise), `minutes` (how long
the journey takes, with everyone's goals and the quests worked on) and
`note` (the hint shown while it is locked). A `map_path` draws a road
between two places.

A scene's `travel` block stops the story for the player to pick an open
place on the map, as a choice does (and, like a choice, it is saved by
itself and can be saved at). If no place is open the story goes straight on
past it, also when the last open place closes while the map is up (by
something made at the workbench, say). While `roam` holds, M opens the same
map at any line or choice (not in a cutscene, nor during a `wait` or a timed
`fade`), and M or Esc close it again. Roaming away from under a fade's veil
lifts it, since the scene that would have lifted it is left for good.

The map screen shows the places on parchment or over the faded painting,
the roads between them, the place the story is in ("you are here"), and
small name tags for who is where now. A locked place is drawn dim with a
padlock. The arrow keys move to the nearest place that way, or the mouse
points at one; along the bottom are its name, the journey's minutes and,
while it is locked, its note. Enter or a click goes there; the time of day
is in the corner, since a journey takes time. Conditions read
`visited.pantry`: how many times the player has arrived there by the map.
Played without a window, a `travel` goes to the first open place.

In the editor, **Map** (in the top bar) shows the map as the game draws it:
the parchment, or the chosen painting faded, with a pin for each place.
Put one of the story's places on the map from the menu above it (it starts
with a label made from its name and the first scene that shows it), drag a
pin to move it, and drag from the small round handle beside a pin to
another pin to draw a path; click a path to pick it. **Delete** removes the
picked place or path and the arrow keys nudge a place. The panel beside the
map holds the map's title, picture and roam condition, and for the picked
place its label, the scene it goes on at, the journey time, where it is,
when it is shown and when it is open, and the note shown while it is
locked. A place with a problem is ringed in red on the map, and the
problem is written in its panel; clicking a map problem in the problems list
opens the map at that place. Everything is undone like any other change.

## Exploring a place

A place can have hotspots: boxes on its painting that the player clicks.

```
spot pantry shelf | The shelf | 0.05 0.2 0.25 0.35 | look Jars of jam, and a reel of thread. | take thread 1
spot pantry flour | The flour sack | 0.55 0.55 0.2 0.3 | look Flour, and something that glints in it.
use pantry flour |  | when p.key == 0 | say You dig in the flour and find the brass key. | goto found_key | grant key 1
use pantry flour | key | say It is already found.
spot pantry door | The door to the hall | 0.85 0.1 0.14 0.8 | look The hall is beyond. | go leave_pantry
talk c | pantry | cook_chat
```

A `spot` line names the place and the spot's id, its label (shown under the
cursor) and its box (left, top, width and height, each from 0 to 1 of the
frame), then any of:

| Part | Means |
|---|---|
| `look It is still warm.` | said when it is clicked with nothing in hand |
| `take key 1` | put in the player's inventory on that click; the spot is then gone, and `spot.pantry.shelf` reads 1 |
| `show heat >= 1` | there only while this holds |
| `go hall` | the story goes on from this scene on that click (a door, a path) |

A `use` line, under its spot, says what using something on it does: the
item (or nothing, for clicking it with nothing in hand), then any of `when`
(only while this holds), `say`, `goto` (a scene to go on from), `consume`
(the item is used up), and actions (`grant`, `add`, `set`, `event`, `note`,
`craft`; a grant with nobody named goes to the player). The first use that
applies is the one done; with nothing in hand, a use comes before the
spot's look, take and go. Using anything else does nothing ("Nothing
happens."). A `talk` line makes someone clickable while they are in that
place (nothing between the bars: anywhere they are) and the condition, if
any, holds: clicking them goes on to the scene.

A scene's `explore` block (or `explore pantry`, for a place other than the
one the story is in) stops the story while the player explores, until a
`go`, a use's `goto` or a talk leads on; the story goes on from that scene.
The checks point out a place with nothing that leads on (a spot's `go`
is not a way on while a use for a plain click, which comes first, can
answer without a `goto`). If nothing there can lead on, even after taking,
using and making what the player could, the story goes straight on past the
block (every order of what the player could do is looked at, so a lever
pulled three times, levers set just so, or a key kept for the right door
still counts as a way on); the same goes
when something done there (or made, or cheated) closes the last way on, once
what it said has been read. Taking things and
using them needs a player character. Played without a window, an `explore`
follows the first spot (in the story's order) that leads on, or else talks
to the first person who can be talked to, or else takes what can be taken
and tries each use once and looks again; with nothing at all to lead on, the
story goes straight on.

### Playing it

The place's painting is shown with faint corner marks on each hotspot. The
label of what is under the pointer follows it ("The flour sack"; with an
item in hand, "Use Brass key on The flour sack"), and a click does it: what
is said appears above the inventory strip, what is taken goes into the
strip, and a click that leads on reads what it said as a line, then the
story goes on. People there with a `talk` are clicked over their portrait
("Talk to Cook"); someone there with no room on stage gets a name tag down
the right instead.

The inventory strip along the bottom holds the player's items. Click one to
take it in hand, then click a hotspot to use it there; click another item
to put the two together, which makes whatever known recipe uses both (or
says "These don't go together", or why the recipe cannot be made now).
Clicking the item in hand again, a right click, a click on nothing or Esc
puts it away. With more items than the strip has room for, its last box
("More 1/2") turns to the next page of them; the item in hand stays in hand,
so any two can be put together.

From the keyboard: Tab lights the next hotspot, person or item (in a place
being explored Tab does not hide the text box), Enter clicks what is lit, I
takes the next item in hand. A save made while exploring comes back to the
place, and a cutscene set off by something done there plays and then comes
back to it. In the 3D presenter a place being explored is shown as its
painting.

In the editor, **Hotspots** (in the top bar, or *Hotspots in …* on a place
on the map) shows a place's painting with its hotspots as boxes. Drag on the
picture to draw a new one; drag a box to move it and its handles to resize
it (it stays inside the picture); **Delete** removes the picked one and the
arrow keys nudge it (Shift: further). The panel beside the picture edits the
picked hotspot: its label and id (renaming it keeps the conditions that ask
about `spot.<place>.<id>`), its box, what it says when looked at, what can
be taken from it, where it leads, when it is there, and its uses in order
(the item or a plain click, a condition, what is said, where it leads,
whether the item is used up, and what else it does). Under the list of the
place's hotspots is the story's list of who can be talked to: who, in which
place (or anywhere), the scene it goes on at and a condition. A grant in a
use's effects starts out going to the player. Problems are shown on the box
(a red or gold outline), in the hotspot's panel and under the use or talk
they are about (a talk with no scene yet is saved, and shown as an error on
that talk until it has one). Find searches what hotspots and map places
say. A character, thing or property that the map, a hotspot or a talk still
names cannot be deleted, and renaming a thing leaves a use's `craft`, which
names a recipe, alone.

## Cutscenes

A scene that starts with a `cutscene` line plays by itself when its
condition holds, wherever the story is, and then the story comes back to
where it was:

```
*bell
cutscene p.key >= 1 | priority 1
letterbox on
camera 0.5 0.3 1.5 | 2
shake 0.6 | 5
n: Somewhere upstairs, a bell rings for the ball.
wait 1
camera 0.5 0.5 1 | 1
letterbox off
```

It plays once, unless the line says `every` (then each time the condition
holds again, but not twice in a row without a line of the story in
between); of two due at once, the higher `priority` plays first (0 if not
given). The game looks for one after a line has been read, after a choice,
after arriving somewhere, and after something done in a place being explored
(a click, an item used, two put together). A cutscene ends when
its scene's own lines run out (it does not run on into the next scene) or
at a `return`. A choice inside it is allowed: the chosen scene is played as
part of it, and comes back the same way. A `goto` (or an `if ... goto`)
leaves it for good, and the story goes on from there. Conditions read
`seen.bell`: how many times it has played. The checks point out an `every`
cutscene that would play over and over because nothing in it changes what
it tests, or because what it does keeps its own condition true (its own
`seen` count goes up each time it plays, and nothing after a `return` is
done). A save keeps which cutscenes have just ended, so one does not play
again straight after a load.

Any scene may use these blocks to stage itself:

| Block | Does |
|---|---|
| `camera 0.3 0.5 1.4 \| 2` | pans and zooms the painting to that point (0 to 1 across and down) at that zoom (1: the whole picture) over two seconds (left out: at once) |
| `shake 0.5 \| 6` | shakes the picture for half a second, six pixels each way |
| `letterbox on` / `letterbox off` | black bars slide in above and below, or out |
| `wait 1.5` | a pause of a second and a half (not time on the story's clock) |
| `fade black \| 1` | fades to black (or `white`), or back `in`, over a second |
| `walk q right \| 1.5` | someone on stage crosses to another position |

None of these holds the story but `wait` and a `fade` with a time: the next
line is shown while the camera pans or someone walks. The camera stays where
it was put until the next `camera` block or a new place (which starts on the
whole picture); a fade's veil stays until `fade in`, and lines can be shown
over it. When a cutscene ends, its bars slide out and the camera comes back
to the whole picture if its own blocks did not see to that. In the 3D
presenter the bars, fades and walks are shown; the camera only moves over
paintings.

In a cutscene, lines move on by themselves once there has been time to read
them (or on a click), and "HOLD ESC: SKIP" is shown: holding Esc for a
second (the ring fills) skips the rest. Everything it does still happens, at
once (a cutscene it sets off on the way is played, and skipped, within it),
its lines go into the history, and the story is shown again where the
cutscene comes back to (or at a choice inside it, which still waits for the
player). A press of Esc alone in a cutscene (at a line, a choice or a map
inside it) does not offer to go back to the title.

`assets/example_adventure.txt` is a small story that uses the player
character, quests, crafting, the map, a place to explore and a cutscene.

## Walking through the story in 3D

A story's places can be shown as paintings, or as a 3D world you walk
through, drawn by the [Bevy](https://bevyengine.org) engine. The story is
the same either way: the same lines, choices and properties, and the same
text and meters on screen. In a 3D place the painting gives way to a built
room, the cast stand in it as upright cut-outs of their portraits that turn
to face you, and you are free to wander about while they talk.

| | |
|---|---|
| ![The servants' hall](docs/world_pantry.png) | ![Breakfast at the axis](docs/world_axis.png) |
| ![The arrivals dock](docs/world_dock.png) | ![The terrace, and the world overhead](docs/world_vista.png) |
| ![The ballroom](docs/world_ballroom.png) | ![A place left as a painting in the same story](docs/world_study.png) |

The choice is made per story, and can be overridden per place:

```
render 3d            every place is a 3D world ...
render study 2d      ... except the study, which stays a painting
```

or, the other way round, a painted story with `render vista 3d` for a
single place. In the editor it is under **Scenes > This story > Places are
shown as**, with a place-by-place list below it, and on every Background
block ("shown as"). Scenes in 3D places carry a "3D" mark on the graph.
(The last picture above is the study left as a painting while the rest of
that story is in 3D: both are shown in the one window.)

The engine is a large dependency (several minutes to build the first time),
so it is an opt-in feature:

```bash
cargo run --release --features world3d
```

| Key | In a 3D place |
|---|---|
| W A S D | walk (Shift to hurry) |
| Left / Right, or Q / E | turn |
| hold the right mouse button | look around |
| Up / Down | pick a choice |
| hold Tab | hide the text to look around |

Everything else (the journal on J, your decisions on L, stats on T, crafting on C, the map on M,
the console on `` ` `` or F8, where typing goes to the console and nobody
walks) is as in the table
under Controls, except that A walks
rather than toggling auto-advance (it still does over a painting), the
right mouse button looks around rather than hiding the text, and Left /
Right change a setting only while the settings screen, the journal or the
map is open (the map, crafting and journal screens are drawn over the 3D
view, and while the map is open nobody walks). A build without the
feature plays the same stories and shows the paintings instead, saying so
once; `--2d` asks for that on purpose. All seven places the game paints
have a 3D build, each a description in `assets/places/` of simple shapes,
lights and air; a story can replace any of them with its own (next
section). Enhanced portraits from ComfyUI are used for cut-outs in 3D too.

To check a build on a machine with no screen or graphics card:

```bash
cargo build --features world3d && tools/world3d_shots.sh /tmp/shots
```

takes a picture in each place (under `xvfb-run` with Mesa's software Vulkan,
`mesa-vulkan-drivers`; that is how the pictures above were made). It has
only been run that way: on a software renderer, not yet on a real graphics
card.

## 3D environments and 3D characters

**Places are data.** A 3D place is a JSON file: its parts (boxes, cylinders,
spheres, capsules, or glTF models), its lights, its air (sky, ambient light,
fog), where you start, where the cast's left, centre and right stand, the
floor you may walk on and what is in the way. The game's own seven are in
`assets/places/`. A story keeps its own versions in a `world` folder beside
its story file (`world/<place>.json`), with model files in `world/models/`;
they travel with an exported bundle.

**The World view** in the story editor is a 3D editor for them:

![The 3D environment editor on one of the game's own places](docs/editor_world.png)

- Pick a place; it opens as this story's version, or the game's own.
- Add boxes, cylinders, spheres, capsules, lamps, a sun, no-go areas, or a
  model file (`.glb` / `.gltf`, uploaded or already in the story).
- Click to select; drag to move across the floor (Shift: up and down); the
  panel on the right sets position, size, turn, colour, glow, roughness,
  metal, whether it is solid and whether it casts a shadow.
- The green post is where you start, the red, yellow and blue posts where
  the cast stand; the green outline is the walkable floor.
- Drag empty space to look around, scroll to zoom, right-drag to slide.
  Ctrl+Z undoes, Ctrl+Shift+Z or Ctrl+Y redoes, Ctrl+S saves, Delete removes the selected part. A ceiling
  or wall standing between you and the middle of the room is left out of
  the view so that you can see in ("See in", on by default).
- "An empty room" starts from nothing; "The game's own" goes back to the
  built-in place (this story's version is set aside, not deleted).
- **Snap to grid** (on by default; **G** turns it on and off): moving
  something, adding it, and the arrows of the position and turn fields keep
  to a grid of 0.1, 0.25, 0.5 (the default) or 1 metre, counted from the
  place's origin, and turns to multiples of 15° (the default), 45° or 90°.
  A part snaps by its middle on x and z, and on y when moved up and down
  (Shift); its size is never snapped, and a number typed into a field is
  kept as typed. Hold **Alt** while dragging to place freely. The grid is
  drawn faintly on the floor at its step. The game's 3D edit mode follows
  the same rule.
- **✦ Make with AI** asks Claude or Ollama (the same choice of provider and
  model as the other AI dialogs) for an object, or a group of them: "a
  grandfather clock", "a long dining table set for six", "market stalls
  along the left wall". The model is told the place's size and what is in
  it, and builds the object from boxes, cylinders, spheres and capsules at
  real-world sizes about its own base, with a lamp or two of its own if it
  gives light. It is shown highlighted in the view, standing where the
  middle of the view meets the floor, or on top of the selected part, on
  the grid; "Place it again" follows the view or the selection, "Turn"
  turns it. **Add to the place** puts it in as one step that Undo takes
  back, its parts named after it (`clock: case`, `clock: face`) so that the
  list keeps them together. What the model sends is cleaned by the rules
  for a place, and kept to one object's size (at most 200 parts and 4
  lights, within 40 m of its base).
- **Objects.** Parts whose names share what comes before a colon are one
  object: with "Move the whole object" (in the part's panel, on by
  default), dragging one of them, or changing its position fields, moves
  them all.

The same files can be edited from inside the place, walking about in it on
the desktop or in a headset (`--edit-world`): see
[Editing a place from inside it](#editing-a-place-from-inside-it).

The view there is a plain sketch (flat light, model files shown as
placeholder boxes); the game lights the same description with shadows, lamps
and fog:

| | |
|---|---|
| ![Building a room in the editor](docs/editor_world_new.png) | ![A story's own place in the game, with a model file and a 3D figure](docs/world_own.png) |

**Characters in 3D** can be, each to their own (Cast > "In a 3D place", or a
`model` line in the story file):

| | |
|---|---|
| a cut-out of their portrait | the default; turns to face you |
| `model p \| figure` | a 3D figure built from their look: skin, hair and coat colours, with brows, eyes and mouth that follow their expression |
| `model v \| varrow.glb \| 1.2` | a glTF model from `world/models/`, shown at 1.2 times its made size |

![3D figures standing in for the cast](docs/world_figures.png)

A model must be one file: a `.glb`, or a `.gltf` with everything embedded
(one that keeps its mesh or textures in other files is refused, with the
advice to save it as `.glb`). If a character's model file is missing they
appear as their cut-out instead. Model support is limited to what the
engine's glTF loader shows as a still scene: meshes and materials (with PNG or JPEG textures). Animations in a
file are not played, and a model keeps one face whatever the character's
expression. It has been tried with a small generated model
(`node tools/make_glb.js out.glb`), not with a rigged character from a
modelling package.

## In a VR headset

The 3D world can be walked through in a headset, through
[OpenXR](https://www.khronos.org/openxr/) (so SteamVR, Monado, the Meta and
Windows Mixed Reality runtimes and the like), using the Bevy community's
OpenXR plugin:

```bash
cargo run --release --features vr -- --vr
```

![Both eyes of the headset in the ballroom, the story's text hanging in the air](docs/world_vr.png)

You stand where the player stands in each place, at your own height, and
are free to look and lean as the headset tracks you. The story's text,
choices and meters hang in the air about two metres ahead as a panel; it
stays put while you look around and comes round in front of you once you
have clearly turned away. Near a wall it moves closer rather than into it.

| Control | Does |
|---|---|
| left stick (on Vive wands: press the left trackpad) | walk, in the direction you are looking |
| right stick, sideways | turn in 30 degree steps |
| right stick, up / down | pick a choice |
| either trigger | advance, confirm |

Bindings are suggested for Oculus Touch, Valve Index, HTC Vive and Windows
Mixed Reality controllers, and for OpenXR's simple controller (advance
only). The keyboard and mouse keep working, and the window on the desktop
shows the ordinary view. Comfort choices: turning is in steps, walking is at
a steady pace, and the gentle swaying of the zero-gravity room is left out.
Real steps in your room move you through the place too and stop at its
walls, and turning pivots about where you stand, not about the middle of
your play area.

Places that a story leaves as paintings, and the title screen and chapter
cards, are shown on a large screen in the dark, so any story can be played
this way, including one with no 3D places at all:

![A painted scene in the headset](docs/world_vr_painting.png)

If no OpenXR runtime or headset is found, `--vr` says so and carries on as
the desktop 3D game. On Linux the OpenXR loader must be findable as
`libopenxr_loader.so` (the `libopenxr-dev` package provides that name).

**How far this is tested.** No headset was available where this was
written. It has been run against the Monado runtime's *simulated* headset
on a software renderer (`tools/vr_check.sh` repeats that, and made the
pictures above): the OpenXR session starts, both eyes are rendered, the
text panel is drawn, the controller actions are accepted by the runtime.
Nothing has been tried on real hardware: controller bindings, the feel of
walking and turning, the panel's size and height, and performance at a
headset's frame rate are all unverified until someone puts one on.

### Editing a place from inside it

A place can also be edited while you stand in it, on the desktop or in a
headset, rather than from above in the editor's World view:

```bash
cargo run --release --features world3d -- --edit-world pantry
cargo run --release --features vr -- --edit-world pantry --vr
```

The story waits, the cast stay away, and you walk about freely, through the
furniture and a little way past the walls. Point at a part (the crosshair in
the middle of the window, or a thin beam from either controller) and it is
outlined; pick it up and it moves with you, keeping its distance, and in a
headset it turns as your hand turns. Lamps show as small glowing balls and
can be carried too; the start (green) and the cast's places (red, yellow,
blue) show as posts, to be moved in the World view. A model file is carried
whole (a missing one shows as a pink box). With no place named,
`--edit-world` edits the first 3D place the story reaches (`--start` a
scene to choose).

![Editing the study from inside it](docs/world_edit.png)

| On the desktop | In a headset | Does |
|---|---|---|
| hold the left mouse button | hold the grip | carry what you point at |
| mouse wheel, while carrying | turn your hand | turn it about the upright |
| + / - | the other stick up / down, while carrying | a tenth bigger / smaller |
| Ctrl+D | A or X, while carrying (leaves a copy where it is) | copy |
| Delete | B or Y | delete what you point at |
| 1, 2, 3, 4 | trigger (A or X when not carrying picks the shape) | add a box, cylinder, sphere or capsule: on the desktop standing where you aim, in a headset at your hand |
| Ctrl+Z | menu button | undo (up to 100 steps) |
| Ctrl+S | hold the menu button for a second | save |
| G | thumbstick click | snapping to the grid on / off |
| [ / ] | thumbstick click, while carrying | a finer / coarser grid |
| T | | turns in 15, 45 or 90 degree steps |
| W A S D, Q / E, right mouse drag | as when playing | walk and look |
| Esc (twice with unsaved changes) | | leave |

**The grid** is the same as the World view's: positions snap to multiples of
0.5 m (or 0.1, 0.25 or 1) counted from the place's origin, across the floor
always and up and down once a part has really been lifted or lowered; turns
snap to 15 degrees (or 45 or 90); a part is snapped by its middle, and its
size is never snapped. Snapping is on from the start.

**Saving** writes the story's `world/<place>.json` exactly as the World view
does (brought within bounds, written beside the file and then renamed over
it), so the browser editor and the game read it back unchanged. The status
lines along the top of the window (in a headset, on the text panel) give the
place, the grid, what you are pointing at or carrying, and notes such as
"Saved". Closing the window with unsaved changes asks first, as Esc does
(close again to leave). If the story's own file for the place cannot be read
(a hand edit gone wrong, say), the game's own place is opened instead and the
status says so; the first save sets the unreadable file aside as
`<place>.json.unreadable` rather than writing over it. Carrying a part moves
it without touching its turn unless you turn it.

On an Index controller, which has no menu button, the left B is the
menu button (so only the right B deletes); a Vive wand has grip, trigger and
menu only.

**How far this is tested.** The arithmetic (pointing at turned parts,
carrying, snapping, copying, undo, saving) is unit-tested, and
`python3 tools/world_edit_check.py` drives the desktop edit mode on a
virtual display with simulated keys and mouse: it adds a box, carries a
wall, undoes, deletes and saves, and reads back the file. In a headset it
has only been started against Monado's simulated headset
(`BSAS_VR_EDIT=1 tools/vr_check.sh`): the session starts with the pointing
poses attached and the panel shows the edit status. The controllers
themselves, the beams, carrying with a real hand and the bindings on each
make of controller have not been tried on real hardware.

## Managing the library

**Manage** in the editor's top bar is the place to look after stories:

![The Manage view](docs/editor_manage.png)

- **Figures** for the open story: scenes, lines, words, a rough reading
  time, choices, endings and how many lines each speaker has.
- **Earlier versions.** Whenever a change is saved, the version before it is
  kept in `.history/` beside the story (at most one every five minutes, the
  newest 30; always when a save replaces the story with another version). "Take a snapshot now" keeps a named one that is never thinned
  out. Restore shows a version in the editor as an unsaved, undoable change;
  nothing on disk changes until you save.
- **Lock.** A locked story cannot be saved over or removed until it is
  unlocked, and neither can its pictures, recordings, voice settings or
  history (a `story.txt.locked` file beside it; the game is not affected).
- **Stories.** Every story with its word count, its size on disk split into
  story, art and sound, and when it was last saved; open, duplicate or
  remove from here. "Free ..." deletes what was only set aside: replaced
  pictures and recordings, and the session's backup copy.
- **Removed stories** can be brought back, or deleted for good.

Two more conveniences:

- **Find** (Ctrl+F) searches all dialogue, choices, cards, endings and
  notes, and the labels and rumours of characters' goals and the labels of
  cheat codes, and what the story, characters, things, properties, chapters
  and music are called (ids are found but never replaced); a result opens its line (or its goal or cheat code), and "Replace all" is one undoable step.
  It can match whole words only, or a regular expression (the replacement
  may use `$1`, `$2`… and `$&`), and look in the whole story, the chapter you
  are in, or the selected scene. Enter and Shift+Enter (or the arrows) step
  through the matches one at a time, selecting each block; **Replace**
  changes only the match shown and moves to the next.
- **Drafts.** Unsaved work is kept in the browser as you type. If the page
  is closed or crashes, the editor offers it back the next time that story
  is opened in the same browser.


The story menu's **Files** group moves stories in and out of the editor as
single files:

| Menu entry | File | Holds |
|---|---|---|
| Export this story | `<name>.story.json` | the story (cast, properties, tracks, chapters, scenes) and its art and sound choices |
| Export with its art and sound | `<name>.bundle.json` | the same, plus the enhanced pictures, recordings and voice samples |
| Export as a story text file | `<name>.story.txt` | the story in the plain text format the game reads |
| Import a story from a file | any of the three, or a bare story in JSON | |

An import always becomes a **new** story in the library; nothing already
there is changed. Unsaved changes are saved before an export, so the file
is what is on screen. The JSON looks like this:

```json
{
  "format": "below-stairs-story",
  "version": 1,
  "story": { "title": "...", "characters": [], "vars": [], "tracks": [], "chapters": [], "scenes": [] },
  "prefs": { "prompts": {}, "workflows": {}, "voices": {} },
  "files": { "enhanced/bg_vista.png": "<base64>", "audio/music_estate.flac": "<base64>" }
}
```

`story` is exactly what the editor edits, so the file can be written or
changed by other tools; a block is `{"t": "say", "who": "p", "text": "..."}`
and so on. `files` is optional. On import only pictures (`enhanced/*.png`),
recordings (`audio/*`) and voice samples (`audio/samples/*`) with plain file
names are accepted; anything else in `files` is left out and reported.
Pictures larger than 8192 pixels a side are refused, and one file can carry
up to 512 MB; a story with more art and sound than that is exported alone
and its `enhanced` and `audio` folders copied by hand. A cut-off or damaged
`.json` file is refused rather than guessed at.
A story file from elsewhere is as trustworthy as its sender: it cannot write
outside its own new folder, but read it before you play it.


The game plays whatever recordings it finds beside the story, in `audio/`:

| File | Played |
|---|---|
| `music_<track>.<ext>` | looped, from a `music <track>` line until the next one (`music off` stops it) |
| `voice_<who>_<hash>.<ext>` | when that speaker says exactly those words (`n` is the narrator) |

FLAC, MP3, Ogg Vorbis and WAV are read. Anything missing is simply silent,
so the game works with none, some or all of it recorded. A line's file name
is made from its words: reword the line and it needs recording again.

The files are made in the editor's **Sound** view, through ComfyUI:

- **Music.** Add a track, describe it ("slow tense low strings, a ticking
  pulse"), set its length and press Generate. Start it in a scene with a
  **Music** block. In the story file: `track id | Title | seconds | prompt`
  and `music id`.
- **Voices.** Each speaker gets a voice: a stock voice picked from a list, or
  one cloned from a short sample recording you upload (5 to 15 seconds of
  clear speech; some workflows also want the words spoken in it). "Record
  missing lines" sends every unrecorded line of that speaker; single lines can
  be redone, played back and removed. Choices are kept with the story in
  `art.json`, samples in `audio/samples/`.
- "Tidy up old recordings" sets aside the files of lines that were reworded
  or cut (into `audio/.removed`).

![The Sound view](docs/editor_sound.png)

Which workflow does the work is selectable, per kind and per speaker:

| Workflow | Needs |
|---|---|
| `music_stable_audio.json` | Stable Audio Open checkpoint and its T5 text encoder (local) |
| `music_ace_step.json` | ACE-Step checkpoint (local) |
| `voice_elevenlabs.json` | stock voices; ComfyUI's ElevenLabs partner node, a **paid** service |
| `voice_elevenlabs_clone.json` | a sample; the same paid service |
| `voice_f5_clone.json` | a sample and its transcript; the ComfyUI-F5-TTS custom node (local) |

Partner nodes need a Comfy account key. Set it in the environment when
starting the editor (`COMFY_ORG_API_KEY=... cargo run -- --editor`); it is
sent to your ComfyUI server with those jobs and never written to a file or
shown in the page. See [`comfyui/README.md`](comfyui/README.md) for the
details and for what has and has not been tried against a real server.

## Graphics

All artwork is procedural: there are no image files in the game. Each scene
is shaded per pixel with lit materials, perspective floors, soft shadows and
a small animated overlay (firelight, drifting breakfast, the hologram). The
six human characters come from one parameterised portrait renderer and have
six expressions each.

### Enhancing the art with ComfyUI

The paintings can be exported as guide images and repainted by a diffusion
model through ComfyUI, with the game's art holding the composition (img2img
plus ControlNet). See [comfyui/README.md](comfyui/README.md). In short:

```bash
python3 comfyui/enhance.py export
```

```bash
python3 comfyui/enhance.py run
```

The results go to `assets/enhanced/` as `bg_<name>.png` and
`spr_<who>_<expr>.png`. The game loads whichever of those exist in place of
its own painting (any resolution; sprites need transparency) and falls back
to the procedural version for the rest. `--procedural` ignores them,
`--art-dir DIR` or `$BELOW_STAIRS_ART` loads them from elsewhere. You can
drop hand-painted replacements there too.

## How it is built

- `src/gfx.rs` - software renderer: ARGB canvas, anti-aliased primitives,
  alpha compositing, noise, blur, resampling, PNG I/O, bitmap font.
- `src/art/` - the artwork: `paint.rs` (shading toolkit), one module per
  scene, `people.rs` and `swan.rs` for the cast, and `mod.rs` (registry,
  enhanced-art loader, guide export).
- `src/script.rs` - the story: document model (text and JSON), validator,
  compiler and virtual machine.
- `src/editor.rs`, `src/editor.html` - the story editor: a small local web
  server (story library, previews) and the page it serves.
- `src/comfy.rs` - the editor's ComfyUI client: workflow filling and
  checking, uploads, and the job queue.
- `src/game.rs` - title screen, dialogue, choices, HUD, save/load.
- `assets/story.txt` - the whole story, cast and properties, in a small
  line-based language documented at the top of the file. Edit it by hand or
  with the editor; the game reads it at start-up (`--story FILE` for another,
  `--start LABEL` to begin at a scene).
- `comfyui/` - the enhancement suite: workflows, runner, tests.

## Testing

```bash
cargo test
```

The tests validate the story, play every possible combination of choices to
check that each one reaches an ending and that all five endings are
reachable, and check that the story file survives a round trip through the
editor's formats unchanged. The example stories in `assets` are checked the
same way; `assets/example_adventure.txt` also plays its quests, crafting,
map, hotspots and cutscene (`--story assets/example_adventure.txt --autoplay 0`).

The editor has a browser test (needs Node with Playwright):

```bash
cargo build && node tools/editor_e2e.js
```

```bash
cargo build && node tools/editor_sound_e2e.js
```

```bash
cargo build && node tools/editor_io_e2e.js
```

```bash
cargo build && node tools/editor_manage_e2e.js
```

```bash
cargo build && node tools/editor_world_e2e.js
```

```bash
cargo build && node tools/editor_schedule_e2e.js
```

```bash
cargo build && node tools/editor_holdings_e2e.js
```

```bash
cargo build && node tools/editor_adventure_e2e.js
```

The last covers the player character, quests, recipes, the adventure and
staging blocks and cutscene settings: made, undone, saved as text, read
back, played, checked, found and renamed.

```bash
cargo build && node tools/editor_ai_e2e.js
```

```bash
cargo build && node tools/editor_world3d_e2e.js
```

```bash
cargo build && node tools/editor_map_spots_e2e.js
```

This one covers the Map view and the hotspot editor: places put on the map
and dragged, paths drawn, hotspots drawn, moved and resized, their panels
and the talks, undo, problems, Find, and a save, play and reload.

```bash
cargo build && node tools/editor_world_ai_e2e.js
```

The last covers the World view's grid (snapping a drag, the field arrows,
G and Alt) and making an object with AI, against the stand-in for Claude
and Ollama (needs Python 3).

The 3D world has its own unit tests (`cargo test --features world3d`) and
the picture script described above. Editing a place from inside it is
checked on a virtual display with simulated keys and mouse (needs Xvfb):

```bash
cargo build --features world3d && python3 tools/world_edit_check.py
```

```bash
cargo build && node tools/editor_art_e2e.js
```

```bash
cargo build && node tools/editor_chapters_e2e.js
```

```bash
cargo build && node tools/editor_qol_e2e.js
```

```bash
cargo build && node tools/editor_goals_e2e.js
```

The second covers the story library and the Art view, against a mock ComfyUI
server (also needs Python 3); the third covers chapters; the fourth covers
the keyboard editing, the jump palette and back/forward, "Comes from",
Find's options, copy and paste between stories, Play from here with chosen
values, the AI dialog's Stop and kept tries, and remembering where you were;
the fifth makes goals and cheat codes in the editor, undoes them, saves,
plays the goals in the game, reloads them, and checks that their problems
are shown and that Find looks in them.

Starting in a chosen state (`--set`, `--time`, `--has`) and the save folder
are checked headless, with no browser:

```bash
cargo build && node tools/game_start_state_e2e.js
```

`BSAS_SHOTS=DIR cargo test every_screen` writes the history, settings,
save/load, "return to title?", "overwrite?", quick menu, controls (F1), console, journal (both pages), revealed
ledger, stats, crafting and map (at a travel block, locked, roaming and on
parchment), ending and decisions (at the top and scrolled) screens as
pictures, to look at.

The ComfyUI suite has its own tests (no network or GPU needed):

```bash
python3 -m unittest discover comfyui/tests
```

A playthrough can also be run with no window, choosing the listed option at
each choice and writing screenshots:

```bash
cargo run --release -- --autoplay 0,0,1,0,0,2,3 --shots shots
```
