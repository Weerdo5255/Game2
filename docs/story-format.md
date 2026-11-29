# The story file format

A story is a plain text file, such as `assets/story.txt`. The editor reads and
writes this format, and you can also write it by hand. This page lists every
kind of line the file can hold, and each one has an example. Every example on
this page has been run through the game's own checks.

The game's code is the final word on the format. The tables here follow
`LINE_KEYWORDS` and `SPECIAL_VARS` in `src/script.rs`.

## Contents

- [The shape of a file](#the-shape-of-a-file)
  - [Checking a story](#checking-a-story)
  - [Names the game provides](#names-the-game-provides)
- [A first story](#a-first-story)
- [Comments, chapters and graph positions](#comments-chapters-and-graph-positions)
- [Conditions](#conditions)
  - [What a condition can read](#what-a-condition-can-read)
- [Lines at the top of the file](#lines-at-the-top-of-the-file)
  - [The story and its cast](#the-story-and-its-cast): `title`, `character`, `player`, `var`
  - [What characters have](#what-characters-have): `attribute`, `item`, `info`, `holds`
  - [The clock and schedules](#the-clock-and-schedules): `clock`, `schedule`, `interrupt`
  - [Characters' goals](#characters-goals): `goal`, `step`, `on`
  - [Cheat codes](#cheat-codes): `cheat`
  - [Quests](#quests): `quest`, `about`, `objective`, `on quest`
  - [Crafting](#crafting): `recipe`
  - [The map](#the-map): `map`, `map_place`, `map_path`
  - [Exploring a place](#exploring-a-place): `spot`, `use`, `talk`
  - [3D, models and sound](#3d-models-and-sound): `render`, `model`, `track`
  - [Chapters](#chapters): `chapter`
- [Actions](#actions): the shared list for goals, cheats, quests, recipes and hotspots
- [Scene lines](#scene-lines)
  - [Starting a scene](#starting-a-scene): `*label`, `cutscene`
  - [The stage](#the-stage): `bg`, `music`, `show`, `hide`
  - [Dialogue](#dialogue): `who: text`
  - [Choices](#choices): `choice`, `- option`
  - [Flow](#flow): `goto`, `if`, `card`, `end`
  - [Properties](#properties): `add`, `set`
  - [Time and events](#time-and-events): `time`, `pass`, `event`
  - [Moving things between characters](#moving-things-between-characters): `give`, `copy`, `grant`, `trade`
  - [Quests, the map and exploring](#quests-the-map-and-exploring): `quest start|done|fail|meet`, `travel`, `explore`, `return`
  - [Staging](#staging): `camera`, `shake`, `letterbox`, `wait`, `fade`, `walk`
- [Index of line keywords](#index-of-line-keywords)

## The shape of a file

- **One element per line.** Each line is trimmed before it is read, so
  indentation does not matter. Blank lines are skipped.
- **The first word says what the line is.** Four other forms are checked
  first. A line that starts with `#` is a comment. A line that starts with
  `*` is a scene label. A line that starts with `- ` (a dash and a space) is
  a choice option. A line of the form `who: text` is dialogue.
- **Fields are separated by `|`.** Spaces around each field are trimmed. In
  most lines, the parts after the fixed fields start with a keyword, such as
  `when ...`, `done ...` or `by ...`. Those parts can come in any order.
- **Ids** are the short names of characters, properties, things, tracks,
  scenes, quests and so on. An id can use ASCII letters, digits and `_` only.
- **The header and the scenes.** Everything before the first `*label` is the
  header, and that is where the declarations go: `title`, `character`, `var`
  and the other lines in [Lines at the top of the file](#lines-at-the-top-of-the-file).
  After the first label, the file is scenes. Each scene runs from its label
  to the next label.
- **Declare things before you use them.** A `schedule`, `interrupt`,
  `holds`, `model` or `goal` must come after the `character` line it is
  for. A `step` or `on` must come after its `goal`. An `about`, `objective`
  or `on quest` must come after its `quest`, and a `use` must come after its
  `spot`. If one comes too early, it is reported as "this is for ... declared
  above it". The `map_place` and `map_path` lines are the exception: they
  can come before the `map` line.
- **There must be a scene called `start`.** The story begins there. Two
  scenes with the same name is an error.
- **`n` is the narrator.** It is always there and is never declared. Any
  other speaker must be a declared character.
- **Scenes fall through.** When a scene's lines run out, the story goes on
  to the next scene in the file, unless the scene ended with a `goto`, a
  `choice` or an `end`. You get a warning for lines that come after one of
  those in the same scene ("never reached"), and for a story that runs off
  its last line ("finish with an ending or a jump").
- **A line that cannot be read is kept.** It becomes the comment
  `UNPARSED: <the line>` and is reported as `story line N: <message>`. Fix
  it in a text editor, or in the story editor, which shows it in the
  problems list.

### Checking a story

The game checks a story every time it loads one. In a terminal, this runs
the checks without opening a window:

```bash
below-stairs --story my_story.txt --autoplay 0             # errors only
below-stairs --story my_story.txt --autoplay 0 --warnings  # warnings too
```

(From a checkout, run `cargo run --release --` in place of `below-stairs`.)
If the story has errors, the game prints `problems in FILE:` and the list,
and then exits. If it has none, `--autoplay 0` plays the story, always taking
the first option, and prints what happened. The exit code is 1 if the story
has errors (`problems in FILE:`) or if the run reaches no ending
(`no ending reached: <why> ...`). A story whose first option loops back
never ends this way: give a list of options instead, such as
`--autoplay 0,1` (the second choice takes option 1, the rest option 0). The story editor
uses the same checks, and its problems button and F8 show the list.

`below-stairs --story my_story.txt --format-story` rewrites the file in the
layout the editor writes. It adds blank lines between groups and writes out
the default flags. It refuses to run if any line cannot be read, and it
does not keep a backup.

### Names the game provides

| What | Names |
|---|---|
| Backgrounds (places) | `pantry`, `axis`, `dock`, `vista`, `vista_night`, `ballroom`, `study`, and the story's own painted places (`paintings/<name>.json` beside the story, made with Scenes > ✦ New place with AI) |
| Portraits | `p`, `v`, `s`, `q`, `t`, `c`, `a`, or `-` for a character who is never shown |
| Expressions | `neutral`, `smile`, `worried`, `angry`, `smug`, `shock` |
| Stage positions | `left`, `center`, `right` |
| Comparisons | `==`, `!=`, `>=`, `<=`, `>`, `<` |

## A first story

This is a complete story with two characters, a property, a choice and an
ending:

```text
# A short story: two characters, a property, a choice and an ending.
title What Everyone Has | a first story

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

The option in brackets is offered only while its condition holds. The first
time through, only "Ask nicely" is offered. After that, `trust` is 1 and
both options are offered.

The rest of this page uses one larger story for its examples. Its cast is
Peregrine (`p`, the player), Quince (`q`), Cook (`c`) and Marlowe (`m`). Its
places are the built-in backgrounds.

## Comments, chapters and graph positions

```text
# Quince only warms up after a promise.
```

- A comment is a line that starts with `#`. One space after the `#` is
  dropped.
- Comments are kept when the editor saves the file: comments in the header
  stay in the header, and comments in a scene stay where they are in it.
- There are no comments at the end of a line. `add trust 1 # a note` cannot
  be read.

Two comment forms are markers for the editor. They must come straight under
a scene's label, before any other line of the scene (other comments
included), and each one only once:

```text
*start
# @chapter Act One
# @pos 120 80
```

| Marker | Means |
|---|---|
| `# @chapter Name` | The scene is in that chapter (see [Chapters](#chapters)). |
| `# @pos X Y` | Where the scene's panel sits on the editor's graph, in whole numbers. |

If one of these markers is anywhere else, it becomes a plain comment, such
as `(@pos 120 80)`. The game itself ignores both markers.

## Conditions

A condition is **one comparison**: a name, an operator and a value, with a
space on each side of the operator.

```text
- [trust >= 1] Remind Quince of the favour => favour
if heat != 0 goto keep
if clock >= 13:30 goto keep
```

- The operators are `==`, `!=`, `>=`, `<=`, `>` and `<`.
- The value is a whole number. A time of day such as `13:30` is also
  accepted, and it means minutes after midnight, so it is useful with
  `clock`.
- **There is no `and`, `or` or `not`.** To require several things, use the
  parts that can be repeated: a goal's or a quest's `done` can be given more
  than once, and all of them must hold. Or chain `if` lines and scenes.
  None of these can be read:

  ```
  if trust >= 1 and trust <= 3 goto start
  - [trust >= 1 && trust < 2] Ask => start
  if trust=1 goto start
  if trust => 1 goto start
  ```

- **The `event NAME` shorthand.** In most lines in the header, `event fire`
  means `event.fire == 1`. Those lines are goal `when`, `done` and `fail`,
  quest `when`, `done` and `fail`, objective `done`, recipe `known`, map
  `roam`, map_place `show` and `open`, spot `show`, use `when`, talk `when`,
  `interrupt`, and the `cutscene` line. The shorthand is **not** accepted on
  `if` lines or in choice options. There, write `event.fire == 1`.

### What a condition can read

A name is first looked up as one of the story's properties (`var`). If it
is not one, it is read as one of these special names:

| Name | Reads | Example |
|---|---|---|
| `clock` | minutes after midnight (the story needs a `clock` line) | `clock >= 13:30` |
| `day` | the day: 1, 2, ... (the story needs a `clock` line) | `day > 1` |
| `event.<name>` | 1 while that event is on, else 0 | `event.alarm == 1` |
| `@<who>` | 1 while that character is in the place the story is in | `@q == 1` |
| `@<who>.<place>` | 1 while that character is in that place | `@q.study == 1` |
| `<who>.<thing>` | how much of an attribute, item or piece of information that character has | `p.key >= 1` |
| `goal.<who>.<id>` | 0 not ended yet, 1 succeeded, -1 failed | `goal.q.fetch == -1` |
| `quest.<id>` | 0 not taken, 1 under way, 2 succeeded, -1 failed | `quest.find == 1` |
| `quest.<id>.<objective>` | 1 once met, else 0 | `quest.find.get_key == 1` |
| `crafted.<recipe>` | how many times it has been made | `crafted.pie >= 2` |
| `visited.<place>` | how many times the player has arrived there by the map | `visited.pantry >= 3` |
| `spot.<place>.<id>` | 1 once that hotspot's thing has been taken | `spot.pantry.shelf == 1` |
| `seen.<scene>` | how many times that cutscene has played (the scene must have a `cutscene` line) | `seen.bell >= 2` |

Anything else is reported as "unknown property". A property cannot be
called `clock` or `day`. The special names cannot be changed with `add` or
`set`: use `time`, `pass` and `event` lines for the clock and events. An
`interrupt` cannot test `@who` or `@who.place`.

## Lines at the top of the file

These lines go in the header, before the first `*label`.

### The story and its cast

#### title

```text
title The Brass Key | A story below stairs
```

`title Title | Subtitle`. The subtitle is optional. Both are shown on the
title screen.

#### character

```text
character p | Peregrine | #c8b4ff | p
character q | Quince | #ffd27f | q | hair=#a04030 age=0.3
character m | Marlowe | #96e6a0 | -
```

`character id | Name | #rrggbb | portrait | look`. Only the id and the name
are needed.

- The colour is the name tag's colour, written `#rrggbb`.
- The portrait is one of the built-in portraits (`p v s q t c a`). Use `-`,
  or leave it out, for a character who is never shown. Such a character can
  still speak, hold things and keep a schedule, but cannot be the subject of
  a `show` or `walk`.
- The look is a list of `key=value` overrides for the portrait, separated
  by spaces. The colour keys are `skin`, `hair`, `brow`, `iris` and `coat`,
  each written `#rrggbb`. The number keys are `width`, `jaw`, `age`,
  `blush`, `shoulders`, `lashes` and `lips`, and each is clamped to its
  range. The editor's Cast view has a slider for each one.

#### player

```text
player p
```

The character the player plays. What this character holds is the player's
inventory. A story with recipes, or with hotspots that give or take things,
needs a player. You cannot `talk` to the player character.

#### var

```text
var trust | Trust | 0 | meter=5 good
var heat | Suspicion | 0 | meter=3 bad
var q_mood | Quince's mood | 0 | character=q
var tries | Tries | 0 | hidden
```

`var id | Label | starting value | flags`. A property is a whole number the
story keeps. The label is shown when the property changes and on its meter.
The starting value is 0 if you leave it out. The flags are separated by
spaces:

| Flag | Means |
|---|---|
| `meter=N` | Show a meter of size N on screen. The game shows the first four meters. Without this flag, there is no meter. |
| `good` / `bad` | Whether a rise is good news for the player. The default is `good`. |
| `character=id` | The property belongs to that character. The editor uses this to group properties. |
| `hidden` | The property changes silently. |

### What characters have

#### attribute, item, info

```text
attribute nerve | Nerve | 1
item key | Brass key | 0 | | opens the study
item coin | Coins
info secret | Cook's secret recipe | 0 | hidden
info canvas | The fleet is canvas
```

`attribute|item|info id | Label | everyone starts with | hidden | note`.

| Kind | Is |
|---|---|
| `attribute` | a number about a person, such as nerve or rank |
| `item` | how many of something a character carries (never fewer than none) |
| `info` | something a character knows (1) or does not know (0) |

The only flag is `hidden`: the thing is tracked but never shown to the
player. To give a note without the flag, leave the fourth field empty, as in
`item key` above. The note is for you.

#### holds

```text
holds m | coin 5 | key
holds p | cloth 2 | needle | thread 1
```

`holds who | thing n | thing ...`. This is what one character starts with,
in addition to what everyone starts with. An amount left out is 1.

### The clock and schedules

#### clock

```text
clock 08:00 | 2
```

`clock HH:MM | minutes per line`. The story keeps a clock that starts at
that time. Each line of dialogue moves it on by the second number, from 0
to 120 (0 if you leave it out). `time` and `pass` lines in scenes also move
it. A story with no `clock` line has no clock, so `clock`, `day`, deadlines
and schedules have nothing to work with.

#### schedule

```text
schedule q | 06:00 axis breakfast | 12:00 pantry | 22:00 away
schedule c | 05:00 pantry
```

`schedule who | HH:MM place note | ...`. A character's day is a list of
times and places, each with an optional note. They are at the latest entry
whose time has come. `away` means nowhere to be seen. Whoever the schedule
puts in the place where the story is stands on stage, and the game
announces arrivals and departures.

#### interrupt

```text
interrupt c | event fire | vista | flees the kitchen
interrupt q | heat >= 2 | study | reports upstairs
```

`interrupt who | condition | place | note`. While the condition holds, it
overrides the character's schedule and sends them to that place. If several
of a character's interrupts hold at once, the first one listed wins. The
condition can be `event NAME` or one comparison, but it cannot test where
someone is (`@...`).

### Characters' goals

#### goal

```text
goal q fetch | Fetch the key | when trust >= 1 | done q.key >= 1 | fail event.dawn == 1 | by 18:00
goal c bake | Bake a pie | when event heard | hidden
```

`goal who id | Label | parts...`. A character sets out to do something on
their own. They work at it as story time passes: a minute at a time on the
clock, or a line at a time in a story with no clock. The label is what the
journal calls the goal. The parts can come in any order:

| Part | Means |
|---|---|
| `when C` | when they take up the goal; without it, from the start |
| `done C` | success once this holds. Give it several times if all of them must hold. Without it, the goal succeeds once every step is done. |
| `fail C` | they give up when this holds |
| `by HH:MM` | a deadline (the story needs a clock): the goal fails if it is not done by then |
| `hidden` | the goal is pursued but never shown to the player |

#### step

```text
step q fetch | note Quince is asking after the brass key.
step q fetch | go pantry
step q fetch | take key 1 from m
step c bake | craft pie
step c bake | wait 30
```

`step who goal | one action`. The steps are carried out in order. A step can
be any [action](#actions) except `time`. A `take` or a `give` waits until
both characters are in the same place and the thing is there to hand over.
A `craft` waits until the character can make the thing. A `go` overrides the
character's schedule until the goal ends.

#### on

```text
on q fetch done | add trust 1 | event key_found on
on q fetch fail | add trust -1
```

`on who goal done|fail | action | action ...`. This is what follows the
goal's success or failure. It happens at once. The actions can be `take`,
`give`, `grant`, `add`, `set`, `event`, `note` and `craft`. A `take`,
`give` or `craft` that cannot be done is skipped.

### Cheat codes

#### cheat

```text
cheat ROSEBUD | Every key in the house | grant key 5 to p | add trust 3
cheat late | An hour later | time 60
cheat baker | A pie, made | craft pie | note You bake a pie.
```

`cheat CODE | what the game says | effect | effect ...`. The player types the
code into the console (the `` ` `` key or F8). Case and spaces do not count.
The effects can be `grant`, `add`, `set`, `event`, `note`, `time` and
`craft`. A `grant` in a cheat must name who gets the thing (`to p`). A
`craft` is done by the player. Two codes that are the same, or an empty
code, is an error. Using a cheat marks the run as cheated.

### Quests

#### quest

```text
quest find | Find the brass key | when event.heard == 1 | done trust >= 1 | by 18:00
quest ball | Go to the ball | hidden
```

`quest id | Title | parts...`. A quest is the player's own, and it is kept in
the journal. The title is what the journal calls it. The parts can come in
any order:

| Part | Means |
|---|---|
| `when C` | the quest is taken up when this holds. Without it, only a scene's `quest start` takes it up. |
| `done C` | an extra condition for success. Give it several times if all of them must hold. |
| `fail C` | the quest fails when this holds |
| `by HH:MM` | a deadline (the story needs a clock) |
| `hidden` | the quest is not listed in the journal until it is taken up |

A quest succeeds once every objective that is not optional is met and all
its `done` conditions hold. A `quest` line in the header has a `|` in it,
and that is how it is told apart from a scene's
[quest block](#quests-the-map-and-exploring).

#### about

```text
about find | Quince lost the brass key somewhere below stairs. Cook may know.
```

`about quest | description`. The journal shows this text with the quest.

#### objective

```text
objective find search | Search the pantry | done visited.pantry >= 1
objective find get_key | Find the key in the pantry | done p.key >= 1 | after
objective find dress | Sew a disguise for the ball | done crafted.disguise >= 1 | optional
objective ball dance | Dance
```

`objective quest id | text | done C | after | optional`.

| Part | Means |
|---|---|
| `done C` | the objective is met when this holds. Without it, only a scene's `quest meet` meets it. |
| `after` | hidden, and not met, until the objective before it is met |
| `optional` | not needed for the quest to succeed |

#### on quest

```text
on quest find done | add trust 2 | note Quince will be pleased.
on quest find fail | add trust -1
```

`on quest id done|fail | action ...`. This is what follows the quest's
success or failure. The actions can be `grant`, `add`, `set`, `event`,
`note` and `craft`. A `grant` with nobody named goes to the player, and a
`craft` is done by the player. Because of this line, a character called
`quest` cannot have `on` lines for its goals (they would be read as
`on quest`); avoid that id.

### Crafting

#### recipe

```text
recipe disguise | A disguise | needs cloth 2, thread 1 | tools needle | makes disguise 1 | at study | takes 30 | known event.heard == 1 | then add trust 1
recipe pie | A pie | needs flour 1 | makes pie 1 | at pantry | takes 20
```

`recipe id | Label | parts...`. The parts can come in any order:

| Part | Means |
|---|---|
| `needs a 2, b 1` | things used up (an amount left out is 1) |
| `tools x, y` | things needed to hand, but kept |
| `makes z 1` | what the recipe makes |
| `at place` | the recipe can only be made there. Without it, it can be made anywhere. |
| `takes N` | minutes on the clock |
| `known C` | the recipe is known only while this holds. Without it, it is known from the start. |
| `then action` | what else follows: `grant`, `add`, `set`, `event` or `note`. You can give it several times. A `grant` with nobody named goes to whoever made the thing. |

A story with recipes needs a `player`. The player makes things on the
crafting screen (C). A character can make one as a goal step (`craft pie`).

### The map

#### map

```text
map Below Stairs | image vista | roam event.heard == 1
```

`map Title | image background | roam C`. `image` draws a faded painting under
the map. Without it, the map is drawn on parchment. While `roam` holds, the
player can open the map with M at any line or choice.

#### map_place

```text
map_place ballroom | The ballroom | 0.5 0.2 | scene ball | open p.key >= 1 | minutes 5 | note Locked: you need the brass key.
map_place pantry | The pantry | 0.3 0.7 | scene pantry_visit | show visited.pantry == 0 | minutes 10
```

`map_place place | Label | x y | parts...`. `x y` is where the place is drawn,
each from 0 to 1 across and down the map. The parts:

| Part | Means |
|---|---|
| `scene label` | where the story goes on when the player arrives (needed) |
| `show C` | the place is on the map only while this holds |
| `open C` | the player can go there only while this holds. Otherwise it is shown locked. |
| `minutes N` | how long the journey takes |
| `note text` | the hint shown while the place is locked |

#### map_path

```text
map_path pantry study
```

`map_path a b` draws a road between two places on the map.

### Exploring a place

#### spot

```text
spot pantry shelf | The shelf | 0.05 0.2 0.25 0.35 | look Jars of jam, and a reel of thread. | take thread 1
spot pantry door | The door to the hall | 0.85 0.1 0.14 0.8 | look The hall is beyond. | go leave_pantry
```

`spot place id | Label | x y w h | parts...`. A hotspot is a box on a place's
painting that the player can click. The box is given as left, top, width and
height, each from 0 to 1 of the frame. The label is shown under the
pointer. The parts:

| Part | Means |
|---|---|
| `look text` | said when the spot is clicked with nothing in hand |
| `take thing n` | put in the player's inventory on that click. The spot is then gone, and `spot.<place>.<id>` reads 1. |
| `show C` | the spot is there only while this holds |
| `go label` | on that click, the story goes on from that scene (for example, a door) |

#### use

```text
use pantry flour |  | when p.key == 0 | say You dig in the flour and find the brass key. | goto found_key | grant key 1
use pantry flour | key | say It is already found.
```

`use place spot | item | parts...`. This is what using an item on a spot
does. Leave the item field empty for a click with nothing in hand. The
parts:

| Part | Means |
|---|---|
| `when C` | the use applies only while this holds |
| `say text` | what is said |
| `goto label` | the scene the story goes on from |
| `consume` | the item is used up |
| an [action](#actions) | `grant`, `add`, `set`, `event`, `note` or `craft`. A `grant` with nobody named goes to the player. |

The first use that applies is the one done. With nothing in hand, a use
comes before the spot's `look`, `take` and `go`.

#### talk

```text
talk c | pantry | cook_chat | when trust >= 0
```

`talk who | place | scene | when C`. While exploring, the character can be
clicked while they are in that place and the condition holds. Leave the
place empty for wherever they are. Clicking the character goes on to the
scene.

### 3D, models and sound

#### render

```text
render 2d
render ballroom 3d
```

`render 2d|3d` sets how the whole story's places are shown, and
`render place 2d|3d` sets one place. Without a `render` line, every place
is a painting. 3D places need a build with `--features world3d`. Other
builds show the painting.

#### model

```text
model q | figure
model c | cook.glb | 1.2
```

`model who | figure`, or `model who | file.glb | scale`. This is how the
character looks in a 3D place. `figure` is a 3D figure made from their
look. A file name is a glTF model in the story's `world/models/` folder,
shown at that scale. Without a `model` line, the character is a cut-out of
their portrait. If the model file is missing, the cut-out is shown.

#### track

```text
track theme | Main theme | 120 | a slow waltz for strings
```

`track id | Title | seconds | prompt`. This declares a piece of music. The
game plays `audio/music_<id>.<ext>` from beside the story, in flac, mp3,
ogg or wav. The editor's Sound view uses the seconds and the prompt to
generate the track. A scene starts it with `music id`.

### Chapters

#### chapter

```text
chapter Act One | 120 80 | the first night
chapter Act Two | the ball
```

`chapter Name | x y | note`. The position on the graph and the note are
both optional. The second field is read as the position only if it is
exactly two numbers. A scene joins a chapter with `# @chapter Name` under
its label. If a scene names a chapter that has no `chapter` line, one is
made for it. Chapters organise the editor only, and the game ignores them.
The game's own "chapter", used to group saves and the decision log, is the
title of the last `card` shown.

## Actions

Goal steps, goal and quest outcomes, cheats, recipes and hotspot uses all
take actions from one list. Note that the word order differs from the
scene lines `give` and `grant`.

| Action | Does |
|---|---|
| `go pantry` | the character heads there (`go away`: out of sight) |
| `wait 30` | minutes on the clock (lines, in a story with no clock) |
| `time 60` | that many minutes pass (needs a clock) |
| `take key 1 from m` | takes it from someone |
| `give key 1 to p` | hands it to someone |
| `grant key 1`, `grant key 5 to p` | gains it from nowhere (a negative number takes it away) |
| `add trust 1`, `set trust 3` | changes a property |
| `event alarm on`, `event alarm off` | starts or ends an event (`event alarm` alone means on) |
| `note Some words.` | a note the player sees (for a goal: a rumour, unless the goal is hidden) |
| `craft pie` | makes a recipe |

Where each action can be used:

| Action | goal `step` | goal `on` | `cheat` | `on quest` | recipe `then` | `use` |
|---|---|---|---|---|---|---|
| go | yes | | | | | |
| wait | yes | | | | | |
| time | | | yes | | | |
| take | yes | yes | | | | |
| give | yes | yes | | | | |
| grant | yes | yes | yes (must say `to who`) | yes | yes | yes |
| add / set | yes | yes | yes | yes | yes | yes |
| event | yes | yes | yes | yes | yes | yes |
| note | yes | yes | yes | yes | yes | yes |
| craft | yes | yes | yes | yes | | yes |

When a `grant` names nobody, the thing goes to the goal's own character in
a goal, to the player in a quest outcome or a use, and to whoever made the
thing in a recipe. A `craft` outside a goal is done by the player, so it
needs a `player` line.

## Scene lines

### Starting a scene

#### *label

```text
*start
```

A label starts a scene. The name is an id, and every scene needs its own
name.

#### cutscene

```text
*bell
cutscene p.key >= 1 | priority 1
```

```text
*alarm_bell
cutscene event alarm | every | priority 2
```

`cutscene C | every|once | priority N`. This makes the scene a cutscene: it
plays by itself when its condition holds, wherever the story is, and then
the story comes back to where it was. The line must be the scene's first
line, although the `# @chapter` and `# @pos` markers can come before it.

- `once` is the default. With `every`, the cutscene plays again whenever its
  condition holds once at least one line has been shown since it last ended.
  Make the cutscene change what it tests (the checks warn, or refuse a
  cutscene that keeps its own condition true).
- If two cutscenes are due at once, the one with the higher `priority`
  plays first. The default priority is 0.
- A cutscene ends when its scene's lines run out (it does not fall through)
  or at a `return`. A `goto` leaves it for good.
- `seen.<scene>` counts how many times it has played.

### The stage

#### bg

```text
bg pantry
```

`bg place` shows that background. Arriving in a place clears the stage, and
whoever's schedule has them there appears.

#### music

```text
music theme
music off
```

`music track` plays a declared track on a loop until another one starts.
`music off` stops the music.

#### show

```text
show q worried center
show q smile left
```

`show who expression position`. The character must have a portrait. The
expressions are `neutral`, `smile`, `worried`, `angry`, `smug` and `shock`.
The positions are `left`, `center` and `right`.

#### hide

```text
hide left
hide all
```

`hide position` clears one position on the stage, and `hide all` clears all
of them. Someone sent off this way stays off until the story moves to
another place.

### Dialogue

```text
q: I have lost the brass key, and the ball is tonight.
n: Quince looks at you, hopeful.
```

`who: text`. The speaker is `n` (the narrator) or a character's id, with no
space before the colon. A speaker with no text (`q:`) is an error.

### Choices

#### choice and options

```text
choice
- Promise to look => promise
- [trust >= 1] Remind Quince of the favour => favour
- [@c == 1] Ask Cook what happened => promise
```

`choice` on its own line, followed by its options. Each option is
`- text => label`, or `- [C] text => label` to offer it only while the
condition holds. The line is split at its last `=>`. Comments can sit
between the options. A choice ends its scene.

### Flow

#### goto

```text
goto promise
```

The story goes on from that scene.

#### if

```text
if trust >= 3 goto favour
```

`if name op value goto label`. This jumps if the condition holds and
otherwise goes on to the next line. There is no `else`: the next line is
the else.

#### card

```text
card Chapter One | The night of the ball
```

`card Title | Subtitle` shows a title card. Saves and the decision log are
grouped under the last card's title.

#### end

```text
end Thanks | Quince has the key again.
```

`end Title | Text` is an ending.

### Properties

#### add and set

```text
add trust 1
set tries 0
```

`add property n` (n can be negative) and `set property n`. These change
declared properties only.

### Time and events

#### time

```text
time 09:30
```

The clock moves forward to that time of day. If that time has already
passed today, it moves to that time tomorrow.

#### pass

```text
pass 30
```

That many minutes pass.

#### event

```text
event heard
event alarm on
event alarm off
```

`event name` or `event name on` starts an event, and `event name off` ends
it. Conditions read the event as `event.name`.

### Moving things between characters

```text
give m q coin 2
give m q coin
copy c p secret
copy q p canvas 0
grant p coin 1
grant p coin -1
trade m p coin 3 for key 1
```

| Line | Does |
|---|---|
| `give from to thing [n]` | hands it over (an amount left out is 1). Nobody gives more of an item or information than they have (an attribute just shifts by the amount), and nobody is given information they already know. Information given away is forgotten by the giver. |
| `copy from to thing [n]` | duplicates it: both have it afterwards. An amount of 0 means all that they have. |
| `grant who thing n` | one character gains something from nowhere (or loses it, with a negative number) |
| `trade a b thing n for thing2 n2` | an exchange. It happens only if each character has what they offer. |

The game announces the changes, and the I key shows who has what.

### Quests, the map and exploring

#### quest start, done, fail and meet

```text
quest start ball
quest done ball
quest fail find
quest meet find get_key
```

`quest start id` takes up a quest. `quest done id` makes it succeed (and
takes it up first, if needed). `quest fail id` makes it fail.
`quest meet id objective` meets one of its objectives. These lines have no
`|`.

#### travel

```text
travel
```

The story stops for the player to pick an open place on the map, as a
choice does. If no place is open, the story goes straight on.

#### explore

```text
explore
explore pantry
```

The story stops while the player explores the place the story is in, or the
place named. It goes on when a spot's `go`, a use's `goto` or a `talk`
leads somewhere. If nothing there can lead on, the story goes straight on
past the line.

#### return

```text
return
```

Ends a cutscene here, and the story goes back to where it was.

### Staging

None of these lines holds up the story except `wait` and a `fade` with a
time. In a place shown in 3D, `camera`, `shake` and the walk animation do
nothing.

| Line | Does |
|---|---|
| `camera x y zoom \| seconds` | pans and zooms the painting to that point (0 to 1 across and down) at that zoom (1 is the whole picture). It takes that many seconds, or happens at once if you leave the seconds out. |
| `shake seconds \| strength` | shakes the picture for that long, by that many pixels each way |
| `letterbox on`, `letterbox off` | black bars slide in above and below, or slide out |
| `wait seconds` | a pause in real seconds, not story time |
| `fade black\|white\|in \| seconds` | fades to black or white, or back in |
| `walk who position \| seconds` | someone on stage crosses to another position |

```text
letterbox on
camera 0.5 0.3 1.5 | 2
shake 0.6 | 5
wait 1.5
fade black | 1
fade in | 1
walk q left | 1.5
letterbox off
```

## Index of line keywords

| Keyword | Where | Section |
|---|---|---|
| `#` | anywhere | [Comments](#comments-chapters-and-graph-positions) |
| `# @chapter`, `# @pos` | under a label | [Comments](#comments-chapters-and-graph-positions) |
| `*label` | scenes | [Starting a scene](#starting-a-scene) |
| `about` | header | [Quests](#quests) |
| `add` | scenes | [Properties](#properties) |
| `attribute` | header | [What characters have](#what-characters-have) |
| `bg` | scenes | [The stage](#the-stage) |
| `camera` | scenes | [Staging](#staging) |
| `card` | scenes | [Flow](#flow) |
| `chapter` | header | [Chapters](#chapters) |
| `character` | header | [The story and its cast](#the-story-and-its-cast) |
| `cheat` | header | [Cheat codes](#cheat-codes) |
| `choice`, `-` | scenes | [Choices](#choices) |
| `clock` | header | [The clock and schedules](#the-clock-and-schedules) |
| `copy` | scenes | [Moving things](#moving-things-between-characters) |
| `cutscene` | first line of a scene | [Starting a scene](#starting-a-scene) |
| `end` | scenes | [Flow](#flow) |
| `event` | scenes | [Time and events](#time-and-events) |
| `explore` | scenes | [Quests, the map and exploring](#quests-the-map-and-exploring) |
| `fade` | scenes | [Staging](#staging) |
| `give` | scenes | [Moving things](#moving-things-between-characters) |
| `goal` | header | [Characters' goals](#characters-goals) |
| `goto` | scenes | [Flow](#flow) |
| `grant` | scenes | [Moving things](#moving-things-between-characters) |
| `hide` | scenes | [The stage](#the-stage) |
| `holds` | header | [What characters have](#what-characters-have) |
| `if` | scenes | [Flow](#flow) |
| `info` | header | [What characters have](#what-characters-have) |
| `interrupt` | header | [The clock and schedules](#the-clock-and-schedules) |
| `item` | header | [What characters have](#what-characters-have) |
| `letterbox` | scenes | [Staging](#staging) |
| `map`, `map_place`, `map_path` | header | [The map](#the-map) |
| `model` | header | [3D, models and sound](#3d-models-and-sound) |
| `music` | scenes | [The stage](#the-stage) |
| `objective` | header | [Quests](#quests) |
| `on` | header | [Characters' goals](#characters-goals) |
| `on quest` | header | [Quests](#quests) |
| `pass` | scenes | [Time and events](#time-and-events) |
| `player` | header | [The story and its cast](#the-story-and-its-cast) |
| `quest id \| ...` | header | [Quests](#quests) |
| `quest start\|done\|fail\|meet` | scenes | [Quests, the map and exploring](#quests-the-map-and-exploring) |
| `recipe` | header | [Crafting](#crafting) |
| `render` | header | [3D, models and sound](#3d-models-and-sound) |
| `return` | scenes | [Quests, the map and exploring](#quests-the-map-and-exploring) |
| `schedule` | header | [The clock and schedules](#the-clock-and-schedules) |
| `set` | scenes | [Properties](#properties) |
| `shake` | scenes | [Staging](#staging) |
| `show` | scenes | [The stage](#the-stage) |
| `spot`, `use`, `talk` | header | [Exploring a place](#exploring-a-place) |
| `step` | header | [Characters' goals](#characters-goals) |
| `time` | scenes | [Time and events](#time-and-events) |
| `title` | header | [The story and its cast](#the-story-and-its-cast) |
| `track` | header | [3D, models and sound](#3d-models-and-sound) |
| `trade` | scenes | [Moving things](#moving-things-between-characters) |
| `travel` | scenes | [Quests, the map and exploring](#quests-the-map-and-exploring) |
| `var` | header | [The story and its cast](#the-story-and-its-cast) |
| `wait` | scenes | [Staging](#staging) |
| `walk` | scenes | [Staging](#staging) |
| `who: text` | scenes | [Dialogue](#dialogue) |
