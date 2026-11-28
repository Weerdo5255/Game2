//! The story: a structured document (`Doc`) that round-trips to the
//! line-based text format in assets/story.txt and to JSON for the visual
//! editor, the compiled `Script` the game runs, and the `Vm` that walks it.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Speaker id for narration; always available, never declared.
pub const NARRATOR: &str = "n";
pub const SLOTS: [&str; 3] = ["left", "center", "right"];
pub const OPS: [&str; 6] = ["==", "!=", ">=", "<=", ">", "<"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cond {
    pub var: String,
    pub op: String,
    pub val: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opt {
    #[serde(default)]
    pub cond: Option<Cond>,
    pub text: String,
    pub target: String,
}

/// A character: who can speak, how their name is shown, and how they look.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CharDef {
    pub id: String,
    pub name: String,
    /// Name-tag colour, "#rrggbb".
    #[serde(default)]
    pub color: String,
    /// Which built-in portrait to paint ("" = never shown on screen).
    #[serde(default)]
    pub sprite: String,
    /// Overrides for that portrait: colours and proportions.
    #[serde(default)]
    pub look: BTreeMap<String, String>,
    /// Where they are through the day, by the story's clock.
    #[serde(default)]
    pub schedule: Vec<Stop>,
    /// What takes them away from that, first match first.
    #[serde(default)]
    pub interrupts: Vec<Interrupt>,
    /// How they appear in a 3D place: "" (a cut-out of their portrait),
    /// "figure" (a 3D figure made from their look) or the file name of a
    /// glTF model in the story's `world/models` folder.
    #[serde(default)]
    pub model: String,
    /// How much larger or smaller than made a model file is shown (0 or 1: as made).
    #[serde(default)]
    pub model_scale: f32,
    /// What they start the story with, where that differs from a thing's
    /// own starting amount: attributes, items carried, things known.
    #[serde(default)]
    pub holds: BTreeMap<String, i32>,
    /// What they set out to do on their own, worked on as the story's time passes.
    #[serde(default)]
    pub goals: Vec<Goal>,
}

/// The kinds of thing a character can have.
pub const KINDS: [&str; 3] = ["attribute", "item", "info"];

/// Something every character has some amount of: an attribute (a number
/// about them: rank, nerve), an item (how many they carry) or a piece of
/// information (they know it or they do not). Scenes move these between
/// characters, and conditions ask after them as `who.thing`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThingDef {
    pub id: String,
    /// "attribute", "item" or "info".
    pub kind: String,
    #[serde(default)]
    pub label: String,
    /// What everyone starts with unless their own `holds` says otherwise.
    #[serde(default)]
    pub initial: i32,
    /// Never shown to the player: not announced, not in the ledger.
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub note: String,
}

impl ThingDef {
    /// Keep an amount within what this kind of thing can be: known or not
    /// for information, none or more for items, any number for attributes.
    pub fn fit(&self, n: i32) -> i32 {
        match self.kind.as_str() {
            "info" => n.clamp(0, 1),
            "item" => n.max(0),
            _ => n,
        }
    }
}

/// A place a character is not at: off stage altogether.
pub const AWAY: &str = "away";

/// One entry of a character's day: from this time they are at this place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    /// Minutes after midnight.
    pub at: i32,
    /// A place (background), or "away".
    pub place: String,
    /// What they are doing there (for the writer; not shown in the game).
    #[serde(default)]
    pub note: String,
}

/// Something that overrides a character's schedule for as long as it holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Interrupt {
    pub when: Cond,
    pub place: String,
    #[serde(default)]
    pub note: String,
}

/// Something a character sets out to do on their own: an objective with
/// the steps they take towards it, what counts as success or failure, and
/// what follows either. The story's time works them through it (see `Vm`),
/// and conditions anywhere read how it went as `goal.<who>.<id>`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    /// Unique among this character's goals.
    pub id: String,
    /// Shown to the player in the journal.
    #[serde(default)]
    pub label: String,
    /// Never shown to the player (it is pursued all the same).
    #[serde(default)]
    pub hidden: bool,
    /// When they take it up; none: from the start.
    #[serde(default)]
    pub when: Option<Cond>,
    /// All of these must hold for success; none: success once the steps are carried out.
    #[serde(default)]
    pub done: Vec<Cond>,
    /// They give up when this holds.
    #[serde(default)]
    pub fail: Option<Cond>,
    /// A deadline, minutes after midnight: failed if not done by then (needs a clock).
    #[serde(default)]
    pub by: Option<i32>,
    /// What they do, in order.
    #[serde(default)]
    pub steps: Vec<Action>,
    #[serde(default)]
    pub on_done: Vec<Action>,
    #[serde(default)]
    pub on_fail: Vec<Action>,
}

/// One thing done by a character working on a goal, by a goal's outcome,
/// or by a cheat code. Which fields count depends on `act` (see `ACTIONS`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Action {
    #[serde(rename = "do")]
    pub act: String,
    #[serde(default)]
    pub place: String,
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub thing: String,
    #[serde(default)]
    pub var: String,
    #[serde(default)]
    pub n: i32,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub on: bool,
}

/// What an action can be: go (place), wait (n), take (thing n from who),
/// give (thing n to who), grant (thing n, to who if set), add / set (var n),
/// event (var on), note (text) and time (n minutes; cheat codes only).
pub const ACTIONS: [&str; 10] = ["go", "wait", "take", "give", "grant", "add", "set", "event", "note", "time"];
/// What a goal's steps can do.
pub const STEP_ACTIONS: [&str; 9] = ["go", "wait", "take", "give", "grant", "add", "set", "event", "note"];
/// What can follow a goal's success or failure: done at once (a take or give that cannot be is skipped).
pub const OUTCOME_ACTIONS: [&str; 7] = ["take", "give", "grant", "add", "set", "event", "note"];
/// What a cheat code can do.
pub const CHEAT_ACTIONS: [&str; 6] = ["grant", "add", "set", "event", "note", "time"];

impl Action {
    /// Clear the fields this kind of action does not use, so what the
    /// editor left behind from another kind does not stop it being saved.
    fn tidy(&mut self) {
        let keep = Action { act: self.act.trim().to_string(), ..Action::default() };
        let old = std::mem::replace(self, keep);
        let id = |s: &str| s.trim().to_string();
        match self.act.as_str() {
            "go" => self.place = id(&old.place),
            "wait" | "time" => self.n = old.n,
            "take" | "give" | "grant" => {
                self.thing = id(&old.thing);
                self.n = old.n;
                self.who = id(&old.who);
            }
            "add" | "set" => {
                self.var = id(&old.var);
                self.n = old.n;
            }
            "event" => {
                self.var = id(&old.var);
                self.on = old.on;
            }
            // (one line, and the lists of actions are separated by '|')
            "note" => self.text = one_line(&old.text).replace('|', "/"),
            // something unknown is left as it is, for the checks to point out
            _ => *self = Action { act: self.act.clone(), ..old },
        }
    }
}

/// A code the player can type in the game's console, and what it does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CheatDef {
    /// What the player types (any case; spaces do not matter).
    pub code: String,
    /// What the game says it did.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub effects: Vec<Action>,
}

/// A cheat code as it is compared: capitals, no spaces.
pub fn cheat_key(code: &str) -> String {
    code.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase()
}

/// The story's clock: when the day starts, and how long a line of dialogue takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClockDef {
    /// Minutes after midnight.
    pub start: i32,
    /// Minutes that pass with each line spoken (0: time moves only when the story says so).
    #[serde(default)]
    pub per_line: i32,
}

pub const DAY: i32 = 24 * 60;

/// "07:30" or "7:30" as minutes after midnight.
pub fn parse_time(text: &str) -> Option<i32> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m): (i32, i32) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m) && m.to_string().len() <= 2).then_some(h * 60 + m)
}

pub fn time_text(minutes: i32) -> String {
    let m = minutes.rem_euclid(DAY);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Names that conditions can test besides the story's properties:
/// `clock` (minutes after midnight), `day` (1, 2, ...), `event.<name>`
/// (1 while that event is on), `@<who>` (1 while that character is in the
/// place the story is in), `@<who>.<place>`, `<who>.<thing>` (how much
/// of an attribute, item or piece of information that character has) and
/// `goal.<who>.<id>` (how a character's goal went: 0 not yet, 1 done, -1 failed).
pub fn special_var(name: &str) -> Option<(&str, &str)> {
    if name == "clock" || name == "day" {
        return Some((name, ""));
    }
    // (`goal.key` is what a character called "goal" holds: a goal's name has two parts after it)
    if let Some((who, id)) = name.strip_prefix("goal.").and_then(|rest| rest.split_once('.')) {
        return (valid_id(who) && valid_id(id)).then_some(("goal", who));
    }
    if let Some(event) = name.strip_prefix("event.") {
        return valid_id(event).then_some(("event", event));
    }
    if let Some(who) = name.strip_prefix('@') {
        let (who, place) = who.split_once('.').unwrap_or((who, ""));
        return (valid_id(who) && (place.is_empty() || valid_id(place))).then_some(("@", who));
    }
    // `q.key`: how much of a thing a character has
    let (who, thing) = name.split_once('.')?;
    (valid_id(who) && valid_id(thing)).then_some(("has", who))
}

/// A story property (variable): something choices change and conditions test.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VarDef {
    pub id: String,
    /// Shown to the player when it changes, and on its meter.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub initial: i32,
    /// Size of the HUD meter; 0 for none.
    #[serde(default)]
    pub meter: i32,
    /// Whether a rise is good news for the player.
    #[serde(default = "yes")]
    pub good: bool,
    /// The character this property belongs to, if any.
    #[serde(default)]
    pub character: String,
    /// Hidden properties change silently.
    #[serde(default)]
    pub hidden: bool,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Item {
    Say { who: String, text: String },
    Bg { name: String },
    /// Start a music track (it loops until another starts); "" for silence.
    Music { track: String },
    /// Set the clock to this time of day (the next day, if that time has passed).
    Time { at: i32 },
    /// Let this many minutes pass.
    Pass { minutes: i32 },
    /// Start an event (or end it): characters' interrupts and conditions can depend on it.
    Event { name: String, on: bool },
    /// Hand over: `from` loses what `to` gains (no more than `from` has, for items and information).
    Give { from: String, to: String, thing: String, n: i32 },
    /// Duplicate: `to` gains it and `from` keeps it (telling a secret, copying a key, teaching a skill).
    Copy { from: String, to: String, thing: String, n: i32 },
    /// Change what one character has by `n` (found, lost, earned, spent).
    Grant { who: String, thing: String, n: i32 },
    /// An exchange that happens only if both sides have what they offer.
    Trade { a: String, b: String, thing: String, n: i32, thing2: String, n2: i32 },
    Show { who: String, expr: String, slot: String },
    /// `slot` is left, center, right or all.
    Hide { slot: String },
    Add { var: String, n: i32 },
    Set { var: String, n: i32 },
    If { var: String, op: String, val: i32, target: String },
    Goto { target: String },
    Card { title: String, sub: String },
    End { title: String, text: String },
    Choice { options: Vec<Opt> },
    Comment { text: String },
}

/// A piece of background music: generated from `prompt` through ComfyUI by
/// the editor, and started in a scene with a `music` line.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackDef {
    pub id: String,
    #[serde(default)]
    pub title: String,
    /// Length to generate, in seconds.
    #[serde(default)]
    pub seconds: i32,
    /// What it should sound like.
    #[serde(default)]
    pub prompt: String,
}

/// A chapter: a named group of scenes that the editor shows as one panel
/// on the main graph and opens as a graph of its own. Chapters are for
/// organising a large story; the game itself does not look at them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChapterDef {
    pub name: String,
    /// Position of the chapter's panel on the main graph.
    #[serde(default)]
    pub pos: Option<(f32, f32)>,
    #[serde(default)]
    pub note: String,
}

/// A labelled run of the story. Flow falls through to the next scene in
/// the document unless the scene ends in a jump, a choice or an ending.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub label: String,
    /// The chapter this scene belongs to ("" for the main graph).
    #[serde(default)]
    pub chapter: String,
    /// Position on the editor's canvas (the chapter's own, if it is in one).
    #[serde(default)]
    pub pos: Option<(f32, f32)>,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    /// Shown on the game's title screen and in the editor's story list.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub header: Vec<String>,
    #[serde(default)]
    pub characters: Vec<CharDef>,
    #[serde(default)]
    pub vars: Vec<VarDef>,
    #[serde(default)]
    pub tracks: Vec<TrackDef>,
    /// Attributes, items and information that characters have.
    #[serde(default)]
    pub things: Vec<ThingDef>,
    /// The story's clock, if it keeps time (schedules need one).
    #[serde(default)]
    pub clock: Option<ClockDef>,
    /// How the story's places are shown unless a place says otherwise:
    /// "3d" (a world to walk through) or "" / "2d" (paintings).
    #[serde(default)]
    pub render: String,
    /// Places that differ from the story's choice: background name -> "2d" or "3d".
    #[serde(default)]
    pub locales: BTreeMap<String, String>,
    #[serde(default)]
    pub chapters: Vec<ChapterDef>,
    /// Codes the player can type in the game's console.
    #[serde(default)]
    pub cheats: Vec<CheatDef>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
}

/// Something wrong with a story, located for the editor.
#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    /// "error" stops the game from running; "warning" does not.
    pub level: &'static str,
    pub scene: String,
    pub item: Option<usize>,
    pub msg: String,
}

pub fn parse_color(s: &str) -> Option<u32> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().map(|v| 0xFF00_0000 | v)
}

pub fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Story text is one line per element: fold any line breaks into spaces.
fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ").trim().to_string()
}

/// The same for comments, which may be indented.
fn comment_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ").trim_end().to_string()
}

fn parse_cond(toks: &[&str]) -> Result<Cond, String> {
    if toks.len() != 3 || !OPS.contains(&toks[1]) {
        return Err(format!("bad condition '{}'", toks.join(" ")));
    }
    // a time of day may be written as one (clock >= 13:30)
    let val = parse_time(toks[2]).filter(|_| toks[2].contains(':')).map_or_else(|| toks[2].parse().map_err(|_| format!("bad number '{}'", toks[2])), Ok)?;
    Ok(Cond { var: toks[0].into(), op: toks[1].into(), val })
}

/// A condition as the story file writes it.
fn cond_text(c: &Cond) -> String {
    format!("{} {} {}", c.var, c.op, c.val)
}

/// A condition written in a goal: `heat >= 1`, or `event alarm` for an event that is on.
fn parse_goal_cond(text: &str) -> Result<Cond, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    match words.as_slice() {
        ["event", name] => Ok(Cond { var: format!("event.{}", name), op: "==".into(), val: 1 }),
        _ => parse_cond(&words),
    }
}

/// One action of a goal's steps, its outcome or a cheat code:
/// `go pantry`, `wait 30`, `take key 1 from m`, `give key 1 to p`,
/// `grant key 1` (or `... to p`), `add trust 1`, `set trust 3`,
/// `event alarm on` / `off`, `note Some words.`, `time 30`.
fn parse_action(text: &str) -> Result<Action, String> {
    let text = text.trim();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let number = |s: &str| s.parse::<i32>().map_err(|_| format!("bad number '{}'", s));
    let mut a = Action { act: toks.first().copied().unwrap_or("").to_string(), ..Action::default() };
    match toks.as_slice() {
        ["go", place] => a.place = place.to_string(),
        ["wait" | "time", n] => a.n = number(n)?,
        ["take", thing, n, "from", who] | ["give", thing, n, "to", who] | ["grant", thing, n, "to", who] => {
            a.thing = thing.to_string();
            a.n = number(n)?;
            a.who = who.to_string();
        }
        ["grant", thing, n] => {
            a.thing = thing.to_string();
            a.n = number(n)?;
        }
        ["add" | "set", var, n] => {
            a.var = var.to_string();
            a.n = number(n)?;
        }
        ["event", name] | ["event", name, "on"] => {
            a.var = name.to_string();
            a.on = true;
        }
        ["event", name, "off"] => a.var = name.to_string(),
        ["note", _, ..] => a.text = text["note".len()..].trim().to_string(),
        [] => return Err("an action is missing".into()),
        _ => return Err(format!("cannot understand the action '{}' (go, wait, take, give, grant, add, set, event, note, time)", text)),
    }
    Ok(a)
}

/// An action as the story file writes it (the reverse of `parse_action`).
fn action_text(a: &Action) -> String {
    match a.act.as_str() {
        "go" => format!("go {}", a.place),
        "wait" | "time" => format!("{} {}", a.act, a.n),
        "take" => format!("take {} {} from {}", a.thing, a.n, a.who),
        "give" => format!("give {} {} to {}", a.thing, a.n, a.who),
        "grant" if a.who.is_empty() => format!("grant {} {}", a.thing, a.n),
        "grant" => format!("grant {} {} to {}", a.thing, a.n, a.who),
        "add" | "set" => format!("{} {} {}", a.act, a.var, a.n),
        "event" => format!("event {} {}", a.var, if a.on { "on" } else { "off" }),
        "note" => format!("note {}", a.text),
        // (written as it is, so that reading it back reports it)
        other => other.to_string(),
    }
}

fn split_pair(rest: &str) -> (String, String) {
    match rest.split_once('|') {
        Some((a, b)) => (a.trim().into(), b.trim().into()),
        None => (rest.trim().into(), String::new()),
    }
}

enum Line {
    Title(String, String),
    Character(CharDef),
    Var(VarDef),
    Track(TrackDef),
    Clock(ClockDef),
    Thing(ThingDef),
    Holds(String, Vec<(String, i32)>),
    Model(String, String, f32),
    Schedule(String, Vec<Stop>),
    Interrupt(String, Interrupt),
    /// `goal who id | label | parts`
    Goal(String, Goal),
    /// `step who id | action`
    Step(String, String, Action),
    /// `on who id done|fail | actions`: (who, id, succeeded?, actions)
    On(String, String, bool, Vec<Action>),
    Cheat(CheatDef),
    /// `render 3d` for the whole story, `render <place> 3d` for one place.
    Render(Option<String>, String),
    Chapter(ChapterDef),
    InChapter(String),
    Label(String),
    Pos(f32, f32),
    Option(Opt),
    Item(Item),
}

fn parse_line(line: &str) -> Result<Line, String> {
    if let Some(text) = line.strip_prefix('#') {
        let text = text.strip_prefix(' ').unwrap_or(text);
        if let Some(rest) = text.strip_prefix("@pos ") {
            let nums: Vec<f32> = rest.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            if nums.len() == 2 {
                return Ok(Line::Pos(nums[0], nums[1]));
            }
        }
        if let Some(name) = text.strip_prefix("@chapter ") {
            return Ok(Line::InChapter(name.trim().to_string()));
        }
        return Ok(Line::Item(Item::Comment { text: text.to_string() }));
    }
    if let Some(name) = line.strip_prefix('*') {
        return Ok(Line::Label(name.trim().to_string()));
    }
    if let Some(opt) = line.strip_prefix("- ") {
        let (mut text, target) = opt
            .rsplit_once("=>")
            .map(|(a, b)| (a.trim(), b.trim().to_string()))
            .ok_or("choice option needs '=> label'")?;
        let mut cond = None;
        if let Some(rest) = text.strip_prefix('[') {
            let (c, t) = rest.split_once(']').ok_or("missing ']'")?;
            cond = Some(parse_cond(&c.split_whitespace().collect::<Vec<_>>())?);
            text = t.trim();
        }
        return Ok(Line::Option(Opt { cond, text: text.into(), target }));
    }
    let toks: Vec<&str> = line.split_whitespace().collect();
    let rest = line[toks[0].len()..].trim();
    let number = |s: &str| s.parse::<i32>().map_err(|_| format!("bad number '{}'", s));
    let item = match toks[0] {
        "title" => {
            let (title, subtitle) = split_pair(rest);
            return Ok(Line::Title(title, subtitle));
        }
        "character" => {
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            if parts.len() < 2 {
                return Err("character needs: id | name | #colour | portrait | look".into());
            }
            let mut look = BTreeMap::new();
            for kv in parts.get(4).unwrap_or(&"").split_whitespace() {
                let (k, v) = kv.split_once('=').ok_or(format!("bad look setting '{}'", kv))?;
                look.insert(k.to_string(), v.to_string());
            }
            return Ok(Line::Character(CharDef {
                id: parts[0].into(),
                name: parts[1].into(),
                color: parts.get(2).unwrap_or(&"").to_string(),
                sprite: parts.get(3).map(|s| if *s == "-" { "" } else { s }).unwrap_or("").to_string(),
                look,
                ..Default::default()
            }));
        }
        "var" => {
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let mut v = VarDef { id: parts[0].into(), good: true, ..VarDef::default() };
            v.label = parts.get(1).unwrap_or(&"").to_string();
            if let Some(n) = parts.get(2).filter(|s| !s.is_empty()) {
                v.initial = number(n)?;
            }
            for flag in parts.get(3).unwrap_or(&"").split_whitespace() {
                match flag.split_once('=') {
                    Some(("meter", n)) => v.meter = number(n)?,
                    Some(("character", c)) => v.character = c.to_string(),
                    None if flag == "good" => v.good = true,
                    None if flag == "bad" => v.good = false,
                    None if flag == "hidden" => v.hidden = true,
                    _ => return Err(format!("unknown property flag '{}'", flag)),
                }
            }
            return Ok(Line::Var(v));
        }
        "chapter" => {
            // chapter Name | x y | note - written by hand, the position is often left out
            let parts: Vec<&str> = rest.splitn(3, '|').map(str::trim).collect();
            let second = parts.get(1).copied().unwrap_or("");
            let words: Vec<&str> = second.split_whitespace().collect();
            let xy: Vec<f32> = words.iter().filter_map(|v| v.parse().ok()).collect();
            let is_pos = words.len() == 2 && xy.len() == 2;
            let note = match (is_pos || second.is_empty(), parts.get(2)) {
                (true, third) => third.unwrap_or(&"").to_string(),
                (false, None) => second.to_string(),
                (false, Some(third)) => format!("{} | {}", second, third),
            };
            return Ok(Line::Chapter(ChapterDef { name: parts[0].to_string(), pos: if is_pos { Some((xy[0], xy[1])) } else { None }, note }));
        }
        "clock" => {
            // clock 07:00 | 2      the day starts at seven; each line spoken takes two minutes
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let start = parse_time(parts[0]).ok_or(format!("clock needs a time such as 07:00, not '{}'", parts[0]))?;
            let per_line = parts.get(1).filter(|s| !s.is_empty()).map(|s| number(s)).transpose()?.unwrap_or(0);
            return Ok(Line::Clock(ClockDef { start, per_line }));
        }
        "attribute" | "item" | "info" => {
            // item key | Brass key | 0 | hidden | opens the study     (id | label | everyone starts with | flags | note)
            let parts: Vec<&str> = rest.splitn(5, '|').map(str::trim).collect();
            let initial = parts.get(2).filter(|s| !s.is_empty()).map(|s| number(s)).transpose()?.unwrap_or(0);
            let flags = parts.get(3).copied().unwrap_or("");
            if !flags.is_empty() && flags != "hidden" {
                return Err(format!("the only flag a thing takes is 'hidden', not '{}'", flags));
            }
            return Ok(Line::Thing(ThingDef {
                id: parts[0].to_string(),
                kind: toks[0].to_string(),
                label: parts.get(1).unwrap_or(&"").to_string(),
                initial,
                hidden: flags == "hidden",
                note: parts.get(4).unwrap_or(&"").to_string(),
            }));
        }
        "model" => {
            // model p | figure            a 3D figure made from the character's look
            // model p | peregrine.glb | 1.2      a model file, shown at 1.2 times its size
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            if parts.len() < 2 || parts[1].is_empty() {
                return Err("model needs: who | figure, or who | file.glb | scale".into());
            }
            let scale = parts.get(2).filter(|s| !s.is_empty()).map(|s| s.parse::<f32>().map_err(|_| format!("bad scale '{}'", s))).transpose()?.unwrap_or(0.0);
            return Ok(Line::Model(parts[0].to_string(), parts[1].to_string(), scale));
        }
        "holds" => {
            // holds q | gold 5 | key | canvas        what a character starts with (an amount of 1 if none is given)
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let mut held = Vec::new();
            for part in parts.iter().skip(1).filter(|p| !p.is_empty()) {
                let words: Vec<&str> = part.split_whitespace().collect();
                match words.as_slice() {
                    [thing] => held.push((thing.to_string(), 1)),
                    [thing, n] => held.push((thing.to_string(), number(n)?)),
                    _ => return Err(format!("'{}' should be a thing and an amount (key 2)", part)),
                }
            }
            return Ok(Line::Holds(parts[0].to_string(), held));
        }
        "schedule" => {
            // schedule p | 07:00 axis breakfast | 12:30 vista | 22:00 away
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let mut stops = Vec::new();
            for part in parts.iter().skip(1).filter(|p| !p.is_empty()) {
                // time, place, then whatever note follows (however the columns are spaced)
                let (time, after) = part.split_once(char::is_whitespace).unwrap_or((part, ""));
                let (place, note) = after.trim_start().split_once(char::is_whitespace).unwrap_or((after.trim_start(), ""));
                let at = parse_time(time).ok_or(format!("a schedule entry starts with a time such as 07:00, not '{}'", time))?;
                if place.is_empty() {
                    return Err(format!("the schedule entry at {} needs a place", time));
                }
                stops.push(Stop { at, place: place.to_string(), note: note.trim().to_string() });
            }
            return Ok(Line::Schedule(parts[0].to_string(), stops));
        }
        "interrupt" => {
            // interrupt p | event alarm | dock | runs to look        (or any condition: heat >= 3)
            let parts: Vec<&str> = rest.splitn(4, '|').map(str::trim).collect();
            if parts.len() < 3 {
                return Err("interrupt needs: who | when | place | note".into());
            }
            let words: Vec<&str> = parts[1].split_whitespace().collect();
            let when = match words.as_slice() {
                ["event", name] => Cond { var: format!("event.{}", name), op: "==".into(), val: 1 },
                _ => parse_cond(&words)?,
            };
            return Ok(Line::Interrupt(parts[0].to_string(), Interrupt { when, place: parts[2].to_string(), note: parts.get(3).unwrap_or(&"").to_string() }));
        }
        "goal" => {
            // goal q find_key | Find the missing key | when heat >= 1 | done q.key >= 1 | fail event.dawn == 1 | by 18:00 | hidden
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let [who, id] = parts[0].split_whitespace().collect::<Vec<_>>()[..] else {
                return Err("goal needs: who id | label | when ... | done ... | fail ... | by HH:MM | hidden".into());
            };
            let mut g = Goal { id: id.to_string(), label: parts.get(1).unwrap_or(&"").to_string(), ..Goal::default() };
            for part in parts.iter().skip(2).filter(|p| !p.is_empty()) {
                let (key, value) = part.split_once(char::is_whitespace).map_or((*part, ""), |(k, v)| (k, v.trim()));
                // (only done may come more than once: a second when, fail or by would quietly replace the first)
                let once = |had: bool| if had { Err(format!("a goal has one '{}' part (only done may be given several times)", key)) } else { Ok(()) };
                match key {
                    "when" => {
                        once(g.when.is_some())?;
                        g.when = Some(parse_goal_cond(value)?)
                    }
                    "done" => g.done.push(parse_goal_cond(value)?),
                    "fail" => {
                        once(g.fail.is_some())?;
                        g.fail = Some(parse_goal_cond(value)?)
                    }
                    "by" => {
                        once(g.by.is_some())?;
                        g.by = Some(parse_time(value).ok_or(format!("a deadline is a time such as 18:00, not '{}'", value))?)
                    }
                    "hidden" if value.is_empty() => g.hidden = true,
                    _ => return Err(format!("a goal's '{}' should start with when, done, fail, by or hidden", part)),
                }
            }
            return Ok(Line::Goal(who.to_string(), g));
        }
        "step" | "on" => {
            // step q find_key | take key 1 from m          on q find_key done | add trust 1 | event key_found on
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let head: Vec<&str> = parts[0].split_whitespace().collect();
            return match (toks[0], head.as_slice()) {
                ("step", [who, id]) if parts.len() == 2 => Ok(Line::Step(who.to_string(), id.to_string(), parse_action(parts[1])?)),
                ("on", [who, id, outcome @ ("done" | "fail")]) => {
                    let actions = parts[1..].iter().filter(|p| !p.is_empty()).map(|p| parse_action(p)).collect::<Result<Vec<_>, _>>()?;
                    Ok(Line::On(who.to_string(), id.to_string(), *outcome == "done", actions))
                }
                ("step", _) => Err("step needs: who goal | one action".into()),
                _ => Err("on needs: who goal done (or fail) | actions".into()),
            };
        }
        "cheat" => {
            // cheat ROSEBUD | All the keys | grant key 5 to p | add favor 3
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            if parts[0].is_empty() {
                return Err("cheat needs: code | what it says | effects".into());
            }
            let effects = parts.iter().skip(2).filter(|p| !p.is_empty()).map(|p| parse_action(p)).collect::<Result<Vec<_>, _>>()?;
            return Ok(Line::Cheat(CheatDef { code: parts[0].to_string(), label: parts.get(1).unwrap_or(&"").to_string(), effects }));
        }
        "render" => {
            // render 2d|3d            - the whole story
            // render <place> 2d|3d    - one place
            let (place, mode) = match toks.as_slice() {
                [_, mode] => (None, *mode),
                [_, place, mode] => (Some(place.to_string()), *mode),
                _ => return Err("render needs: 2d or 3d, optionally after a place (render ballroom 3d)".into()),
            };
            if mode != "2d" && mode != "3d" {
                return Err(format!("render is 2d or 3d, not '{}'", mode));
            }
            return Ok(Line::Render(place, mode.to_string()));
        }
        "track" => {
            // track id | Title | seconds | prompt
            let parts: Vec<&str> = rest.splitn(4, '|').map(str::trim).collect();
            let seconds = parts.get(2).filter(|s| !s.is_empty()).map(|s| number(s)).transpose()?.unwrap_or(0);
            return Ok(Line::Track(TrackDef {
                id: parts[0].to_string(),
                title: parts.get(1).unwrap_or(&"").to_string(),
                seconds,
                prompt: parts.get(3).unwrap_or(&"").to_string(),
            }));
        }
        "time" if toks.len() == 2 => Item::Time { at: parse_time(toks[1]).ok_or(format!("time needs a time of day such as 09:30, not '{}'", toks[1]))? },
        "pass" if toks.len() == 2 => Item::Pass { minutes: number(toks[1])? },
        "event" if toks.len() == 2 || (toks.len() == 3 && (toks[2] == "on" || toks[2] == "off")) => Item::Event { name: toks[1].into(), on: toks.get(2) != Some(&"off") },
        "give" | "copy" if toks.len() == 4 || toks.len() == 5 => {
            // give q m key 2      copy q m canvas      (an amount of 1 if none is given; 0 for copy means "all that they have")
            let n = toks.get(4).map(|n| number(n)).transpose()?.unwrap_or(1);
            let (from, to, thing) = (toks[1].to_string(), toks[2].to_string(), toks[3].to_string());
            if toks[0] == "give" {
                Item::Give { from, to, thing, n }
            } else {
                Item::Copy { from, to, thing, n }
            }
        }
        "grant" if toks.len() == 4 => Item::Grant { who: toks[1].into(), thing: toks[2].into(), n: number(toks[3])? },
        "trade" if toks.len() == 8 && toks[5] == "for" => {
            // trade m q gold 3 for key 1
            Item::Trade { a: toks[1].into(), b: toks[2].into(), thing: toks[3].into(), n: number(toks[4])?, thing2: toks[6].into(), n2: number(toks[7])? }
        }
        "music" if toks.len() == 2 => Item::Music { track: if toks[1] == "off" { String::new() } else { toks[1].into() } },
        "bg" if toks.len() == 2 => Item::Bg { name: toks[1].into() },
        "show" if toks.len() == 4 => Item::Show { who: toks[1].into(), expr: toks[2].into(), slot: toks[3].into() },
        "hide" if toks.len() == 2 => Item::Hide { slot: toks[1].into() },
        "add" if toks.len() == 3 => Item::Add { var: toks[1].into(), n: number(toks[2])? },
        "set" if toks.len() == 3 => Item::Set { var: toks[1].into(), n: number(toks[2])? },
        "if" if toks.len() == 6 && toks[4] == "goto" => {
            let c = parse_cond(&toks[1..4])?;
            Item::If { var: c.var, op: c.op, val: c.val, target: toks[5].into() }
        }
        "goto" if toks.len() == 2 => Item::Goto { target: toks[1].into() },
        "choice" if toks.len() == 1 => Item::Choice { options: Vec::new() },
        "card" => {
            let (title, sub) = split_pair(rest);
            Item::Card { title, sub }
        }
        "end" => {
            let (title, text) = split_pair(rest);
            Item::End { title, text }
        }
        _ => match line.split_once(": ") {
            Some((who, text)) if !who.contains(' ') => Item::Say { who: who.into(), text: text.trim().into() },
            // a line of dialogue not yet written: "who:" and nothing else
            None if toks.len() == 1 && line.ends_with(':') && line.len() > 1 => Item::Say { who: line[..line.len() - 1].into(), text: String::new() },
            _ => return Err(format!("cannot parse '{}'", line)),
        },
    };
    Ok(Line::Item(item))
}

impl Doc {
    /// Parse story text. Lines that cannot be understood are kept as
    /// comments (so nothing is lost) and reported in the error list.
    pub fn parse(src: &str) -> (Doc, Vec<String>) {
        let mut doc = Doc::default();
        let mut errors = Vec::new();
        for (n, raw) in src.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let parsed = parse_line(line).unwrap_or_else(|e| {
                errors.push(format!("story line {}: {}", n + 1, e));
                Line::Item(Item::Comment { text: format!("UNPARSED: {}", line) })
            });
            // a day for someone the file has not introduced yet cannot be filed: kept as a note, like any line not understood
            let orphan = match &parsed {
                Line::Schedule(who, _) | Line::Interrupt(who, _) if !doc.characters.iter().any(|c| c.id == *who) => Some(format!("'{}', who is not a character", who)),
                Line::Holds(who, _) | Line::Model(who, _, _) | Line::Goal(who, _) if !doc.characters.iter().any(|c| c.id == *who) => Some(format!("'{}', who is not a character", who)),
                // a step belongs to a goal declared above it
                Line::Step(who, id, _) | Line::On(who, id, _, _) if !doc.characters.iter().any(|c| c.id == *who && c.goals.iter().any(|g| g.id == *id)) => Some(format!("goal '{}' of '{}', which is not", id, who)),
                _ => None,
            };
            let parsed = match orphan {
                Some(who) => {
                    errors.push(format!("story line {}: this is for {} declared above it", n + 1, who));
                    Line::Item(Item::Comment { text: format!("UNPARSED: {}", line) })
                }
                None => parsed,
            };
            match parsed {
                Line::Title(title, subtitle) => {
                    doc.title = title;
                    doc.subtitle = subtitle;
                }
                Line::Character(c) => doc.characters.push(c),
                Line::Var(v) => doc.vars.push(v),
                Line::Track(t) => doc.tracks.push(t),
                Line::Clock(c) => doc.clock = Some(c),
                Line::Thing(t) => doc.things.push(t),
                Line::Model(who, model, scale) => {
                    if let Some(c) = doc.characters.iter_mut().find(|c| c.id == who) {
                        c.model = model;
                        c.model_scale = scale;
                    }
                }
                Line::Holds(who, held) => {
                    if let Some(c) = doc.characters.iter_mut().find(|c| c.id == who) {
                        c.holds.extend(held);
                    }
                }
                // these belong to a character declared above them
                Line::Schedule(who, stops) => {
                    if let Some(c) = doc.characters.iter_mut().find(|c| c.id == who) {
                        c.schedule.extend(stops);
                    }
                }
                Line::Interrupt(who, interrupt) => {
                    if let Some(c) = doc.characters.iter_mut().find(|c| c.id == who) {
                        c.interrupts.push(interrupt);
                    }
                }
                Line::Goal(who, goal) => {
                    if let Some(c) = doc.characters.iter_mut().find(|c| c.id == who) {
                        c.goals.push(goal);
                    }
                }
                // (to the latest goal of that name: two of the same name are each followed by their own)
                Line::Step(who, id, action) => {
                    if let Some(g) = doc.characters.iter_mut().find(|c| c.id == who).and_then(|c| c.goals.iter_mut().rev().find(|g| g.id == id)) {
                        g.steps.push(action);
                    }
                }
                Line::On(who, id, done, actions) => {
                    if let Some(g) = doc.characters.iter_mut().find(|c| c.id == who).and_then(|c| c.goals.iter_mut().rev().find(|g| g.id == id)) {
                        if done {
                            g.on_done.extend(actions);
                        } else {
                            g.on_fail.extend(actions);
                        }
                    }
                }
                Line::Cheat(c) => doc.cheats.push(c),
                Line::Render(None, mode) => doc.render = mode,
                Line::Render(Some(place), mode) => {
                    doc.locales.insert(place, mode);
                }
                Line::Chapter(c) => doc.chapters.push(c),
                Line::InChapter(name) => match doc.scenes.last_mut() {
                    // like the position marker, it sits straight under the label
                    Some(scene) if scene.items.is_empty() && scene.chapter.is_empty() && !scene.label.is_empty() => scene.chapter = name,
                    Some(scene) => scene.items.push(Item::Comment { text: format!("(@chapter {})", name) }),
                    None => doc.header.push(format!("(@chapter {})", name)),
                },
                Line::Label(label) => doc.scenes.push(Scene { label, ..Scene::default() }),
                Line::Pos(x, y) => match doc.scenes.last_mut() {
                    // the marker is the line straight after the label; anything else is a note
                    Some(scene) if scene.items.is_empty() && scene.pos.is_none() && !scene.label.is_empty() => scene.pos = Some((x, y)),
                    Some(scene) => scene.items.push(Item::Comment { text: format!("(@pos {} {})", x, y) }),
                    None => doc.header.push(format!("(@pos {} {})", x, y)),
                },
                Line::Option(opt) => {
                    // an option belongs to the choice above it, even past notes in between
                    let items = doc.scenes.last_mut().map(|s| &mut s.items);
                    let choice = items.and_then(|items| items.iter_mut().rev().find(|i| !matches!(i, Item::Comment { .. })));
                    match choice {
                        Some(Item::Choice { options }) => options.push(opt),
                        _ => {
                            errors.push(format!("story line {}: option outside of a 'choice' block", n + 1));
                            if doc.scenes.is_empty() {
                                doc.scenes.push(Scene::default());
                            }
                            doc.scenes.last_mut().unwrap().items.push(Item::Comment { text: format!("UNPARSED: {}", line) });
                        }
                    }
                }
                Line::Item(Item::Comment { text }) if doc.scenes.is_empty() => doc.header.push(text),
                Line::Item(item) => {
                    if doc.scenes.is_empty() {
                        doc.scenes.push(Scene::default());
                    }
                    doc.scenes.last_mut().unwrap().items.push(item);
                }
            }
        }
        (doc, errors)
    }

    /// Tidy a document that came from the editor: single-line text, trimmed ids.
    pub fn sanitize(&mut self) {
        let id = |s: &mut String| *s = s.trim().to_string();
        let pipe_free = |s: &mut String| *s = one_line(s).replace('|', "/");
        // text that ends a line must not end in the field separator
        let last_field = |s: &str| one_line(s).trim_end_matches([' ', '|']).to_string();
        pipe_free(&mut self.title);
        self.subtitle = last_field(&self.subtitle);
        for h in self.header.iter_mut() {
            *h = comment_line(h);
            if h.starts_with("@pos ") || h.starts_with("@chapter ") {
                h.insert(0, '(');
            }
        }
        // items of an unlabelled scene anywhere but first would be absorbed by the scene before it
        let mut i = 1;
        while i < self.scenes.len() {
            if self.scenes[i].label.trim().is_empty() {
                let stray = self.scenes.remove(i);
                self.scenes[i - 1].items.extend(stray.items);
            } else {
                i += 1;
            }
        }
        // positions are whole numbers in the story file
        let whole = |p: &mut Option<(f32, f32)>| *p = p.filter(|(x, y)| x.is_finite() && y.is_finite()).map(|(x, y)| (x.round().clamp(-1e6, 1e6), y.round().clamp(-1e6, 1e6)));
        self.chapters.iter_mut().for_each(|c| whole(&mut c.pos));
        self.scenes.iter_mut().for_each(|s| whole(&mut s.pos));
        for c in &mut self.characters {
            id(&mut c.id);
            pipe_free(&mut c.name);
            c.color = c.color.trim().to_lowercase();
            id(&mut c.sprite);
            c.look = c.look.iter().map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, v)| valid_id(k) && !v.is_empty() && !v.contains([' ', '|'])).collect();
            // (a name that is not a model file is left for the checks to point out, not quietly dropped)
            c.model = one_line(&c.model).replace('|', "/").trim().to_string();
            c.model_scale = if c.model.is_empty() || c.model == "figure" || !c.model_scale.is_finite() || c.model_scale == 1.0 { 0.0 } else { c.model_scale.clamp(0.0, 1000.0) };
            c.holds = std::mem::take(&mut c.holds).into_iter().map(|(k, v)| (k.trim().to_string(), v)).filter(|(k, _)| valid_id(k)).collect();
            // a day in order, one entry per time
            for stop in &mut c.schedule {
                stop.at = stop.at.clamp(0, DAY - 1);
                id(&mut stop.place);
                stop.note = last_field(&stop.note).replace('|', "/");
            }
            c.schedule.retain(|stop| !stop.place.is_empty() && !stop.place.contains(char::is_whitespace));
            c.schedule.sort_by_key(|stop| stop.at);
            c.schedule.dedup_by_key(|stop| stop.at);
            for i in &mut c.interrupts {
                id(&mut i.when.var);
                id(&mut i.when.op);
                id(&mut i.place);
                i.note = last_field(&i.note).replace('|', "/");
            }
            c.interrupts.retain(|i| !i.place.is_empty() && !i.place.contains(char::is_whitespace) && !i.when.var.is_empty() && !i.when.var.contains(char::is_whitespace));
            // (a condition not filled in yet is kept: the checks say so, and saving waits for it)
            let tidy_cond = |c: &mut Cond| {
                c.var = c.var.trim().to_string();
                c.op = c.op.trim().to_string();
            };
            for g in &mut c.goals {
                id(&mut g.id);
                pipe_free(&mut g.label);
                g.when.iter_mut().chain(g.fail.iter_mut()).chain(g.done.iter_mut()).for_each(tidy_cond);
                g.by = g.by.map(|t| t.clamp(0, DAY - 1));
                g.steps.iter_mut().chain(g.on_done.iter_mut()).chain(g.on_fail.iter_mut()).for_each(Action::tidy);
            }
        }
        for cheat in &mut self.cheats {
            cheat.code = one_line(&cheat.code).replace('|', "/");
            pipe_free(&mut cheat.label);
            cheat.effects.iter_mut().for_each(Action::tidy);
        }
        for t in &mut self.things {
            id(&mut t.id);
            id(&mut t.kind);
            if !KINDS.contains(&t.kind.as_str()) {
                t.kind = "item".into();
            }
            pipe_free(&mut t.label);
            t.initial = t.fit(t.initial);
            t.note = last_field(&t.note).replace('|', "/");
        }
        if let Some(clock) = &mut self.clock {
            clock.start = clock.start.clamp(0, DAY - 1);
            clock.per_line = clock.per_line.clamp(0, 120);
        }
        for v in &mut self.vars {
            id(&mut v.id);
            pipe_free(&mut v.label);
            id(&mut v.character);
        }
        self.render = if self.render.trim() == "3d" { "3d".into() } else { String::new() };
        self.locales = std::mem::take(&mut self.locales).into_iter().map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, v)| valid_id(k) && (v == "2d" || v == "3d")).collect();
        for t in &mut self.tracks {
            id(&mut t.id);
            pipe_free(&mut t.title);
            t.seconds = t.seconds.clamp(0, 600);
            t.prompt = last_field(&t.prompt).replace('|', ",");
        }
        // every chapter a scene names exists, once
        for c in &mut self.chapters {
            pipe_free(&mut c.name);
            c.note = last_field(&c.note).replace('|', "/");
        }
        for scene in &mut self.scenes {
            scene.chapter = one_line(&scene.chapter).replace('|', "/");
            if !scene.chapter.is_empty() && !self.chapters.iter().any(|c| c.name == scene.chapter) {
                self.chapters.push(ChapterDef { name: scene.chapter.clone(), ..Default::default() });
            }
        }
        let mut seen = HashSet::new();
        self.chapters.retain(|c| !c.name.is_empty() && seen.insert(c.name.clone()));
        for scene in &mut self.scenes {
            id(&mut scene.label);
            for item in &mut scene.items {
                match item {
                    Item::Say { who, text } => {
                        id(who);
                        *text = one_line(text);
                    }
                    Item::Bg { name } => id(name),
                    Item::Time { at } => *at = (*at).clamp(0, DAY - 1),
                    Item::Pass { minutes } => *minutes = (*minutes).clamp(0, 7 * DAY),
                    Item::Event { name, .. } => id(name),
                    Item::Give { from, to, thing, .. } | Item::Copy { from, to, thing, .. } => {
                        id(from);
                        id(to);
                        id(thing);
                    }
                    Item::Grant { who, thing, .. } => {
                        id(who);
                        id(thing);
                    }
                    Item::Trade { a, b, thing, thing2, .. } => {
                        id(a);
                        id(b);
                        id(thing);
                        id(thing2);
                    }
                    Item::Music { track } => {
                        id(track);
                        if track == "off" {
                            track.clear();
                        }
                    }
                    Item::Show { who, expr, slot } => {
                        id(who);
                        id(expr);
                        id(slot);
                    }
                    Item::Hide { slot } => id(slot),
                    Item::Add { var, .. } | Item::Set { var, .. } => id(var),
                    Item::If { var, op, target, .. } => {
                        id(var);
                        id(op);
                        id(target);
                    }
                    Item::Goto { target } => id(target),
                    Item::Card { title, sub } => {
                        pipe_free(title);
                        *sub = one_line(sub);
                    }
                    Item::End { title, text } => {
                        pipe_free(title);
                        *text = one_line(text);
                    }
                    Item::Choice { options } => {
                        for o in options {
                            // "=>" separates text from target, and a leading "[" starts a condition
                            o.text = one_line(&o.text).replace("=>", "->");
                            if o.text.starts_with('[') {
                                o.text.replace_range(0..1, "(");
                            }
                            id(&mut o.target);
                            if let Some(c) = &mut o.cond {
                                id(&mut c.var);
                                id(&mut c.op);
                            }
                        }
                    }
                    Item::Comment { text } => {
                        *text = comment_line(text);
                        if text.starts_with("@pos ") || text.starts_with("@chapter ") {
                            text.insert(0, '(');
                        }
                    }
                }
            }
        }
    }

    /// Write the document in the story text format.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let comment = |out: &mut String, text: &str| {
            out.push_str(if text.is_empty() { "#" } else { "# " });
            out.push_str(text);
            out.push('\n');
        };
        for h in &self.header {
            comment(&mut out, h);
        }
        if !self.title.is_empty() || !self.subtitle.is_empty() {
            out.push_str(format!("\ntitle {} | {}", self.title, self.subtitle).trim_end_matches([' ', '|']));
            out.push('\n');
        }
        if !self.characters.is_empty() {
            out.push('\n');
        }
        for c in &self.characters {
            let look: Vec<String> = c.look.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
            let sprite = if c.sprite.is_empty() { "-" } else { &c.sprite };
            out.push_str(format!("character {} | {} | {} | {} | {}", c.id, c.name, c.color, sprite, look.join(" ")).trim_end_matches([' ', '|']));
            out.push('\n');
        }
        for c in self.characters.iter().filter(|c| !c.model.is_empty()) {
            out.push_str(&if c.model_scale > 0.0 { format!("model {} | {} | {}\n", c.id, c.model, c.model_scale) } else { format!("model {} | {}\n", c.id, c.model) });
        }
        if !self.things.is_empty() || self.characters.iter().any(|c| !c.holds.is_empty()) {
            out.push('\n');
        }
        for t in &self.things {
            out.push_str(format!("{} {} | {} | {} | {} | {}", t.kind, t.id, t.label, t.initial, if t.hidden { "hidden" } else { "" }, t.note).trim_end_matches([' ', '|']));
            out.push('\n');
        }
        for c in self.characters.iter().filter(|c| !c.holds.is_empty()) {
            let held: Vec<String> = c.holds.iter().map(|(thing, n)| format!("{} {}", thing, n)).collect();
            out.push_str(&format!("holds {} | {}\n", c.id, held.join(" | ")));
        }
        if self.clock.is_some() || self.characters.iter().any(|c| !c.schedule.is_empty() || !c.interrupts.is_empty()) {
            out.push('\n');
        }
        if let Some(clock) = &self.clock {
            out.push_str(&format!("clock {} | {}\n", time_text(clock.start), clock.per_line));
        }
        for c in &self.characters {
            if !c.schedule.is_empty() {
                let stops: Vec<String> = c.schedule.iter().map(|s| format!("{} {} {}", time_text(s.at), s.place, s.note).trim_end().to_string()).collect();
                out.push_str(&format!("schedule {} | {}\n", c.id, stops.join(" | ")));
            }
            for i in &c.interrupts {
                let when = match i.when.var.strip_prefix("event.") {
                    Some(name) if i.when.op == "==" && i.when.val == 1 => format!("event {}", name),
                    _ => format!("{} {} {}", i.when.var, i.when.op, i.when.val),
                };
                out.push_str(format!("interrupt {} | {} | {} | {}", c.id, when, i.place, i.note).trim_end_matches([' ', '|']));
                out.push('\n');
            }
        }
        if self.characters.iter().any(|c| !c.goals.is_empty()) {
            out.push('\n');
        }
        for c in &self.characters {
            for g in &c.goals {
                let mut parts = vec![format!("goal {} {}", c.id, g.id), g.label.clone()];
                parts.extend(g.when.iter().map(|w| format!("when {}", cond_text(w))));
                parts.extend(g.done.iter().map(|d| format!("done {}", cond_text(d))));
                parts.extend(g.fail.iter().map(|f| format!("fail {}", cond_text(f))));
                parts.extend(g.by.map(|t| format!("by {}", time_text(t))));
                if g.hidden {
                    parts.push("hidden".into());
                }
                out.push_str(parts.join(" | ").trim_end_matches([' ', '|']));
                out.push('\n');
                for a in &g.steps {
                    out.push_str(&format!("step {} {} | {}\n", c.id, g.id, action_text(a)));
                }
                for (outcome, actions) in [("done", &g.on_done), ("fail", &g.on_fail)] {
                    if !actions.is_empty() {
                        let list: Vec<String> = actions.iter().map(action_text).collect();
                        out.push_str(&format!("on {} {} {} | {}\n", c.id, g.id, outcome, list.join(" | ")));
                    }
                }
            }
        }
        if !self.vars.is_empty() {
            out.push('\n');
        }
        for v in &self.vars {
            let mut flags = Vec::new();
            if v.meter > 0 {
                flags.push(format!("meter={}", v.meter));
            }
            flags.push(if v.good { "good".to_string() } else { "bad".to_string() });
            if !v.character.is_empty() {
                flags.push(format!("character={}", v.character));
            }
            if v.hidden {
                flags.push("hidden".into());
            }
            out.push_str(&format!("var {} | {} | {} | {}\n", v.id, v.label, v.initial, flags.join(" ")));
        }
        if !self.tracks.is_empty() {
            out.push('\n');
        }
        for t in &self.tracks {
            out.push_str(format!("track {} | {} | {} | {}", t.id, t.title, t.seconds, t.prompt).trim_end());
            out.push('\n');
        }
        if !self.cheats.is_empty() {
            out.push('\n');
        }
        for c in &self.cheats {
            let mut parts = vec![format!("cheat {}", c.code), c.label.clone()];
            parts.extend(c.effects.iter().map(action_text));
            out.push_str(parts.join(" | ").trim_end_matches([' ', '|']));
            out.push('\n');
        }
        if self.render == "3d" || !self.locales.is_empty() {
            out.push('\n');
        }
        if self.render == "3d" {
            out.push_str("render 3d\n");
        }
        for (place, mode) in &self.locales {
            out.push_str(&format!("render {} {}\n", place, mode));
        }
        if !self.chapters.is_empty() {
            out.push('\n');
        }
        for c in &self.chapters {
            let pos = c.pos.map(|(x, y)| format!("{} {}", x.round(), y.round())).unwrap_or_default();
            out.push_str(format!("chapter {} | {} | {}", c.name, pos, c.note).trim_end_matches([' ', '|']));
            out.push('\n');
        }
        for scene in &self.scenes {
            out.push('\n');
            if !scene.label.is_empty() {
                out.push_str(&format!("*{}\n", scene.label));
                if !scene.chapter.is_empty() {
                    out.push_str(&format!("# @chapter {}\n", scene.chapter));
                }
                if let Some((x, y)) = scene.pos {
                    out.push_str(&format!("# @pos {} {}\n", x.round(), y.round()));
                }
            }
            for item in &scene.items {
                match item {
                    Item::Say { who, text } => out.push_str(&format!("{}: {}\n", who, text)),
                    Item::Bg { name } => out.push_str(&format!("bg {}\n", name)),
                    Item::Music { track } => out.push_str(&format!("music {}\n", if track.is_empty() { "off" } else { track })),
                    Item::Time { at } => out.push_str(&format!("time {}\n", time_text(*at))),
                    Item::Pass { minutes } => out.push_str(&format!("pass {}\n", minutes)),
                    Item::Event { name, on } => out.push_str(&format!("event {}{}\n", name, if *on { "" } else { " off" })),
                    Item::Give { from, to, thing, n } => out.push_str(&format!("give {} {} {} {}\n", from, to, thing, n)),
                    Item::Copy { from, to, thing, n } => out.push_str(&format!("copy {} {} {} {}\n", from, to, thing, n)),
                    Item::Grant { who, thing, n } => out.push_str(&format!("grant {} {} {}\n", who, thing, n)),
                    Item::Trade { a, b, thing, n, thing2, n2 } => out.push_str(&format!("trade {} {} {} {} for {} {}\n", a, b, thing, n, thing2, n2)),
                    Item::Show { who, expr, slot } => out.push_str(&format!("show {} {} {}\n", who, expr, slot)),
                    Item::Hide { slot } => out.push_str(&format!("hide {}\n", slot)),
                    Item::Add { var, n } => out.push_str(&format!("add {} {}\n", var, n)),
                    Item::Set { var, n } => out.push_str(&format!("set {} {}\n", var, n)),
                    Item::If { var, op, val, target } => out.push_str(&format!("if {} {} {} goto {}\n", var, op, val, target)),
                    Item::Goto { target } => out.push_str(&format!("goto {}\n", target)),
                    Item::Card { title, sub } => out.push_str(&format!("card {} | {}\n", title, sub)),
                    Item::End { title, text } => out.push_str(&format!("end {} | {}\n", title, text)),
                    Item::Choice { options } => {
                        out.push_str("choice\n");
                        for o in options {
                            let cond = o.cond.as_ref().map(|c| format!("[{} {} {}] ", c.var, c.op, c.val)).unwrap_or_default();
                            out.push_str(&format!("- {}{} => {}\n", cond, o.text, o.target));
                        }
                    }
                    Item::Comment { text } => comment(&mut out, text),
                }
            }
        }
        out
    }

    /// Where a scene's flow can go next: (target label, falls-through?).
    fn exits(&self, i: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut open = true; // can flow run off the end of this scene?
        for item in &self.scenes[i].items {
            match item {
                Item::If { target, .. } => out.push(target.clone()),
                Item::Goto { target } => {
                    out.push(target.clone());
                    open = false;
                    break;
                }
                Item::Choice { options } => {
                    out.extend(options.iter().map(|o| o.target.clone()));
                    open = false;
                    break;
                }
                Item::End { .. } => {
                    open = false;
                    break;
                }
                _ => {}
            }
        }
        if open {
            out.push(self.scenes.get(i + 1).map(|s| s.label.clone()).unwrap_or_default());
        }
        out
    }

    /// Scenes flow can reach from the top of scene `i` before anything is
    /// put in front of the player (a line, a choice, a card or an ending).
    fn silent_exits(&self, i: usize) -> Vec<String> {
        let mut out = Vec::new();
        for item in &self.scenes[i].items {
            match item {
                Item::If { target, .. } => out.push(target.clone()),
                Item::Goto { target } => {
                    out.push(target.clone());
                    return out;
                }
                Item::Say { .. } | Item::Choice { .. } | Item::Card { .. } | Item::End { .. } => return out,
                _ => {}
            }
        }
        out.push(self.scenes.get(i + 1).map(|s| s.label.clone()).unwrap_or_default());
        out
    }

    /// Whether writing this document as text and reading it back gives the
    /// same document. The editor refuses to save one that would not.
    pub fn survives_text(&self) -> Result<(), String> {
        let (again, errors) = Doc::parse(&self.to_text());
        if let Some(e) = errors.first() {
            return Err(format!("something is incomplete and cannot be written to the story file ({})", e.replacen("story line", "it would be line", 1)));
        }
        if &again != self {
            let scene = self.scenes.iter().zip(again.scenes.iter()).find(|(a, b)| a != b).map(|(a, _)| a.label.clone());
            return Err(match scene {
                Some(s) => format!("scene '{}' holds something that cannot be written to the story file", s),
                None => "the cast, properties or scene list hold something that cannot be written to the story file".into(),
            });
        }
        Ok(())
    }

    /// Everything wrong with the story. `exprs`, `bgs` and `sprites` are the
    /// expressions, backgrounds and portraits the game can draw.
    pub fn problems(&self, exprs: &[&str], bgs: &[&str], sprites: &[&str]) -> Vec<Problem> {
        let out = std::cell::RefCell::new(Vec::new());
        let push = |level: &'static str, scene: &str, item: Option<usize>, msg: String| out.borrow_mut().push(Problem { level, scene: scene.to_string(), item, msg });
        let chars: HashMap<&str, &CharDef> = self.characters.iter().map(|c| (c.id.as_str(), c)).collect();
        let vars: HashSet<&str> = self.vars.iter().map(|v| v.id.as_str()).collect();
        let labels: HashSet<&str> = self.scenes.iter().map(|s| s.label.as_str()).collect();
        let things: HashSet<&str> = self.things.iter().map(|t| t.id.as_str()).collect();

        let mut seen = HashSet::new();
        for c in &self.characters {
            if !valid_id(&c.id) || c.id == NARRATOR {
                push("error", "", None, format!("character id '{}' is not usable (letters, digits and _ only; '{}' is the narrator)", c.id, NARRATOR));
            }
            if !seen.insert(c.id.as_str()) {
                push("error", "", None, format!("two characters share the id '{}'", c.id));
            }
            if c.name.is_empty() {
                push("warning", "", None, format!("character '{}' has no name", c.id));
            }
            if !c.color.is_empty() && parse_color(&c.color).is_none() {
                push("error", "", None, format!("character '{}': colour '{}' should look like #c8b4ff", c.id, c.color));
            }
            if !c.sprite.is_empty() && !sprites.contains(&c.sprite.as_str()) {
                push("error", "", None, format!("character '{}': unknown portrait '{}'", c.id, c.sprite));
            }
        }
        seen.clear();
        for v in &self.vars {
            if !valid_id(&v.id) {
                push("error", "", None, format!("property id '{}' is not usable (letters, digits and _ only)", v.id));
            }
            if !seen.insert(v.id.as_str()) {
                push("error", "", None, format!("two properties share the id '{}'", v.id));
            }
            if !v.character.is_empty() && !chars.contains_key(v.character.as_str()) {
                push("error", "", None, format!("property '{}' belongs to unknown character '{}'", v.id, v.character));
            }
        }
        seen.clear();
        let tracks: HashSet<&str> = self.tracks.iter().map(|t| t.id.as_str()).collect();
        for t in &self.tracks {
            if !valid_id(&t.id) || t.id == "off" {
                push("error", "", None, format!("music track id '{}' is not usable (letters, digits and _ only; not 'off')", t.id));
            }
            if !seen.insert(t.id.as_str()) {
                push("error", "", None, format!("two music tracks share the id '{}'", t.id));
            }
        }
        // schedules and what interrupts them
        let scheduled = self.characters.iter().any(|c| !c.schedule.is_empty() || !c.interrupts.is_empty());
        if scheduled && self.clock.is_none() {
            push("error", "", None, "characters have schedules but the story keeps no clock: give it one under Scenes > This story".into());
        }
        for c in &self.characters {
            let place_ok = |p: &str| p == AWAY || bgs.contains(&p);
            for stop in c.schedule.iter().filter(|s| !place_ok(&s.place)) {
                push("error", "", None, format!("{}'s schedule at {} names a place that does not exist: '{}'", c.id, time_text(stop.at), stop.place));
            }
            for i in &c.interrupts {
                if !place_ok(&i.place) {
                    push("error", "", None, format!("an interrupt of {} names a place that does not exist: '{}'", c.id, i.place));
                }
                if !OPS.contains(&i.when.op.as_str()) {
                    push("error", "", None, format!("an interrupt of {} has the unknown comparison '{}'", c.id, i.when.op));
                }
                if i.when.var.starts_with('@') {
                    // where one character is cannot decide where another is: they could each wait on the other
                    push("error", "", None, format!("an interrupt of {} depends on where someone is ('{}'); use an event, a property or the clock", c.id, i.when.var));
                } else if let Some(msg) = self.cond_var_problem(&i.when.var, &vars, bgs) {
                    push("error", "", None, format!("an interrupt of {}: {}", c.id, msg));
                }
            }
            if (!c.schedule.is_empty() || !c.interrupts.is_empty()) && c.sprite.is_empty() {
                push("warning", "", None, format!("{} has a schedule but no portrait, so is never seen arriving anywhere", c.id));
            }
        }
        // attributes, items and information, and who starts with what
        let mut thing_ids = HashSet::new();
        for t in &self.things {
            if !valid_id(&t.id) {
                push("error", "", None, format!("the id '{}' is not usable (letters, digits and _ only)", t.id));
            }
            if !thing_ids.insert(t.id.as_str()) {
                push("error", "", None, format!("two attributes, items or pieces of information share the id '{}'", t.id));
            }
            if !KINDS.contains(&t.kind.as_str()) {
                push("error", "", None, format!("'{}' is neither an attribute, an item nor information ('{}')", t.id, t.kind));
            }
        }
        for c in &self.characters {
            for thing in c.holds.keys().filter(|t| !things.contains(t.as_str())) {
                push("error", "", None, format!("{} starts with '{}', which is not an attribute, item or information of this story", c.id, thing));
            }
        }
        if self.characters.iter().any(|c| c.id == "event") && !self.things.is_empty() {
            push("error", "", None, "a character cannot have the id 'event' in a story with attributes or items: 'event.x' means an event".into());
        }
        // what characters set out to do, and the cheat codes
        for c in &self.characters {
            let mut ids = HashSet::new();
            for g in &c.goals {
                let at = format!("{}'s goal '{}'", c.id, g.id);
                if !valid_id(&g.id) {
                    push("error", "", None, format!("{} has a goal whose id '{}' is not usable (letters, digits and _ only)", c.id, g.id));
                }
                if !ids.insert(g.id.as_str()) {
                    push("error", "", None, format!("{} has two goals called '{}'", c.id, g.id));
                }
                if g.label.is_empty() && !g.hidden {
                    push("warning", "", None, format!("{} has no label to show the player in the journal (or make it hidden)", at));
                }
                if g.by.is_some() && self.clock.is_none() {
                    push("error", "", None, format!("{} has a deadline but the story keeps no clock: give it one under Scenes > This story", at));
                }
                let conds = g.when.iter().map(|w| ("when they take it up", w)).chain(g.done.iter().map(|d| ("success", d))).chain(g.fail.iter().map(|f| ("giving up", f)));
                for (what, cond) in conds {
                    if let Some(msg) = self.goal_cond_problem(cond, &vars, bgs) {
                        push("error", "", None, format!("{}, {}: {}", at, what, msg));
                    }
                }
                let lists = [("step", &g.steps, &STEP_ACTIONS[..]), ("when it succeeds", &g.on_done, &OUTCOME_ACTIONS[..]), ("when it fails", &g.on_fail, &OUTCOME_ACTIONS[..])];
                for (what, actions, allowed) in lists {
                    for (i, a) in actions.iter().enumerate() {
                        for msg in self.action_problems(a, Some(&c.id), allowed, &vars, bgs) {
                            push("error", "", None, format!("{}, {} {}: {}", at, what, i + 1, msg));
                        }
                    }
                }
                if g.steps.is_empty() && g.done.is_empty() {
                    push("warning", "", None, format!("{} has no steps and no conditions for success, so it succeeds as soon as it is taken up", at));
                }
            }
        }
        let mut codes = HashSet::new();
        for cheat in &self.cheats {
            let key = cheat_key(&cheat.code);
            if key.is_empty() {
                push("error", "", None, "a cheat code is empty".into());
            } else if !codes.insert(key.clone()) {
                push("error", "", None, format!("two cheat codes are the same: '{}' (case and spaces do not count)", cheat.code));
            }
            for (i, a) in cheat.effects.iter().enumerate() {
                for msg in self.action_problems(a, None, &CHEAT_ACTIONS, &vars, bgs) {
                    push("error", "", None, format!("cheat code '{}', effect {}: {}", cheat.code, i + 1, msg));
                }
            }
        }
        for c in self.characters.iter().filter(|c| !c.model.is_empty() && c.model != "figure" && !crate::places::model_file(&c.model)) {
            push("error", "", None, format!("{}'s 3D model '{}' should be 'figure' or a .glb/.gltf file name", c.id, c.model));
        }
        for v in self.vars.iter().filter(|v| v.id == "clock" || v.id == "day") {
            push("error", "", None, format!("a property cannot be called '{}': that name is the story's clock", v.id));
        }
        if self.clock.as_ref().map_or(false, |c| !(0..=120).contains(&c.per_line) || !(0..DAY).contains(&c.start)) {
            push("error", "", None, "the clock's start must be a time of day, and a line can take 0 to 120 minutes".into());
        }
        for place in self.locales.keys().filter(|p| !bgs.contains(&p.as_str())) {
            push("warning", "", None, format!("'render {} ...' names a place that does not exist", place));
        }
        seen.clear();
        if !labels.contains("start") {
            push("error", "", None, "there is no scene called 'start'".into());
        }
        for (si, scene) in self.scenes.iter().enumerate() {
            let s = scene.label.as_str();
            if !valid_id(s) {
                push("error", s, None, if s.is_empty() { "content before the first scene label".to_string() } else { format!("scene name '{}' is not usable (letters, digits and _ only)", s) });
            } else if !seen.insert(s) {
                push("error", s, None, format!("two scenes are called '{}'", s));
            }
            let target = |t: &String, i: usize| {
                if !labels.contains(t.as_str()) || t.is_empty() {
                    push("error", s, Some(i), format!("jumps to '{}', which does not exist", t));
                }
            };
            let mut ended = false;
            for (i, item) in scene.items.iter().enumerate() {
                let mut err = |msg: String| push("error", s, Some(i), msg);
                let var = |v: &String, err: &mut dyn FnMut(String)| {
                    if let Some(msg) = self.cond_var_problem(v, &vars, bgs) {
                        err(msg);
                    }
                };
                // only a property can be changed: the clock has 'time' and 'pass', an event has 'event'
                let changed = |v: &String, err: &mut dyn FnMut(String)| {
                    if !vars.contains(v.as_str()) {
                        err(if special_var(v).is_some() { format!("'{}' cannot be changed like a property (the clock has Time blocks, an event has Event blocks)", v) } else { format!("unknown property '{}'", v) });
                    }
                };
                if ended && !matches!(item, Item::Comment { .. }) {
                    push("warning", s, Some(i), "never reached: it comes after a jump, choice or ending".into());
                    break;
                }
                match item {
                    Item::Say { who, text } => {
                        if who != NARRATOR && !chars.contains_key(who.as_str()) {
                            err(format!("unknown speaker '{}'", who));
                        }
                        if text.is_empty() {
                            err("empty line of dialogue".into());
                        }
                    }
                    Item::Bg { name } => {
                        if !bgs.contains(&name.as_str()) {
                            err(format!("unknown background '{}'", name));
                        }
                    }
                    Item::Music { track } => {
                        if !track.is_empty() && !tracks.contains(track.as_str()) {
                            err(format!("unknown music track '{}'", track));
                        }
                    }
                    Item::Time { .. } | Item::Pass { .. } => {
                        if self.clock.is_none() {
                            err("the story keeps no clock: give it one under Scenes > This story".into());
                        }
                    }
                    Item::Give { from, to, thing, n } | Item::Copy { from, to, thing, n } => {
                        for who in [from, to] {
                            if !chars.contains_key(who.as_str()) {
                                err(format!("unknown character '{}'", who));
                            }
                        }
                        if from == to {
                            err("the two characters are the same".into());
                        }
                        if !things.contains(thing.as_str()) {
                            err(format!("unknown attribute, item or information '{}'", thing));
                        }
                        if *n < 0 {
                            err("the amount cannot be less than nothing (swap the two characters instead)".into());
                        }
                    }
                    Item::Grant { who, thing, .. } => {
                        if !chars.contains_key(who.as_str()) {
                            err(format!("unknown character '{}'", who));
                        }
                        if !things.contains(thing.as_str()) {
                            err(format!("unknown attribute, item or information '{}'", thing));
                        }
                    }
                    Item::Trade { a, b, thing, n, thing2, n2 } => {
                        for who in [a, b] {
                            if !chars.contains_key(who.as_str()) {
                                err(format!("unknown character '{}'", who));
                            }
                        }
                        if a == b {
                            err("the two characters are the same".into());
                        }
                        for t in [thing, thing2] {
                            if !things.contains(t.as_str()) {
                                err(format!("unknown attribute, item or information '{}'", t));
                            }
                        }
                        if *n < 0 || *n2 < 0 {
                            err("the amounts cannot be less than nothing".into());
                        }
                        if thing == thing2 {
                            err("a trade is of one thing for another: these are the same".into());
                        }
                        for (t, amount) in [(thing, n), (thing2, n2)] {
                            if *amount > 1 && self.things.iter().any(|d| d.id == *t && d.kind == "info") {
                                err(format!("'{}' is information, known or not: nobody can offer {} of it", t, amount));
                            }
                        }
                    }
                    Item::Event { name, .. } => {
                        if !valid_id(name) {
                            err(format!("the event name '{}' is not usable (letters, digits and _ only)", name));
                        }
                    }
                    Item::Show { who, expr, slot } => {
                        match chars.get(who.as_str()) {
                            None => err(format!("unknown character '{}'", who)),
                            Some(c) if c.sprite.is_empty() => err(format!("'{}' has no portrait to show", who)),
                            _ => {}
                        }
                        if !exprs.contains(&expr.as_str()) {
                            err(format!("unknown expression '{}'", expr));
                        }
                        if !SLOTS.contains(&slot.as_str()) {
                            err(format!("unknown position '{}'", slot));
                        }
                    }
                    Item::Hide { slot } => {
                        if slot != "all" && !SLOTS.contains(&slot.as_str()) {
                            err(format!("unknown position '{}'", slot));
                        }
                    }
                    Item::Add { var: v, .. } | Item::Set { var: v, .. } => changed(v, &mut err),
                    Item::If { var: v, op, target: t, .. } => {
                        var(v, &mut err);
                        if !OPS.contains(&op.as_str()) {
                            err(format!("unknown comparison '{}'", op));
                        }
                        target(t, i);
                    }
                    Item::Goto { target: t } => {
                        target(t, i);
                        ended = true;
                    }
                    Item::Choice { options } => {
                        if options.is_empty() || options.iter().all(|o| o.cond.is_some()) {
                            err("a choice needs at least one option without a condition".into());
                        }
                        for o in options {
                            if o.text.is_empty() {
                                err("a choice option has no text".into());
                            }
                            if let Some(c) = &o.cond {
                                var(&c.var, &mut err);
                                if !OPS.contains(&c.op.as_str()) {
                                    err(format!("unknown comparison '{}'", c.op));
                                }
                            }
                            target(&o.target, i);
                        }
                        ended = true;
                    }
                    Item::Card { title, .. } | Item::End { title, .. } => {
                        if title.is_empty() {
                            err("needs a title".into());
                        }
                        ended = matches!(item, Item::End { .. });
                    }
                    Item::Comment { text } => {
                        if text.starts_with("UNPARSED: ") {
                            err("this line could not be understood".into());
                        }
                    }
                }
            }
            if !ended && si + 1 == self.scenes.len() {
                push("warning", s, None, "the story runs off the end here; finish with an ending or a jump".into());
            }
        }
        let index: HashMap<&str, usize> = self.scenes.iter().enumerate().map(|(i, s)| (s.label.as_str(), i)).collect();
        // jumps that can chase each other for ever without anything reaching the screen
        let silent: Vec<Vec<usize>> = (0..self.scenes.len()).map(|i| self.silent_exits(i).iter().filter_map(|t| index.get(t.as_str()).copied()).collect()).collect();
        let mut state = vec![0u8; self.scenes.len()];
        fn cycles(i: usize, g: &[Vec<usize>], state: &mut [u8], hits: &mut Vec<usize>) {
            state[i] = 1;
            for &t in &g[i] {
                if state[t] == 1 {
                    hits.push(t);
                } else if state[t] == 0 {
                    cycles(t, g, state, hits);
                }
            }
            state[i] = 2;
        }
        let mut hits = Vec::new();
        for i in 0..self.scenes.len() {
            if state[i] == 0 {
                cycles(i, &silent, &mut state, &mut hits);
            }
        }
        hits.sort();
        hits.dedup();
        for i in hits {
            push("error", &self.scenes[i].label, None, "jumps can circle back here without a line, choice or ending in between, which would hang the game".into());
        }
        // scenes nothing leads to
        let mut reached = vec![false; self.scenes.len()];
        let mut stack: Vec<usize> = index.get("start").copied().into_iter().collect();
        while let Some(i) = stack.pop() {
            if std::mem::replace(&mut reached[i], true) {
                continue;
            }
            stack.extend(self.exits(i).iter().filter_map(|t| index.get(t.as_str()).copied()));
        }
        for (i, scene) in self.scenes.iter().enumerate() {
            if !reached[i] && index.contains_key("start") {
                push("warning", &scene.label, None, "nothing leads to this scene".into());
            }
        }
        out.into_inner()
    }
}

// ----------------------------------------------------------- the runtime

#[derive(Clone, Debug)]
pub enum Cmd {
    Bg(String),
    /// "" stops the music.
    Music(String),
    /// Set the time of day (minutes after midnight); a time already past is tomorrow's.
    Time(i32),
    Pass(i32),
    Event(String, bool),
    Give { from: String, to: String, thing: String, n: i32 },
    Copy { from: String, to: String, thing: String, n: i32 },
    Grant { who: String, thing: String, n: i32 },
    Trade { a: String, b: String, thing: String, n: i32, thing2: String, n2: i32 },
    Show { who: String, expr: String, slot: usize },
    /// `None` hides everyone.
    Hide(Option<usize>),
    Say { who: String, text: String },
    Choice(Vec<Opt>),
    Add(String, i32),
    Set(String, i32),
    If(Cond, String),
    Goto(String),
    Card(String, String),
    End(String, String),
}

pub struct Script {
    pub title: String,
    pub subtitle: String,
    pub cmds: Vec<Cmd>,
    pub labels: HashMap<String, usize>,
    pub characters: Vec<CharDef>,
    pub vars: Vec<VarDef>,
    /// Places shown as a 3D world; the rest are paintings.
    pub world: HashSet<String>,
    pub clock: Option<ClockDef>,
    pub things: Vec<ThingDef>,
    /// Every scene and the command it starts at, in the order the story lists them.
    pub scenes: Vec<(String, usize)>,
    /// Codes the player can type in the console.
    pub cheats: Vec<CheatDef>,
}

/// A 64-bit FNV-1a hash: a cheap, stable fingerprint for saves and read lines.
pub fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h = (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

impl Doc {
    /// What is wrong with a name used in a condition, if anything.
    fn cond_var_problem(&self, name: &str, vars: &HashSet<&str>, bgs: &[&str]) -> Option<String> {
        if vars.contains(name) {
            return None;
        }
        match special_var(name) {
            Some(("@", who)) => {
                let place = name.split_once('.').map_or("", |(_, p)| p);
                if !self.characters.iter().any(|c| c.id == who) {
                    Some(format!("'{}' asks where '{}' is, who is not a character", name, who))
                } else if !place.is_empty() && !bgs.contains(&place) {
                    Some(format!("'{}' names a place that does not exist", name))
                } else {
                    None
                }
            }
            Some(("has", who)) => {
                let thing = name.split_once('.').map_or("", |(_, t)| t);
                if !self.characters.iter().any(|c| c.id == who) {
                    Some(format!("'{}' asks what '{}' has, who is not a character", name, who))
                } else if !self.things.iter().any(|t| t.id == thing) {
                    Some(format!("'{}' names something that is not an attribute, item or information of this story", name))
                } else {
                    None
                }
            }
            Some(("goal", who)) => {
                let id = name.rsplit_once('.').map_or("", |(_, id)| id);
                match self.characters.iter().find(|c| c.id == who) {
                    None => Some(format!("'{}' asks after a goal of '{}', who is not a character", name, who)),
                    Some(c) if !c.goals.iter().any(|g| g.id == id) => Some(format!("'{}' names a goal that {} does not have", name, who)),
                    _ => None,
                }
            }
            Some(("clock" | "day", _)) if self.clock.is_none() => Some(format!("'{}' is tested but the story keeps no clock", name)),
            Some(_) => None,
            None => Some(format!("unknown property '{}'", name)),
        }
    }

    /// What is wrong with a condition of a goal, if anything. Unlike an
    /// interrupt's, it may ask where someone is: goals are worked on one
    /// at a time, so nothing can wait on itself.
    fn goal_cond_problem(&self, c: &Cond, vars: &HashSet<&str>, bgs: &[&str]) -> Option<String> {
        if c.var.is_empty() {
            return Some("the condition is not filled in".into());
        }
        if !OPS.contains(&c.op.as_str()) {
            return Some(format!("unknown comparison '{}'", c.op));
        }
        self.cond_var_problem(&c.var, vars, bgs)
    }

    /// What is wrong with one action of a goal (done by `me`) or of a
    /// cheat code (`me` is none), given the kinds of action allowed there.
    fn action_problems(&self, a: &Action, me: Option<&str>, allowed: &[&str], vars: &HashSet<&str>, bgs: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        if a.act.is_empty() {
            return vec!["no action is chosen".into()];
        }
        if !ACTIONS.contains(&a.act.as_str()) {
            return vec![format!("unknown action '{}'", a.act)];
        }
        if !allowed.contains(&a.act.as_str()) {
            return vec![format!("'{}' cannot be done here (only {})", a.act, allowed.join(", "))];
        }
        let character = |who: &str, out: &mut Vec<String>| {
            if who.is_empty() {
                out.push(format!("'{}' needs a character", a.act));
            } else if !self.characters.iter().any(|c| c.id == who) {
                out.push(format!("unknown character '{}'", who));
            }
        };
        let thing = |out: &mut Vec<String>| {
            if a.thing.is_empty() {
                out.push(format!("'{}' needs an attribute, item or information", a.act));
            } else if !self.things.iter().any(|t| t.id == a.thing) {
                out.push(format!("unknown attribute, item or information '{}'", a.thing));
            }
        };
        match a.act.as_str() {
            "go" => {
                if a.place.is_empty() {
                    out.push("'go' needs a place".into());
                } else if a.place != AWAY && !bgs.contains(&a.place.as_str()) {
                    out.push(format!("names a place that does not exist: '{}'", a.place));
                }
            }
            "wait" if a.n < 1 => out.push("'wait' needs a number of minutes (or lines) of at least 1".into()),
            "time" => {
                if a.n < 1 {
                    out.push("'time' needs a number of minutes of at least 1".into());
                }
                if self.clock.is_none() {
                    out.push("the story keeps no clock".into());
                }
            }
            "take" | "give" => {
                thing(&mut out);
                character(&a.who, &mut out);
                if me == Some(a.who.as_str()) {
                    out.push(format!("'{}' is between two characters, and these are the same", a.act));
                }
                if a.n < 1 {
                    out.push(format!("'{}' needs an amount of at least 1", a.act));
                }
            }
            "grant" => {
                thing(&mut out);
                // a goal's own character, unless it names another; a cheat code must say who
                if me.is_none() || !a.who.is_empty() {
                    character(&a.who, &mut out);
                }
            }
            "add" | "set" => {
                if a.var.is_empty() {
                    out.push(format!("'{}' needs a property", a.act));
                } else if !vars.contains(a.var.as_str()) {
                    out.push(if special_var(&a.var).is_some() { format!("'{}' cannot be changed like a property", a.var) } else { format!("unknown property '{}'", a.var) });
                }
            }
            "event" if !valid_id(&a.var) => out.push(if a.var.is_empty() { "'event' needs the event's name".to_string() } else { format!("the event name '{}' is not usable (letters, digits and _ only)", a.var) }),
            "note" if a.text.is_empty() => out.push("'note' needs something to say".into()),
            _ => {}
        }
        out
    }

    /// Is this place shown as a 3D world to walk through?
    pub fn is_3d(&self, place: &str) -> bool {
        self.locales.get(place).map_or(self.render == "3d", |mode| mode == "3d")
    }
}

impl Script {
    /// Compile a document. Call `Doc::problems` first; unknown slots and
    /// the like are skipped here rather than reported.
    pub fn compile(doc: &Doc) -> Script {
        let mut cmds = Vec::new();
        let mut labels = HashMap::new();
        let mut scenes = Vec::new();
        let slot = |s: &str| SLOTS.iter().position(|x| *x == s);
        for scene in &doc.scenes {
            labels.entry(scene.label.clone()).or_insert(cmds.len());
            scenes.push((scene.label.clone(), cmds.len()));
            for item in &scene.items {
                cmds.push(match item.clone() {
                    Item::Say { who, text } => Cmd::Say { who, text },
                    Item::Bg { name } => Cmd::Bg(name),
                    Item::Music { track } => Cmd::Music(track),
                    Item::Time { at } => Cmd::Time(at),
                    Item::Pass { minutes } => Cmd::Pass(minutes),
                    Item::Event { name, on } => Cmd::Event(name, on),
                    Item::Give { from, to, thing, n } => Cmd::Give { from, to, thing, n },
                    Item::Copy { from, to, thing, n } => Cmd::Copy { from, to, thing, n },
                    Item::Grant { who, thing, n } => Cmd::Grant { who, thing, n },
                    Item::Trade { a, b, thing, n, thing2, n2 } => Cmd::Trade { a, b, thing, n, thing2, n2 },
                    Item::Show { who, expr, slot: s } => match slot(&s) {
                        Some(slot) => Cmd::Show { who, expr, slot },
                        None => continue,
                    },
                    Item::Hide { slot: s } => Cmd::Hide(slot(&s)),
                    Item::Add { var, n } => Cmd::Add(var, n),
                    Item::Set { var, n } => Cmd::Set(var, n),
                    Item::If { var, op, val, target } => Cmd::If(Cond { var, op, val }, target),
                    Item::Goto { target } => Cmd::Goto(target),
                    Item::Card { title, sub } => Cmd::Card(title, sub),
                    Item::End { title, text } => Cmd::End(title, text),
                    Item::Choice { options } => Cmd::Choice(options),
                    Item::Comment { .. } => continue,
                });
            }
        }
        let world = doc.scenes.iter().flat_map(|s| &s.items).filter_map(|i| if let Item::Bg { name } = i { Some(name.clone()) } else { None }).filter(|p| doc.is_3d(p)).collect();
        // a day is looked up in time order, however the file lists it
        let mut characters = doc.characters.clone();
        for c in &mut characters {
            c.schedule.sort_by_key(|stop| stop.at);
        }
        Script { title: doc.title.clone(), subtitle: doc.subtitle.clone(), cmds, labels, characters, vars: doc.vars.clone(), world, clock: doc.clock.clone(), things: doc.things.clone(), scenes, cheats: doc.cheats.clone() }
    }

    /// A fingerprint of what the story does (its commands and where its
    /// scenes start), so a save can tell whether it was made with this very
    /// story. Tidying the file's layout or moving scenes on the map leaves it alone.
    pub fn fingerprint(&self) -> u64 {
        let mut text = format!("{:?}", self.cmds);
        for (label, pc) in &self.scenes {
            text += &format!("\n{}={}", label, pc);
        }
        fnv(text.as_bytes())
    }

    /// A fingerprint of one command, to find the same line again in an edited story.
    pub fn cmd_print(&self, pc: usize) -> Option<u64> {
        self.cmds.get(pc).map(|c| fnv(format!("{:?}", c).as_bytes()))
    }

    /// The commands of a scene, as a range of indices (empty for a scene with none).
    pub fn scene_range(&self, label: &str) -> Option<std::ops::Range<usize>> {
        let i = self.scenes.iter().position(|(l, _)| l == label)?;
        let start = self.scenes[i].1;
        let end = self.scenes.get(i + 1).map_or(self.cmds.len(), |(_, pc)| *pc);
        Some(start..end)
    }

    /// The scene a command belongs to, and how far into it it is.
    pub fn label_at(&self, pc: usize) -> Option<(&str, usize)> {
        // (a scene with no commands starts where the next one does: the later one holds the command)
        self.scenes.iter().rev().find(|(_, start)| *start <= pc).map(|(l, start)| (l.as_str(), pc - start))
    }

    /// The command `offset` into a scene, kept within that scene.
    pub fn pc_of(&self, label: &str, offset: usize) -> Option<usize> {
        let r = self.scene_range(label)?;
        Some(if r.is_empty() { r.start } else { (r.start + offset).min(r.end - 1) })
    }

    /// Every event the story turns on or off, or tests.
    pub fn event_names(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        let mut tested = |c: &Cond| {
            if let Some(e) = c.var.strip_prefix("event.") {
                names.insert(e.to_string());
            }
        };
        for cmd in &self.cmds {
            match cmd {
                Cmd::If(c, _) => tested(c),
                Cmd::Choice(opts) => opts.iter().filter_map(|o| o.cond.as_ref()).for_each(&mut tested),
                _ => {}
            }
        }
        for c in &self.characters {
            c.interrupts.iter().for_each(|i| tested(&i.when));
            for g in &c.goals {
                g.when.iter().chain(&g.done).chain(&g.fail).for_each(&mut tested);
            }
        }
        names.extend(self.cmds.iter().filter_map(|c| if let Cmd::Event(name, _) = c { Some(name.clone()) } else { None }));
        // ... and those that goals and cheat codes start or end
        let actions = self.characters.iter().flat_map(|c| &c.goals).flat_map(|g| g.steps.iter().chain(&g.on_done).chain(&g.on_fail)).chain(self.cheats.iter().flat_map(|c| &c.effects));
        names.extend(actions.filter(|a| a.act == "event" && !a.var.is_empty()).map(|a| a.var.clone()));
        names
    }

    pub fn character(&self, id: &str) -> Option<&CharDef> {
        self.characters.iter().find(|c| c.id == id)
    }

    /// One character's goal, by its id.
    pub fn goal(&self, who: &str, id: &str) -> Option<&Goal> {
        self.character(who)?.goals.iter().find(|g| g.id == id)
    }

    /// Whether anyone has a goal (if nobody does, time passing has nothing to work on).
    pub fn has_goals(&self) -> bool {
        self.characters.iter().any(|c| !c.goals.is_empty())
    }

    pub fn var_def(&self, id: &str) -> Option<&VarDef> {
        self.vars.iter().find(|v| v.id == id)
    }
}

/// How far a character has got with one goal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoalState {
    /// 0 not finished, 1 succeeded, -1 failed (what `goal.<who>.<id>` reads).
    pub status: i32,
    /// They have taken it up (its `when` has held).
    pub taken: bool,
    /// The step being worked on; the number of steps once all are carried out.
    pub step: usize,
    /// Ticks left of a wait under way.
    pub left: Option<i32>,
    /// When the deadline falls, on the running clock (set when it is taken up).
    pub due: Option<i32>,
}

impl GoalState {
    /// As a save file keeps it: `status taken step left due`, `-` for none.
    pub fn save_text(&self) -> String {
        let opt = |v: Option<i32>| v.map_or("-".to_string(), |v| v.to_string());
        format!("{} {} {} {} {}", self.status, self.taken as i32, self.step, opt(self.left), opt(self.due))
    }

    /// The reverse of `save_text`.
    pub fn from_save_text(text: &str) -> Option<GoalState> {
        let w: Vec<&str> = text.split_whitespace().collect();
        let opt = |s: &str| if s == "-" { Some(None) } else { s.parse().ok().map(Some) };
        let [status, taken, step, left, due] = w[..] else { return None };
        Some(GoalState { status: status.parse::<i32>().ok()?.clamp(-1, 1), taken: taken == "1", step: step.parse().ok()?, left: opt(left)?, due: opt(due)? })
    }
}

/// Something about a goal for the game to tell the player (or keep in
/// the journal): drained with `Vm::take_goal_news`.
#[derive(Clone, Debug, PartialEq)]
pub struct GoalNews {
    pub who: String,
    pub goal: String,
    /// "taken", "done", "failed" or "note".
    pub kind: &'static str,
    /// The goal's label, or what a note says.
    pub text: String,
}

/// How many steps of one goal can be carried out in one tick of time.
const STEPS_PER_TICK: usize = 16;
/// News kept for a game that has not collected it (headless runs).
const NEWS_KEPT: usize = 256;

/// Program counter plus story variables, the clock, the events that are
/// on, the place the story is in, and how the characters' goals stand.
#[derive(Clone, Default)]
pub struct Vm {
    pub pc: usize,
    pub vars: HashMap<String, i32>,
    /// Minutes since midnight before the first day.
    pub clock: i32,
    pub events: BTreeSet<String>,
    pub place: String,
    /// A line has been spoken whose time has not yet been counted.
    spoke: bool,
    /// What each character has, where it differs from where they started: (who, thing) -> amount.
    pub holdings: BTreeMap<(String, String), i32>,
    /// What the last give, copy, grant or trade actually changed: (who, thing, by how much).
    pub changes: Vec<(String, String, i32)>,
    /// Whether the last give or trade was carried out (a trade is refused when either side cannot meet it).
    pub done: bool,
    /// How each character's goals stand, in cast and goal order.
    goals: Vec<Vec<GoalState>>,
    /// The goals have had their first look (done as the story starts, after any starting state is set).
    pub goals_begun: bool,
    news: Vec<GoalNews>,
}

impl Vm {
    /// A fresh run: every property at its declared starting value.
    pub fn new(s: &Script) -> Vm {
        Vm {
            pc: 0,
            vars: s.vars.iter().map(|v| (v.id.clone(), v.initial)).collect(),
            clock: s.clock.as_ref().map_or(0, |c| c.start),
            events: BTreeSet::new(),
            place: String::new(),
            spoke: false,
            holdings: BTreeMap::new(),
            changes: Vec::new(),
            done: false,
            goals: s.characters.iter().map(|c| vec![GoalState::default(); c.goals.len()]).collect(),
            goals_begun: false,
            news: Vec::new(),
        }
    }

    pub fn var(&self, name: &str) -> i32 {
        self.vars.get(name).copied().unwrap_or(0)
    }

    /// How much of a thing a character has now.
    pub fn has(&self, s: &Script, who: &str, thing: &str) -> i32 {
        if let Some(n) = self.holdings.get(&(who.to_string(), thing.to_string())) {
            return *n;
        }
        let Some(def) = s.things.iter().find(|t| t.id == thing) else { return 0 };
        def.fit(s.character(who).and_then(|c| c.holds.get(thing)).copied().unwrap_or(def.initial))
    }

    /// How much more of a thing a character could take: one piece of information at most, any amount of the rest.
    fn room(&self, s: &Script, who: &str, thing: &str) -> i32 {
        match s.things.iter().find(|t| t.id == thing) {
            Some(t) if t.kind == "info" => 1 - self.has(s, who, thing),
            _ => i32::MAX,
        }
    }

    /// Change what a character has by `by`, within what that kind of thing can be. Returns the change made.
    fn alter(&mut self, s: &Script, who: &str, thing: &str, by: i32) -> i32 {
        let Some(def) = s.things.iter().find(|t| t.id == thing) else { return 0 };
        if s.character(who).is_none() {
            return 0;
        }
        let before = self.has(s, who, thing);
        let after = def.fit(before.saturating_add(by));
        if after != before {
            self.holdings.insert((who.to_string(), thing.to_string()), after);
            self.changes.push((who.to_string(), thing.to_string(), after - before));
        }
        after - before
    }

    /// Carry out a give, copy, grant or trade. What changed is left in `changes`.
    fn exchange(&mut self, s: &Script, cmd: &Cmd) {
        self.changes.clear();
        self.done = false;
        let counted = |thing: &str| s.things.iter().find(|t| t.id == thing).map_or(false, |t| t.kind != "attribute");
        match cmd {
            Cmd::Give { from, to, thing, n } if from != to => {
                // nobody hands over more than they have (attributes are numbers about a person: those simply shift)
                // ... and nobody is handed what they cannot take: someone who knows a thing already cannot learn it again
                let n = if counted(thing) { (*n).min(self.has(s, from, thing)).min(self.room(s, to, thing)) } else { *n }.max(0);
                let taken = -self.alter(s, from, thing, -n);
                self.alter(s, to, thing, if counted(thing) { taken } else { n });
                self.done = n > 0;
            }
            Cmd::Copy { from, to, thing, n } if from != to => {
                let has = self.has(s, from, thing);
                if counted(thing) {
                    // as many as asked for (all of them, for 0), if there is one to copy from
                    if has > 0 {
                        self.alter(s, to, thing, if *n <= 0 { has } else { *n });
                    }
                } else {
                    // an attribute is matched: the pupil comes up to the teacher
                    let theirs = self.has(s, to, thing);
                    self.alter(s, to, thing, has.saturating_sub(theirs));
                }
            }
            Cmd::Grant { who, thing, n } => {
                self.alter(s, who, thing, *n);
            }
            Cmd::Trade { a, b, thing, n, thing2, n2 } if a != b => {
                // all or nothing: both must have what they offer
                let (n, n2) = ((*n).max(0), (*n2).max(0));
                let can = |vm: &Vm, from: &str, to: &str, thing: &str, n: i32| !counted(thing) || (vm.has(s, from, thing) >= n && vm.room(s, to, thing) >= n);
                if thing != thing2 && can(self, a, b, thing, n) && can(self, b, a, thing2, n2) {
                    self.done = true;
                    self.alter(s, a, thing, -n);
                    self.alter(s, b, thing, n);
                    self.alter(s, b, thing2, -n2);
                    self.alter(s, a, thing2, n2);
                }
            }
            _ => {}
        }
    }

    /// A property, or one of the special names (see `special_var`).
    pub fn value(&self, s: &Script, name: &str) -> i32 {
        if let Some(v) = self.vars.get(name) {
            return *v;
        }
        match special_var(name) {
            Some(("clock", _)) => self.clock.rem_euclid(DAY),
            Some(("day", _)) => self.clock.div_euclid(DAY) + 1,
            Some(("event", event)) => self.events.contains(event) as i32,
            Some(("@", who)) => {
                let place = name.split_once('.').map_or(self.place.as_str(), |(_, p)| p);
                (!place.is_empty() && self.where_is(s, who) == Some(place)) as i32
            }
            Some(("has", who)) => self.has(s, who, name.split_once('.').map_or("", |(_, t)| t)),
            Some(("goal", who)) => self.goal_status(s, who, name.rsplit_once('.').map_or("", |(_, id)| id)),
            _ => 0,
        }
    }

    pub fn test(&self, s: &Script, c: &Cond) -> bool {
        let v = self.value(s, &c.var);
        match c.op.as_str() {
            "==" => v == c.val,
            "!=" => v != c.val,
            ">=" => v >= c.val,
            "<=" => v <= c.val,
            ">" => v > c.val,
            _ => v < c.val,
        }
    }

    /// The place a character is in now: wherever a goal they are working
    /// on has taken them, else wherever the first interrupt that holds
    /// sends them, else wherever their schedule has them at this time of
    /// day. `None`: away, or a character who keeps no schedule.
    pub fn where_is<'a>(&self, s: &'a Script, who: &str) -> Option<&'a str> {
        let ci = s.characters.iter().position(|c| c.id == who)?;
        let c = &s.characters[ci];
        // (a goal's place is where its steps have got to, and an interrupt never depends on
        // where anyone is, so this cannot go round in circles)
        let place = match self.goal_place(s, ci).or_else(|| c.interrupts.iter().find(|i| !i.when.var.starts_with('@') && self.test(s, &i.when)).map(|i| i.place.as_str())) {
            Some(place) => place,
            None => {
                let now = self.clock.rem_euclid(DAY);
                // the latest entry at or before now; before the day's first, last night's
                c.schedule.iter().rev().find(|stop| stop.at <= now).or(c.schedule.last())?.place.as_str()
            }
        };
        Some(place).filter(|p| *p != AWAY)
    }

    /// Everyone whose schedule (or an interrupt) has them in this place now, in cast order.
    pub fn present<'a>(&self, s: &'a Script, place: &str) -> Vec<&'a str> {
        s.characters.iter().filter(|c| !place.is_empty() && self.where_is(s, &c.id) == Some(place)).map(|c| c.id.as_str()).collect()
    }

    // ------------------------------------------------- characters' goals

    fn goal_index(s: &Script, who: &str, id: &str) -> Option<(usize, usize)> {
        let ci = s.characters.iter().position(|c| c.id == who)?;
        Some((ci, s.characters[ci].goals.iter().position(|g| g.id == id)?))
    }

    fn state(&self, ci: usize, gi: usize) -> GoalState {
        self.goals.get(ci).and_then(|g| g.get(gi)).cloned().unwrap_or_default()
    }

    fn put(&mut self, s: &Script, ci: usize, gi: usize, st: GoalState) {
        // (a Vm made before the story had these goals grows to fit)
        if self.goals.len() < s.characters.len() {
            self.goals.resize(s.characters.len(), Vec::new());
        }
        let row = &mut self.goals[ci];
        if row.len() <= gi {
            row.resize(s.characters[ci].goals.len().max(gi + 1), GoalState::default());
        }
        row[gi] = st;
    }

    /// How one character's goal stands (a default, not taken up, if there is no such goal).
    pub fn goal_state(&self, s: &Script, who: &str, id: &str) -> GoalState {
        Vm::goal_index(s, who, id).map(|(ci, gi)| self.state(ci, gi)).unwrap_or_default()
    }

    /// Put a goal's state back as a save had it. False if there is no such goal.
    pub fn set_goal_state(&mut self, s: &Script, who: &str, id: &str, st: GoalState) -> bool {
        let Some((ci, gi)) = Vm::goal_index(s, who, id) else { return false };
        let steps = s.characters[ci].goals[gi].steps.len();
        self.put(s, ci, gi, GoalState { step: st.step.min(steps), ..st });
        true
    }

    /// 0 not done yet, 1 succeeded, -1 failed.
    pub fn goal_status(&self, s: &Script, who: &str, id: &str) -> i32 {
        self.goal_state(s, who, id).status
    }

    /// Mark a goal succeeded (1), failed (-1) or back to not yet taken up
    /// (0), without anything following from it: a starting state for a
    /// test run. False if there is no such goal.
    pub fn set_goal_status(&mut self, s: &Script, who: &str, id: &str, status: i32) -> bool {
        let st = match status.signum() {
            0 => GoalState::default(),
            n => GoalState { status: n, taken: true, ..self.goal_state(s, who, id) },
        };
        self.set_goal_state(s, who, id, st)
    }

    /// Bring a goal to an end now, success or failure, with what follows
    /// from it and the news of it (the console's finish and fail). False if
    /// there is no such goal or it has already ended.
    pub fn finish_goal(&mut self, s: &Script, who: &str, id: &str, success: bool) -> bool {
        let Some((ci, gi)) = Vm::goal_index(s, who, id) else { return false };
        if self.state(ci, gi).status != 0 {
            return false;
        }
        let kept = std::mem::take(&mut self.changes);
        self.finish(s, ci, gi, success);
        self.changes = kept;
        true
    }

    /// Everything about goals the player has not yet been told, oldest first.
    pub fn take_goal_news(&mut self) -> Vec<GoalNews> {
        std::mem::take(&mut self.news)
    }

    fn tell(&mut self, who: &str, goal: &str, kind: &'static str, text: &str) {
        if self.news.len() >= NEWS_KEPT {
            self.news.remove(0);
        }
        self.news.push(GoalNews { who: who.to_string(), goal: goal.to_string(), kind, text: text.to_string() });
    }

    /// Where a goal a character is working on has sent them: the last `go`
    /// among the steps carried out so far (not the one just reached, which has
    /// not happened yet), of the first such goal they have.
    fn goal_place<'a>(&self, s: &'a Script, ci: usize) -> Option<&'a str> {
        s.characters[ci].goals.iter().enumerate().find_map(|(gi, g)| {
            let st = self.goals.get(ci)?.get(gi)?;
            if !st.taken || st.status != 0 || g.steps.is_empty() {
                return None;
            }
            g.steps[..st.step.min(g.steps.len())].iter().rev().find(|a| a.act == "go").map(|a| a.place.as_str())
        })
    }

    /// Both are somewhere, and in the same place.
    fn together(&self, s: &Script, a: &str, b: &str) -> bool {
        a != b && self.where_is(s, a).is_some() && self.where_is(s, a) == self.where_is(s, b)
    }

    /// Carry out an action at once, for `who` (working on `goal`; both
    /// empty for a cheat code). False for a take or give that cannot be
    /// done yet (not in the same place, or not enough to hand over).
    fn act(&mut self, s: &Script, who: &str, goal: &str, a: &Action) -> bool {
        match a.act.as_str() {
            "take" | "give" => {
                let (from, to) = if a.act == "take" { (a.who.as_str(), who) } else { (who, a.who.as_str()) };
                if !self.together(s, from, to) || self.has(s, from, &a.thing) < a.n.max(1) {
                    return false;
                }
                // as in a scene's Give: no more than the other can take (someone who knows a
                // thing cannot learn it again). If they can take none, there is nothing to do:
                // the step is over, and the one who has it keeps it.
                let n = a.n.max(1).min(self.room(s, to, &a.thing));
                if n > 0 {
                    let moved = -self.alter(s, from, &a.thing, -n);
                    self.alter(s, to, &a.thing, moved);
                }
            }
            "grant" => {
                let to = if a.who.is_empty() { who } else { a.who.as_str() };
                self.alter(s, to, &a.thing, a.n);
            }
            "add" => {
                let v = self.vars.entry(a.var.clone()).or_insert(0);
                *v = v.saturating_add(a.n);
            }
            "set" => {
                self.vars.insert(a.var.clone(), a.n);
            }
            "event" if a.on => {
                self.events.insert(a.var.clone());
            }
            "event" => {
                self.events.remove(&a.var);
            }
            "note" => self.tell(who, goal, "note", &a.text),
            _ => {}
        }
        true
    }

    /// A goal ends: what follows from it is done, and the player is told.
    fn finish(&mut self, s: &Script, ci: usize, gi: usize, success: bool) {
        let (c, g) = (&s.characters[ci], &s.characters[ci].goals[gi]);
        let st = GoalState { status: if success { 1 } else { -1 }, taken: true, left: None, ..self.state(ci, gi) };
        self.put(s, ci, gi, st);
        for a in if success { &g.on_done } else { &g.on_fail } {
            self.act(s, &c.id, &g.id, a);
        }
        self.tell(&c.id, &g.id, if success { "done" } else { "failed" }, &g.label);
    }

    /// Has a goal succeeded: all its conditions hold, or with none, all its steps are carried out.
    fn achieved(&self, s: &Script, g: &Goal, st: &GoalState) -> bool {
        if g.done.is_empty() {
            st.step >= g.steps.len()
        } else {
            g.done.iter().all(|c| self.test(s, c))
        }
    }

    /// One tick of the story's time (a minute on the clock, or a line in a
    /// story without one): every character, in cast order, works on each
    /// of their goals in turn.
    fn tick(&mut self, s: &Script) {
        // (what a goal changes is not what the scene's last give or trade did)
        let kept = std::mem::take(&mut self.changes);
        for ci in 0..s.characters.len() {
            for gi in 0..s.characters[ci].goals.len() {
                self.tick_goal(s, ci, gi);
            }
        }
        self.changes = kept;
    }

    fn tick_goal(&mut self, s: &Script, ci: usize, gi: usize) {
        let (c, g) = (&s.characters[ci], &s.characters[ci].goals[gi]);
        let mut st = self.state(ci, gi);
        if st.status != 0 {
            return;
        }
        if !st.taken {
            if !g.when.as_ref().map_or(true, |w| self.test(s, w)) {
                return;
            }
            st.taken = true;
            // the deadline is the next time that hour comes round: today's, or tomorrow's if it has gone
            st.due = g.by.filter(|_| s.clock.is_some()).map(|by| {
                let today = self.clock - self.clock.rem_euclid(DAY);
                let due = today.saturating_add(by.rem_euclid(DAY));
                if due < self.clock { due.saturating_add(DAY) } else { due }
            });
            self.put(s, ci, gi, st.clone());
            self.tell(&c.id, &g.id, "taken", &g.label);
        }
        if g.fail.as_ref().map_or(false, |f| self.test(s, f)) || st.due.map_or(false, |due| self.clock > due) {
            return self.finish(s, ci, gi, false);
        }
        if !g.done.is_empty() && self.achieved(s, g, &st) {
            return self.finish(s, ci, gi, true);
        }
        for _ in 0..STEPS_PER_TICK {
            let Some(a) = g.steps.get(st.step) else { break };
            let carry_on = match a.act.as_str() {
                // they are there at once (where_is follows the step reached), and the move takes the rest of the tick
                "go" => {
                    st.step += 1;
                    false
                }
                "wait" => {
                    let left = match st.left {
                        None => a.n,
                        Some(left) => left - 1,
                    };
                    if left <= 0 {
                        st.left = None;
                        st.step += 1;
                    } else {
                        st.left = Some(left);
                    }
                    left <= 0
                }
                _ => {
                    // (the state is put back first: whether they are together depends on the step reached)
                    self.put(s, ci, gi, st.clone());
                    let done = self.act(s, &c.id, &g.id, a);
                    if done {
                        st.step += 1;
                    }
                    done
                }
            };
            self.put(s, ci, gi, st.clone());
            if !carry_on {
                break;
            }
        }
        if self.achieved(s, g, &st) {
            self.finish(s, ci, gi, true);
        }
    }

    /// Let time pass on the clock, minute by minute when anyone has a goal to work on.
    fn advance(&mut self, s: &Script, minutes: i32) {
        let minutes = minutes.max(0);
        if !s.has_goals() {
            self.clock = self.clock.saturating_add(minutes);
            return;
        }
        for _ in 0..minutes {
            self.clock = self.clock.saturating_add(1);
            self.tick(s);
        }
    }

    /// Let this many minutes pass (a week at most), with the goals worked on as they do.
    pub fn pass_time(&mut self, s: &Script, minutes: i32) {
        self.advance(s, minutes.clamp(0, 7 * DAY));
    }

    /// Move the clock forward to this time of day: tomorrow's, if today's has gone.
    pub fn time_to(&mut self, s: &Script, at: i32) {
        let ahead = (at.rem_euclid(DAY) - self.clock.rem_euclid(DAY)).rem_euclid(DAY);
        self.advance(s, ahead);
    }

    /// The goals' first look, before the first line: whoever has a goal
    /// from the start takes it up. (Done once, by `next`.)
    fn begin_goals(&mut self, s: &Script) {
        if !std::mem::replace(&mut self.goals_begun, true) && s.has_goals() {
            self.tick(s);
        }
    }

    /// Apply a cheat code the player typed (any case, spaces ignored).
    /// Returns what to tell them it did, or `None` if the story has no
    /// such code. What it changed hands is left in `changes`.
    pub fn apply_cheat(&mut self, s: &Script, typed: &str) -> Option<String> {
        let key = cheat_key(typed);
        let cheat = s.cheats.iter().find(|c| !key.is_empty() && cheat_key(&c.code) == key)?;
        self.changes.clear();
        for a in &cheat.effects {
            match a.act.as_str() {
                "time" => {
                    let kept = std::mem::take(&mut self.changes);
                    self.pass_time(s, a.n);
                    self.changes = kept;
                }
                // (a cheat code must say who is granted something)
                "grant" if a.who.is_empty() => {}
                _ => {
                    self.act(s, "", "", a);
                }
            }
        }
        Some(if cheat.label.is_empty() { cheat.code.clone() } else { cheat.label.clone() })
    }

    pub fn jump(&mut self, s: &Script, label: &str) {
        self.pc = s.labels.get(label).copied().unwrap_or(s.cmds.len());
    }

    /// Run control flow and return the next command the presentation layer
    /// must handle, with its index. `Add` is applied here and also returned
    /// so the game can announce it.
    pub fn next(&mut self, s: &Script) -> Option<(usize, Cmd)> {
        // the validator rejects jump loops, but never trust a story file with the CPU
        // talking takes time: the line just spoken is counted as the story moves on from it
        self.begin_goals(s);
        if std::mem::take(&mut self.spoke) {
            match &s.clock {
                Some(c) => self.advance(s, c.per_line.clamp(0, 120)),
                // with no clock, goals move on a line at a time
                None if s.has_goals() => self.tick(s),
                None => {}
            }
        }
        for _ in 0..100_000 {
            let i = self.pc;
            let cmd = s.cmds.get(i)?.clone();
            self.pc += 1;
            match &cmd {
                Cmd::Set(v, n) => {
                    self.vars.insert(v.clone(), *n);
                }
                Cmd::Add(v, n) => {
                    *self.vars.entry(v.clone()).or_insert(0) += n;
                    return Some((i, cmd));
                }
                // forward to that time of day: tomorrow's, if today's has gone
                Cmd::Time(at) => self.time_to(s, *at),
                // (a week at most at a time, and never past what the clock can hold)
                Cmd::Pass(minutes) => self.pass_time(s, *minutes),
                Cmd::Event(name, on) => {
                    if *on {
                        self.events.insert(name.clone());
                    } else {
                        self.events.remove(name);
                    }
                }
                Cmd::Give { .. } | Cmd::Copy { .. } | Cmd::Grant { .. } | Cmd::Trade { .. } => {
                    self.exchange(s, &cmd);
                    return Some((i, cmd));
                }
                Cmd::Bg(place) => {
                    self.place = place.clone();
                    return Some((i, cmd));
                }
                Cmd::Say { .. } => {
                    self.spoke = true;
                    return Some((i, cmd));
                }
                Cmd::If(c, l) => {
                    if self.test(s, c) {
                        self.jump(s, l);
                    }
                }
                Cmd::Goto(l) => self.jump(s, l),
                _ => return Some((i, cmd)),
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const STORY: &str = include_str!("../assets/story.txt");

    fn problems(doc: &Doc) -> Vec<Problem> {
        doc.problems(crate::art::EXPRS, crate::art::BACKGROUNDS, crate::art::SPRITES)
    }

    fn story() -> Doc {
        let (doc, errors) = Doc::parse(STORY);
        assert!(errors.is_empty(), "{:#?}", errors);
        doc
    }

    #[test]
    fn story_is_valid() {
        let p = problems(&story());
        assert!(p.is_empty(), "{:#?}", p);
    }

    fn explore(s: &Script, mut vm: Vm, endings: &mut BTreeSet<String>, paths: &mut usize) {
        for _ in 0..5000 {
            match vm.next(s) {
                None => panic!("script ran off the end without an ending"),
                Some((_, Cmd::End(title, _))) => {
                    endings.insert(title);
                    *paths += 1;
                    return;
                }
                Some((_, Cmd::Choice(opts))) => {
                    for o in opts.iter().filter(|o| o.cond.as_ref().map_or(true, |c| vm.test(s, c))) {
                        let mut branch = vm.clone();
                        branch.jump(s, &o.target);
                        explore(s, branch, endings, paths);
                    }
                    return;
                }
                _ => {}
            }
        }
        panic!("path did not terminate (loop in the story?)");
    }

    /// Play every possible combination of choices: each must reach an
    /// ending, and all five endings must be reachable.
    #[test]
    fn every_path_reaches_an_ending() {
        let s = Script::compile(&story());
        let mut vm = Vm::new(&s);
        vm.jump(&s, "start");
        let (mut endings, mut paths) = (BTreeSet::new(), 0);
        explore(&s, vm, &mut endings, &mut paths);
        println!("{} paths, endings: {:?}", paths, endings);
        assert_eq!(endings.len(), 5, "{:?}", endings);
    }

    #[test]
    fn text_round_trips() {
        let doc = story();
        let (again, errors) = Doc::parse(&doc.to_text());
        assert!(errors.is_empty(), "{:#?}", errors);
        assert_eq!(doc, again);
        // the file on disk is already in the editor's canonical form, so
        // saving from the editor does not reshuffle it
        assert_eq!(doc.to_text(), STORY);
    }

    #[test]
    fn json_round_trips() {
        let doc = story();
        let json = serde_json::to_string(&doc).unwrap();
        let mut back: Doc = serde_json::from_str(&json).unwrap();
        back.sanitize();
        assert_eq!(doc, back);
    }

    #[test]
    fn unparseable_lines_are_kept_and_reported() {
        let (doc, errors) = Doc::parse("*start\nthis is not a command\nn: Hello.\n- orphan => start\n");
        assert_eq!(errors.len(), 2);
        assert_eq!(doc.scenes[0].items.len(), 3);
        assert!(doc.to_text().contains("# UNPARSED: - orphan => start"));
        assert!(doc.to_text().contains("# UNPARSED: this is not a command"));
        assert!(problems(&doc).iter().any(|p| p.msg.contains("could not be understood")));
    }

    #[test]
    fn options_survive_notes_and_bad_lines_between_them() {
        let (doc, errors) = Doc::parse("*start\nchoice\n- A => start\n# why B\n- B => start\n-C => start\n- D => start\n");
        assert_eq!(errors.len(), 1);
        match &doc.scenes[0].items[0] {
            Item::Choice { options } => assert_eq!(options.iter().map(|o| o.text.as_str()).collect::<Vec<_>>(), ["A", "B", "D"]),
            other => panic!("{:?}", other),
        }
        let (orphan, errors) = Doc::parse("*start\nn: Hi.\n- lost => start\n");
        assert_eq!(errors.len(), 1);
        assert!(orphan.to_text().contains("# UNPARSED: - lost => start"));
    }

    #[test]
    fn incomplete_blocks_are_caught_before_saving() {
        let mut doc = story();
        doc.sanitize();
        assert!(doc.survives_text().is_ok());
        // an unwritten line of dialogue is fine
        doc.scenes[0].items.push(Item::Say { who: "p".into(), text: String::new() });
        assert!(doc.survives_text().is_ok());
        for bad in [
            Item::Add { var: String::new(), n: 1 },
            Item::Goto { target: String::new() },
            Item::Show { who: String::new(), expr: "neutral".into(), slot: "left".into() },
            Item::Choice { options: vec![Opt { cond: Some(Cond { var: String::new(), op: ">=".into(), val: 1 }), text: "A".into(), target: "start".into() }] },
        ] {
            let mut broken = doc.clone();
            broken.scenes[0].items.push(bad.clone());
            assert!(broken.survives_text().is_err(), "{:?}", bad);
        }
        // a note that looks like a position marker must not move the scene
        let mut tricky = doc.clone();
        tricky.scenes[0].items.insert(0, Item::Comment { text: "@pos 1 2".into() });
        tricky.sanitize();
        assert!(tricky.survives_text().is_ok());
    }

    #[test]
    fn silent_jump_loops_are_errors_and_cannot_hang() {
        let (doc, _) = Doc::parse("*start\nn: Hi.\ngoto hub\n*hub\nshow p smile left\ngoto hub\n");
        assert!(problems(&doc).iter().any(|p| p.level == "error" && p.msg.contains("hang")));
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        vm.jump(&s, "hub");
        vm.pc += 1; // past the show, into the bare loop
        let (looping, _) = Doc::parse("*start\ngoto start\n");
        let s2 = Script::compile(&looping);
        assert!(Vm::new(&s2).next(&s2).is_none());
        let _ = vm;
        // a loop through a line of dialogue is a legitimate story
        let (ok, _) = Doc::parse("*start\nn: Round again.\ngoto start\n");
        assert!(!problems(&ok).iter().any(|p| p.msg.contains("hang")));
    }

    #[test]
    fn chapters_round_trip_and_do_not_change_the_game() {
        let src = "chapter One | 10 20 | the opening\nchapter Empty\n*start\n# @chapter One\n# @pos 1 2\nn: Hi.\n*two\n# @chapter Two\nn: Bye.\nend Done | .\n*three\nn: x\n# @chapter Late\n";
        let (mut doc, errors) = Doc::parse(src);
        assert!(errors.is_empty());
        assert_eq!((doc.scenes[0].chapter.as_str(), doc.scenes[0].pos), ("One", Some((1.0, 2.0))));
        assert_eq!(doc.chapters[0], ChapterDef { name: "One".into(), pos: Some((10.0, 20.0)), note: "the opening".into() });
        // a marker anywhere else is only a note
        assert_eq!(doc.scenes[2].chapter, "");
        doc.sanitize();
        assert_eq!(doc.chapters.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["One", "Empty", "Two"]);
        assert!(doc.survives_text().is_ok());
        let plain = Doc::parse("*start\nn: Hi.\n*two\nn: Bye.\nend Done | .\n*three\nn: x\n").0;
        assert_eq!(Script::compile(&doc).cmds.len(), Script::compile(&plain).cmds.len() + 0);
        assert_eq!(Script::compile(&doc).labels, Script::compile(&plain).labels);
    }

    #[test]
    fn awkward_titles_and_chapter_lines_survive() {
        let (doc, errors) = Doc::parse("chapter Act One | the long night\nchapter Two | 5 6\nchapter Three | 1 2 | notes | more\n*start\nn: Hi.\nend X | y\n");
        assert!(errors.is_empty());
        assert_eq!((doc.chapters[0].note.as_str(), doc.chapters[0].pos), ("the long night", None));
        assert_eq!((doc.chapters[1].note.as_str(), doc.chapters[1].pos), ("", Some((5.0, 6.0))));
        assert_eq!(doc.chapters[2].note, "notes | more");
        let mut doc = doc;
        doc.subtitle = "What now |".into();
        doc.title = "T".into();
        doc.chapters[0].note = "ends with a pipe |".into();
        doc.header.push("@pos 3 4".into());
        doc.sanitize();
        assert!(doc.survives_text().is_ok(), "{:?}", doc.survives_text());
        assert_eq!(doc.subtitle, "What now");
    }

    #[test]
    fn rendering_is_chosen_for_the_story_and_for_single_places() {
        let src = "render 3d\nrender study 2d\n*start\nbg pantry\nn: a\nbg study\nn: b\nend Done\n";
        let (doc, errors) = Doc::parse(src);
        assert!(errors.is_empty(), "{:?}", errors);
        assert!(doc.is_3d("pantry") && !doc.is_3d("study") && doc.is_3d("ballroom"));
        let script = Script::compile(&doc);
        assert!(script.world.contains("pantry") && !script.world.contains("study"));
        // survives the text format, and the other way round: one place in 3D in a painted story
        let (again, _) = Doc::parse(&doc.to_text());
        assert_eq!(again, doc);
        let (mixed, _) = Doc::parse("render vista 3d\n*start\nbg vista\nend Done\n");
        assert!(mixed.is_3d("vista") && !mixed.is_3d("pantry") && mixed.to_text().contains("render vista 3d") && !mixed.to_text().contains("render 3d"));
        assert!(Doc::parse("render sideways\n*start\nend Done\n").1.len() == 1);
        // a place that does not exist is pointed out
        let (odd, _) = Doc::parse("render nowhere 3d\n*start\nend Done\n");
        assert!(problems(&odd).iter().any(|p| p.msg.contains("nowhere")));
        // and odd values from a hand-made file are dropped
        let mut loose = doc.clone();
        loose.render = "4d".into();
        loose.locales.insert("x y".into(), "3d".into());
        loose.locales.insert("dock".into(), "maybe".into());
        loose.sanitize();
        assert!(loose.render.is_empty() && loose.locales.len() == 1);
    }

    #[test]
    fn characters_keep_schedules_and_are_interrupted() {
        let src = include_str!("../assets/example_schedule.txt");
        let (doc, errors) = Doc::parse(src);
        assert!(errors.is_empty(), "{:?}", errors);
        assert!(problems(&doc).iter().all(|p| p.level != "error"), "{:?}", problems(&doc));
        // the text format keeps all of it
        let (again, _) = Doc::parse(&doc.to_text());
        assert_eq!(again, doc);
        doc.survives_text().unwrap();
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        let at = |vm: &mut Vm, text: &str| vm.clock = parse_time(text).unwrap();
        // through the day
        at(&mut vm, "08:00");
        assert_eq!((vm.where_is(&s, "p"), vm.where_is(&s, "q"), vm.where_is(&s, "c")), (Some("axis"), Some("pantry"), Some("pantry")));
        at(&mut vm, "08:20");
        assert_eq!(vm.where_is(&s, "q"), Some("dock"));
        at(&mut vm, "12:59");
        assert_eq!(vm.where_is(&s, "p"), Some("vista"));
        // before the day's first entry they are where last night left them; "away" is nowhere
        at(&mut vm, "04:00");
        assert_eq!((vm.where_is(&s, "p"), vm.where_is(&s, "c")), (Some("study"), None));
        assert_eq!(vm.where_is(&s, "m"), None, "no schedule, no place");
        // an event takes Cook out of the kitchen for as long as it lasts
        at(&mut vm, "10:00");
        vm.events.insert("fire".into());
        assert_eq!(vm.where_is(&s, "c"), Some("vista"));
        assert_eq!(vm.present(&s, "vista"), vec!["p", "c"]);
        vm.events.clear();
        assert_eq!(vm.where_is(&s, "c"), Some("pantry"));
        // so does a property passing a mark
        vm.vars.insert("alarm".into(), 2);
        assert_eq!(vm.where_is(&s, "q"), Some("study"));
        // conditions can ask the clock, the day, an event, and who is where
        vm.place = "vista".into();
        let holds = |vm: &Vm, text: &str| vm.test(&s, &parse_cond(&text.split_whitespace().collect::<Vec<_>>()).unwrap());
        assert!(holds(&vm, "clock >= 09:30") && holds(&vm, "clock == 600") && holds(&vm, "day == 1") && holds(&vm, "event.fire == 0"));
        assert!(holds(&vm, "@p == 1") && holds(&vm, "@q == 0") && holds(&vm, "@q.study == 1") && holds(&vm, "@m == 0"));
        // 'time' moves forward to that time of day, tomorrow's if need be; lines take time
        let (short, _) = Doc::parse("clock 23:00 | 10\n*start\nn: a\ntime 06:00\nn: b\npass 30\nn: c\nend Done\n");
        let s2 = Script::compile(&short);
        let mut vm = Vm::new(&s2);
        let mut seen = Vec::new();
        while let Some((_, cmd)) = vm.next(&s2) {
            if matches!(cmd, Cmd::Say { .. }) {
                seen.push((vm.value(&s2, "day"), time_text(vm.clock)));
            }
            if matches!(cmd, Cmd::End(..)) {
                break;
            }
        }
        assert_eq!(seen, vec![(1, "23:00".to_string()), (2, "06:00".to_string()), (2, "06:40".to_string())]);
        // what can go wrong is said
        let bad = "character p | P | #fff | p\nschedule p | 09:00 nowhere\ninterrupt p | @p == 1 | study\ninterrupt p | nope >= 1 | study\n*start\ntime 09:00\nif @x == 1 goto start\nend Done\n";
        let (doc, errors) = Doc::parse(bad);
        assert!(errors.is_empty(), "{:?}", errors);
        let found: Vec<String> = problems(&doc).into_iter().map(|p| p.msg).collect();
        for want in ["keeps no clock", "'nowhere'", "depends on where someone is", "unknown property 'nope'", "who is not a character"] {
            assert!(found.iter().any(|m| m.contains(want)), "missing '{}' in {:?}", want, found);
        }
        // a day for someone not yet introduced is kept as a note, not dropped
        let (orphan, errors) = Doc::parse("schedule ghost | 09:00 study\n*start\nend Done\n");
        assert!(errors.len() == 1 && orphan.to_text().contains("UNPARSED: schedule ghost | 09:00 study"));
        // a day is read in time order however it is written, across lines and uneven spacing
        let (loose, errors) = Doc::parse("character p | P | #fff | p\nclock 13:00\nschedule p | 12:00   vista   fencing hard | 07:00\taxis\nschedule p | 09:00 study\n*start\nend Done\n");
        assert!(errors.is_empty(), "{:?}", errors);
        let s3 = Script::compile(&loose);
        let mut vm = Vm::new(&s3);
        assert_eq!(vm.where_is(&s3, "p"), Some("vista"));
        assert_eq!(loose.characters[0].schedule[0].note, "fencing hard");
        vm.clock = 8 * 60;
        assert_eq!(vm.where_is(&s3, "p"), Some("axis"));
        // the clock and events are not properties to add to; and time cannot run away
        let (wrong, _) = Doc::parse("clock 08:00\n*start\nset clock 5\nadd event.fire 1\nend Done\n");
        let found: Vec<String> = problems(&wrong).into_iter().map(|p| p.msg).collect();
        assert_eq!(found.iter().filter(|m| m.contains("cannot be changed like a property")).count(), 2, "{:?}", found);
        let (far, _) = Doc::parse("clock 08:00\n*start\npass 2000000000\npass 2000000000\ntime 07:00\nn: later\nend Done\n");
        let s4 = Script::compile(&far);
        let mut vm = Vm::new(&s4);
        while let Some((_, cmd)) = vm.next(&s4) {
            if matches!(cmd, Cmd::End(..)) {
                break;
            }
        }
        assert_eq!((vm.value(&s4, "day"), vm.value(&s4, "clock")), (16, 7 * 60));
        assert!(Doc::parse("character p | P\nschedule p | 25:00 study\n*start\nend Done\n").1.len() == 1);
    }

    #[test]
    fn characters_have_attributes_items_and_information_to_exchange() {
        let (doc, errors) = Doc::parse(include_str!("../assets/example_holdings.txt"));
        assert!(errors.is_empty(), "{:?}", errors);
        assert!(problems(&doc).iter().all(|p| p.level != "error"), "{:?}", problems(&doc));
        let (again, _) = Doc::parse(&doc.to_text());
        assert_eq!(again, doc);
        doc.survives_text().unwrap();
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        // where everyone starts: their own amounts, else the thing's
        assert_eq!((vm.has(&s, "m", "coin"), vm.has(&s, "q", "coin"), vm.has(&s, "q", "key"), vm.has(&s, "q", "nerve"), vm.has(&s, "p", "nerve")), (5, 0, 1, 3, 1));
        assert_eq!(vm.value(&s, "q.canvas"), 1);
        let run = |vm: &mut Vm, text: &str| {
            let (d, e) = Doc::parse(&format!("{}\n*x\n{}\nend X\n", doc.to_text().split("*start").next().unwrap(), text));
            assert!(e.is_empty(), "{:?}", e);
            let sx = Script::compile(&d);
            vm.pc = sx.labels["x"];
            while let Some((_, cmd)) = vm.next(&sx) {
                if matches!(cmd, Cmd::End(..)) {
                    break;
                }
            }
            vm.changes.clone()
        };
        // giving moves it: no more than they have
        run(&mut vm, "give m c coin 2");
        assert_eq!((vm.has(&s, "m", "coin"), vm.has(&s, "c", "coin")), (3, 4));
        run(&mut vm, "give m c coin 99");
        assert_eq!((vm.has(&s, "m", "coin"), vm.has(&s, "c", "coin")), (0, 7));
        assert!(run(&mut vm, "give m c coin 1").is_empty(), "nothing left to give");
        // copying leaves the original: information spreads, and is known or not
        run(&mut vm, "copy q m canvas\ncopy q p canvas\ncopy q m canvas");
        assert_eq!((vm.has(&s, "q", "canvas"), vm.has(&s, "m", "canvas"), vm.has(&s, "p", "canvas")), (1, 1, 1));
        assert!(run(&mut vm, "copy c p canvas").is_empty(), "Cook cannot tell what Cook does not know");
        // an item copied is another one made; an attribute copied is matched
        run(&mut vm, "copy q p key 2\ncopy q p nerve");
        assert_eq!((vm.has(&s, "q", "key"), vm.has(&s, "p", "key"), vm.has(&s, "p", "nerve"), vm.has(&s, "q", "nerve")), (1, 2, 3, 3));
        // information given away is forgotten by the giver
        run(&mut vm, "give q c canvas");
        assert_eq!((vm.has(&s, "q", "canvas"), vm.has(&s, "c", "canvas")), (0, 1));
        // a trade happens whole or not at all
        assert!(run(&mut vm, "trade m q coin 3 for key 1").is_empty(), "Marlowe has no coins left");
        run(&mut vm, "grant m coin 4\ntrade m q coin 3 for key 1");
        assert_eq!((vm.has(&s, "m", "coin"), vm.has(&s, "q", "coin"), vm.has(&s, "m", "key"), vm.has(&s, "q", "key")), (1, 3, 1, 0));
        // items never go below none; attributes are plain numbers
        run(&mut vm, "grant m coin -10\ngrant m nerve -4");
        assert_eq!((vm.has(&s, "m", "coin"), vm.has(&s, "m", "nerve")), (0, -3));
        // nobody is told what they already know: the teller keeps it, and a trade for it is refused
        let mut vm2 = Vm::new(&s);
        run(&mut vm2, "copy q m canvas\ngive q m canvas");
        assert_eq!((vm2.has(&s, "q", "canvas"), vm2.has(&s, "m", "canvas")), (1, 1));
        assert!(run(&mut vm2, "trade m q coin 3 for canvas 1").is_empty() && !vm2.done && vm2.has(&s, "m", "coin") == 5);
        run(&mut vm2, "grant m nerve 2147483646\ngrant q nerve -5\ncopy m q nerve");
        assert_eq!(vm2.has(&s, "q", "nerve"), 2147483645, "far apart, and no overflow");
        // conditions and interrupts can ask
        let holds = |vm: &Vm, text: &str| vm.test(&s, &parse_cond(&text.split_whitespace().collect::<Vec<_>>()).unwrap());
        assert!(holds(&vm, "m.key >= 1") && holds(&vm, "q.key == 0") && holds(&vm, "c.canvas == 1") && holds(&vm, "p.nerve > 2"));
        // what can go wrong is said
        let bad = "character p | P\nitem key | Key\nitem key | Other\nholds p | sword 2\n*start\ngive p x key\ngive p p key\ngrant p crown 1\ntrade p p key 1 for key -1\nif p.crown >= 1 goto start\nif z.key >= 1 goto start\nend Done\n";
        let (doc, errors) = Doc::parse(bad);
        assert!(errors.is_empty(), "{:?}", errors);
        let found: Vec<String> = problems(&doc).into_iter().map(|p| p.msg).collect();
        for want in ["share the id 'key'", "starts with 'sword'", "unknown character 'x'", "the two characters are the same", "'crown'", "less than nothing", "who is not a character", "names something that is not"] {
            assert!(found.iter().any(|m| m.contains(want)), "missing '{}' in {:?}", want, found);
        }
        assert!(Doc::parse("holds ghost | key\n*start\nend Done\n").0.to_text().contains("UNPARSED: holds ghost | key"));
    }

    #[test]
    fn characters_can_have_3d_models() {
        let src = "character p | P | #fff | p\ncharacter q | Q | #fff | q\ncharacter c | C\nmodel p | figure\nmodel q | quince.glb | 1.5\n*start\nend Done\n";
        let (doc, errors) = Doc::parse(src);
        assert!(errors.is_empty(), "{:?}", errors);
        assert_eq!((doc.characters[0].model.as_str(), doc.characters[1].model.as_str(), doc.characters[1].model_scale, doc.characters[2].model.as_str()), ("figure", "quince.glb", 1.5, ""));
        let (again, _) = Doc::parse(&doc.to_text());
        assert_eq!(again, doc);
        doc.survives_text().unwrap();
        // a model that is not one is said, and cleaned away from a hand-made file
        let (bad, _) = Doc::parse("character p | P\nmodel p | ../../x.exe\n*start\nend Done\n");
        assert!(problems(&bad).iter().any(|p| p.msg.contains("3D model")));
        // ... and stays to be pointed out when the editor tidies the story
        let mut loose = bad.clone();
        loose.sanitize();
        assert!(problems(&loose).iter().any(|p| p.msg.contains("3D model")));
        assert!(Doc::parse("model ghost | figure\n*start\nend Done\n").0.to_text().contains("UNPARSED: model ghost | figure"));
    }

    #[test]
    fn music_tracks_round_trip_and_are_checked() {
        let src = "track calm | Calm Morning | 45 | soft harp, slow strings\ntrack war | | | \n*start\nmusic calm\nn: Hi.\nmusic off\nmusic nope\nend X | y\n";
        let (mut doc, errors) = Doc::parse(src);
        assert!(errors.is_empty(), "{:?}", errors);
        assert_eq!(doc.tracks[0], TrackDef { id: "calm".into(), title: "Calm Morning".into(), seconds: 45, prompt: "soft harp, slow strings".into() });
        assert_eq!(doc.scenes[0].items[2], Item::Music { track: String::new() });
        assert!(problems(&doc).iter().any(|p| p.msg.contains("unknown music track 'nope'")));
        doc.tracks[1].prompt = "drums | brass |".into();
        doc.sanitize();
        assert!(doc.survives_text().is_ok(), "{:?}", doc.survives_text());
        let cmds = Script::compile(&doc).cmds;
        assert!(matches!(&cmds[0], Cmd::Music(t) if t == "calm") && matches!(&cmds[2], Cmd::Music(t) if t.is_empty()));
    }

    #[test]
    fn problems_are_found() {
        let src = "character p | Perry | #ffffff | p\nvar peace | Detente | 0 | meter=7 good\n*start\nx: Who am I?\nshow p grin left\nadd nope 1\nbg nowhere\nchoice\n- [peace >= 1] Only this => gone\n*start\n*orphan\nn: Alone.\n";
        let (doc, errors) = Doc::parse(src);
        assert!(errors.is_empty());
        let msgs: Vec<String> = problems(&doc).into_iter().map(|p| p.msg).collect();
        for want in ["unknown speaker 'x'", "unknown expression 'grin'", "unknown property 'nope'", "unknown background 'nowhere'", "without a condition", "'gone', which does not exist", "two scenes are called 'start'", "nothing leads to this scene", "runs off the end"] {
            assert!(msgs.iter().any(|m| m.contains(want)), "missing: {} in {:#?}", want, msgs);
        }
    }

    #[test]
    fn sanitize_keeps_text_on_one_line_and_parseable() {
        let mut doc = story();
        doc.scenes[0].items.push(Item::Say { who: "n".into(), text: "two\nlines".into() });
        doc.scenes[0].items.push(Item::Choice { options: vec![Opt { cond: None, text: "[odd] a => b".into(), target: "start".into() }] });
        doc.characters[0].name = "A | B".into();
        doc.sanitize();
        let (again, errors) = Doc::parse(&doc.to_text());
        assert!(errors.is_empty(), "{:#?}", errors);
        assert_eq!(doc, again);
    }

    #[test]
    fn properties_start_at_their_declared_values() {
        let (doc, _) = Doc::parse("var gold | Gold | 5 | good\n*start\nadd gold 2\nn: Hi.\n");
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        vm.jump(&s, "start");
        vm.next(&s);
        assert_eq!(vm.var("gold"), 7);
    }

    #[test]
    fn a_command_is_found_by_scene_and_offset() {
        let (doc, errors) = Doc::parse("*a\nn: one\nn: two\n*empty\n*b\nn: three\nchoice\n- [event.alarm == 1] Go => a\n- Stay => b\nevent bell\n");
        assert!(errors.is_empty(), "{:?}", errors);
        let s = Script::compile(&doc);
        assert_eq!(s.label_at(0), Some(("a", 0)));
        assert_eq!(s.label_at(1), Some(("a", 1)));
        // an empty scene holds nothing: the command belongs to the scene after it
        assert_eq!(s.label_at(2), Some(("b", 0)));
        assert_eq!(s.pc_of("a", 1), Some(1));
        assert_eq!(s.pc_of("a", 9), Some(1));
        assert_eq!(s.pc_of("b", 1), Some(3));
        assert_eq!(s.pc_of("gone", 0), None);
        assert_eq!(s.scene_range("empty"), Some(2..2));
        assert_eq!(s.event_names().into_iter().collect::<Vec<_>>(), ["alarm", "bell"]);
        // the fingerprint follows what the story does, not how it is laid out
        let (spaced, _) = Doc::parse("*a\n\nn: one\nn: two\n*empty\n*b\nn: three\nchoice\n- [event.alarm == 1] Go => a\n- Stay => b\nevent bell\n");
        assert_eq!(Script::compile(&spaced).fingerprint(), s.fingerprint());
        let (changed, _) = Doc::parse("*a\nn: one!\n");
        assert_ne!(Script::compile(&changed).fingerprint(), s.fingerprint());
        assert_eq!(Script::compile(&changed).cmd_print(9), None);
    }

    /// A small household for the goal tests: Quince keeps the dock, Cook the
    /// pantry (until nine, then away), the Young Master the axis.
    fn household(goals: &str) -> (Doc, Script) {
        let src = format!(
            "character m | Marlowe | #96e6a0 | -\ncharacter p | Peregrine | #c8b4ff | p\ncharacter q | Quince | #ffd27f | q\ncharacter c | Cook | #ffb070 | c\n\
             item key | Key\ninfo secret | A secret\nholds c | key 2\nclock 08:00 | 1\n\
             schedule p | 07:00 axis\nschedule q | 06:00 dock\nschedule c | 05:00 pantry | 09:00 away\n{}\n\
             var trust | Trust | 0 | good\n*start\nbg pantry\nn: One.\nn: Two.\nend Done\n",
            goals
        );
        let (doc, errors) = Doc::parse(&src);
        assert!(errors.is_empty(), "{:?}", errors);
        let errs: Vec<Problem> = problems(&doc).into_iter().filter(|p| p.level == "error").collect();
        assert!(errs.is_empty(), "{:#?}", errs);
        let s = Script::compile(&doc);
        (doc, s)
    }

    /// A fresh run with the goals' first look taken, as the game's first line would.
    fn begun(s: &Script) -> Vm {
        let mut vm = Vm::new(s);
        vm.begin_goals(s);
        vm
    }

    fn kinds(news: &[GoalNews]) -> Vec<String> {
        news.iter().map(|n| format!("{} {} {}", n.who, n.goal, n.kind)).collect()
    }

    #[test]
    fn goals_and_cheats_round_trip_through_text_and_json() {
        let (doc, errors) = Doc::parse(include_str!("../assets/example_goals.txt"));
        assert!(errors.is_empty(), "{:?}", errors);
        assert!(problems(&doc).iter().all(|p| p.level != "error"), "{:#?}", problems(&doc));
        let q = &doc.characters[2];
        assert_eq!(q.goals.len(), 2);
        let find = &q.goals[0];
        assert_eq!((find.id.as_str(), find.label.as_str(), find.by, find.hidden), ("find_key", "Find the cellar key", Some(12 * 60), false));
        assert_eq!(find.done, vec![Cond { var: "q.key".into(), op: ">=".into(), val: 1 }]);
        assert_eq!(find.steps[2], Action { act: "take".into(), thing: "key".into(), n: 1, who: "c".into(), ..Action::default() });
        assert_eq!(find.on_done[1], Action { act: "event".into(), var: "key_found".into(), on: true, ..Action::default() });
        assert!(doc.characters[3].goals[0].hidden);
        assert_eq!(doc.cheats[0], CheatDef { code: "ROSEBUD".into(), label: "Every key in the house".into(), effects: vec![
            Action { act: "grant".into(), thing: "key".into(), n: 5, who: "m".into(), ..Action::default() },
            Action { act: "add".into(), var: "trust".into(), n: 3, ..Action::default() },
        ] });
        let (again, errors) = Doc::parse(&doc.to_text());
        assert!(errors.is_empty(), "{:?}", errors);
        assert_eq!(again, doc);
        doc.survives_text().unwrap();
        // the editor's JSON: an action's kind is "do"
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains(r#""do":"take""#), "{}", json);
        let mut back: Doc = serde_json::from_str(&json).unwrap();
        back.sanitize();
        assert_eq!(back, doc);
        // a goal written by hand: every part, in any order, and several conditions for success
        let (hand, errors) = Doc::parse("character q | Q\ngoal q a | Do it | hidden | by 7:05 | done x >= 1 | when event alarm | done y == 2 | fail event.dawn == 1\nstep q a | grant key 1 to p\nstep q a | event alarm off\nstep q a | note Words,  spaced | out\non q a fail | set x 3\non q a fail | add y -1\n*start\nend X\n");
        assert_eq!(errors.len(), 1, "the note's '|' starts another part: {:?}", errors);
        let g = &hand.characters[0].goals[0];
        assert_eq!((g.hidden, g.by, g.done.len(), g.when.as_ref().unwrap().var.as_str()), (true, Some(425), 2, "event.alarm"));
        assert_eq!(g.on_fail.len(), 2);
        assert_eq!(g.steps.len(), 2);
        // ... and the editor's leftovers from another kind of action are cleared, and a note kept to one line
        let mut tidy = doc.clone();
        tidy.characters[2].goals[0].steps[1].n = 7;
        tidy.characters[2].goals[0].steps[1].thing = "key".into();
        tidy.characters[2].goals[0].steps[0].text = "Asking | after\nthe key ".into();
        tidy.cheats[1].effects[0].var = "trust".into();
        tidy.sanitize();
        tidy.survives_text().unwrap();
        assert_eq!(tidy.characters[2].goals[0].steps[1], Action { act: "go".into(), place: "pantry".into(), ..Action::default() });
        assert_eq!(tidy.characters[2].goals[0].steps[0].text, "Asking / after the key");
        // what is incomplete cannot be saved
        for broken in [
            |d: &mut Doc| d.characters[2].goals[0].steps[1].place.clear(),
            |d: &mut Doc| d.characters[2].goals[0].done[0].var.clear(),
            |d: &mut Doc| d.characters[2].goals[0].steps[0].act = "dance".into(),
            |d: &mut Doc| d.characters[2].goals[0].id.clear(),
            |d: &mut Doc| d.cheats[0].code.clear(),
        ] {
            let mut d = doc.clone();
            broken(&mut d);
            d.sanitize();
            assert!(d.survives_text().is_err());
        }
        // a step for a goal nobody has declared is kept as a note
        let (orphan, errors) = Doc::parse("character q | Q\nstep q nothing | wait 5\ngoal ghost x | X\n*start\nend X\n");
        assert_eq!(errors.len(), 2, "{:?}", errors);
        assert!(orphan.to_text().contains("# UNPARSED: step q nothing | wait 5") && orphan.to_text().contains("# UNPARSED: goal ghost x | X"));
        // bad lines say what is wrong
        for bad in ["goal q | X", "goal q a | X | soon", "goal q a | X | by noon", "step q a | go", "step q a | take key from m", "on q a later | add x 1", "cheat  | x", "cheat X | y | go pantry 2"] {
            assert_eq!(Doc::parse(&format!("character q | Q\ngoal q a | A\n{}\n*start\nend X\n", bad)).1.len(), 1, "{}", bad);
        }
    }

    #[test]
    fn goal_problems_are_found() {
        let src = "character q | Q | #ffffff | q\ncharacter p | P\nitem key | Key\nvar trust | Trust\n\
                   goal q a | A | by 10:00 | done z.key >= 1 | when nope >= 1\n\
                   step q a | go nowhere\nstep q a | take crown 1 from x\nstep q a | give key 0 to q\nstep q a | add clock 1\nstep q a | set bogus 1\nstep q a | event bad-name on\nstep q a | time 5\nstep q a | wait 0\n\
                   on q a done | go dock\n\
                   goal q a |\ngoal q b c |\ngoal p e | E | when goal.q.zz == 1 | done goal.x.a == 1\n\
                   cheat rose bud | R | grant key 1 | go dock\ncheat ROSEBUD | again\n\
                   *start\nif goal.q.a == 1 goto start\nif goal.q.missing == 1 goto start\nend X\n";
        let (mut doc, errors) = Doc::parse(src);
        assert_eq!(errors.len(), 1, "a goal line that cannot be read: {:?}", errors);
        // (what the text cannot hold, a document from the editor can)
        doc.characters[0].goals[0].fail = Some(Cond { var: "clock".into(), op: "~".into(), val: 3 });
        doc.characters[0].goals.push(Goal { id: "a".into(), ..Goal::default() });
        doc.characters[0].goals.push(Goal { id: "bad id".into(), label: "B".into(), steps: vec![Action { act: "note".into(), ..Action::default() }, Action::default(), Action { act: "go".into(), ..Action::default() }], ..Goal::default() });
        doc.cheats.push(CheatDef { code: "  ".into(), ..CheatDef::default() });
        let found: Vec<String> = problems(&doc).into_iter().map(|p| p.msg).collect();
        for want in [
            "q's goal 'a' has a deadline but the story keeps no clock",
            "asks what 'z' has",
            "unknown property 'nope'",
            "unknown comparison '~'",
            "names a place that does not exist: 'nowhere'",
            "unknown attribute, item or information 'crown'",
            "unknown character 'x'",
            "these are the same",
            "an amount of at least 1",
            "'clock' cannot be changed like a property",
            "unknown property 'bogus'",
            "the event name 'bad-name' is not usable",
            "'time' cannot be done here",
            "'wait' needs a number",
            "when it succeeds 1: 'go' cannot be done here",
            "q has two goals called 'a'",
            "whose id 'bad id' is not usable",
            "'note' needs something to say",
            "'go' needs a place",
            "no action is chosen",
            "'goal.q.zz' names a goal that q does not have",
            "a goal of 'x', who is not a character",
            "'goal.q.missing' names a goal that q does not have",
            "two cheat codes are the same: 'ROSEBUD'",
            "'grant' needs a character",
            "cheat code 'rose bud', effect 2: 'go' cannot be done here",
            "a cheat code is empty",
            "no label to show the player",
            "succeeds as soon as it is taken up",
        ] {
            assert!(found.iter().any(|m| m.contains(want)), "missing '{}' in {:#?}", want, found);
        }
        assert!(!found.iter().any(|m| m.contains("goal.q.a")), "a goal that exists can be asked after: {:#?}", found);
        // a deadline is fine with a clock, a goal may ask where someone is, and a cheat may move the clock
        let (_, s) = household("goal q a | A | by 10:00 | when @c.pantry == 1 | done q.key >= 1\nstep q a | go pantry\ncheat late | Later | time 60");
        assert!(s.goal("q", "a").is_some() && s.goal("q", "b").is_none());
    }

    #[test]
    fn going_somewhere_overrides_the_schedule_while_the_goal_lasts() {
        let (_, s) = household("goal q visit | Visit the pantry\nstep q visit | wait 2\nstep q visit | go pantry\nstep q visit | wait 5\nstep q visit | go away\nstep q visit | wait 5");
        let mut vm = begun(&s);
        assert_eq!(vm.where_is(&s, "q"), Some("dock"), "waiting first, still at the dock");
        assert_eq!(kinds(&vm.take_goal_news()), ["q visit taken"]);
        vm.pass_time(&s, 2);
        assert_eq!(vm.where_is(&s, "q"), Some("pantry"));
        assert_eq!(vm.present(&s, "pantry"), vec!["q", "c"]);
        vm.place = "pantry".into();
        assert!(vm.test(&s, &Cond { var: "@q".into(), op: "==".into(), val: 1 }) && vm.test(&s, &Cond { var: "@q.pantry".into(), op: "==".into(), val: 1 }));
        vm.pass_time(&s, 6);
        assert_eq!(vm.where_is(&s, "q"), None, "gone away");
        assert_eq!(vm.goal_status(&s, "q", "visit"), 0);
        // (a move takes its tick, so what follows it starts on the next)
        vm.pass_time(&s, 6);
        // the steps are carried out, so it has succeeded, and they are back to their day
        assert_eq!(vm.goal_status(&s, "q", "visit"), 1);
        assert_eq!(vm.value(&s, "goal.q.visit"), 1);
        assert_eq!(vm.where_is(&s, "q"), Some("dock"));
        assert_eq!(kinds(&vm.take_goal_news()), ["q visit done"]);
        // someone with no schedule is somewhere only while a goal takes them
        let (_, s) = household("goal m look | Look around\nstep m look | go study\nstep m look | wait 3");
        let mut vm = Vm::new(&s);
        assert_eq!(vm.where_is(&s, "m"), None);
        vm.begin_goals(&s);
        assert_eq!(vm.where_is(&s, "m"), Some("study"));
        vm.pass_time(&s, 4);
        assert_eq!(vm.where_is(&s, "m"), None);
    }

    #[test]
    fn two_moves_in_a_row_go_to_each_place_in_turn() {
        // the first place is not skipped: Cook, who looks for Quince in the pantry, sees them there
        let (_, s) = household("goal q path | Walk\nstep q path | go pantry\nstep q path | go axis\nstep q path | wait 100\ngoal c spot | Spot | when @q.pantry == 1\nstep c spot | note seen");
        let mut vm = begun(&s);
        assert_eq!(vm.where_is(&s, "q"), Some("pantry"), "first the pantry");
        assert_eq!(vm.goal_state(&s, "c", "spot").taken, true, "where Cook sees them");
        vm.pass_time(&s, 1);
        assert_eq!(vm.where_is(&s, "q"), Some("axis"), "then the axis");
    }

    #[test]
    fn what_someone_already_knows_is_not_taken_from_another() {
        // Quince already knows the secret: taking it from Cook moves nothing, and Cook keeps it
        let (_, s) = household("holds q | secret 1\nholds c | secret 1\ngoal q learn | Learn\nstep q learn | go pantry\nstep q learn | take secret 1 from c");
        let mut vm = begun(&s);
        vm.pass_time(&s, 3);
        assert_eq!((vm.has(&s, "c", "secret"), vm.has(&s, "q", "secret")), (1, 1));
        assert_eq!(vm.goal_status(&s, "q", "learn"), 1, "the step is over: there was nothing to take");
    }

    #[test]
    fn a_goal_line_gives_when_fail_and_by_once() {
        for twice in ["when trust >= 1 | when trust >= 2", "fail trust >= 1 | fail trust >= 2", "by 10:00 | by 11:00"] {
            let (_, errors) = Doc::parse(&format!("character q | Quince | #ffd27f | q\ngoal q g | Label | {}\n", twice));
            assert!(errors.iter().any(|e| e.contains("one '")), "{}: {:?}", twice, errors);
        }
        let (_, errors) = Doc::parse("character q | Quince | #ffd27f | q\nvar trust | Trust | 0\ngoal q g | Label | done trust >= 1 | done trust <= 5\n");
        assert!(errors.is_empty(), "done may come more than once: {:?}", errors);
    }

    #[test]
    fn taking_and_giving_wait_until_they_can() {
        // Quince must find Cook in the pantry, who leaves at nine; then hand a key to the Young Master
        let (_, s) = household("goal q fetch | Fetch a key | when trust >= 1\nstep q fetch | take key 1 from c\nstep q fetch | go axis\nstep q fetch | give key 2 to p\nstep q fetch | give key 1 to p");
        let mut vm = begun(&s);
        assert!(!vm.goal_state(&s, "q", "fetch").taken, "not until trust comes");
        vm.vars.insert("trust".into(), 1);
        vm.pass_time(&s, 10);
        assert!(vm.goal_state(&s, "q", "fetch").taken);
        assert_eq!((vm.goal_state(&s, "q", "fetch").step, vm.has(&s, "c", "key")), (0, 2), "Quince is at the dock, Cook in the pantry");
        // a story without a go step can still bring them together: Cook is sent to the dock
        let (_, s) = household("goal q fetch | Fetch a key\nstep q fetch | take key 1 from c\nstep q fetch | go axis\nstep q fetch | give key 2 to p\nstep q fetch | give key 1 to p\ninterrupt c | event errand | dock");
        let mut vm = begun(&s);
        vm.pass_time(&s, 3);
        assert_eq!(vm.has(&s, "q", "key"), 0);
        vm.events.insert("errand".into());
        vm.pass_time(&s, 1);
        assert_eq!((vm.has(&s, "q", "key"), vm.has(&s, "c", "key")), (1, 1));
        // then to the axis; two keys cannot be given with one in hand, so that step waits for ever
        vm.pass_time(&s, 30);
        let st = vm.goal_state(&s, "q", "fetch");
        assert_eq!((st.step, st.status, vm.where_is(&s, "q")), (2, 0, Some("axis")));
        assert_eq!(vm.has(&s, "p", "key"), 0);
        // until Quince comes by another key
        vm.holdings.insert(("q".into(), "key".into()), 2);
        vm.pass_time(&s, 1);
        assert_eq!(vm.has(&s, "p", "key"), 2);
        assert_eq!(vm.goal_status(&s, "q", "fetch"), 0, "one more to give, and none left");
        vm.pass_time(&s, 1);
        assert_eq!(vm.goal_status(&s, "q", "fetch"), 0);
    }

    #[test]
    fn instant_steps_follow_one_another_in_a_tick() {
        let (_, s) = household("goal q busy | Busy\nstep q busy | grant key 2\nstep q busy | grant secret 1 to p\nstep q busy | add trust 2\nstep q busy | set trust 5\nstep q busy | add trust -1\nstep q busy | event bell on\nstep q busy | note Quince rings the bell.\nstep q busy | event alarm on\nstep q busy | event alarm off\non q busy done | add trust 10");
        let mut vm = begun(&s);
        assert_eq!((vm.has(&s, "q", "key"), vm.has(&s, "p", "secret"), vm.var("trust")), (2, 1, 14));
        assert!(vm.events.contains("bell") && !vm.events.contains("alarm"));
        assert_eq!(kinds(&vm.take_goal_news()), ["q busy taken", "q busy note", "q busy done"]);
        assert!(vm.changes.is_empty(), "the scene's own changes are not mixed with a goal's");
        // no more than a bounded number of steps in one tick
        let many = (0..40).map(|_| "step q many | add trust 1").collect::<Vec<_>>().join("\n");
        let (_, s) = household(&format!("goal q many | Many\n{}", many));
        let mut vm = begun(&s);
        assert_eq!(vm.var("trust"), STEPS_PER_TICK as i32);
        vm.pass_time(&s, 2);
        assert_eq!((vm.var("trust"), vm.goal_status(&s, "q", "many")), (40, 1));
    }

    #[test]
    fn goals_succeed_fail_and_run_out_of_time() {
        let (_, s) = household(
            "goal q win | Win | done trust >= 3\nstep q win | wait 1000\non q win done | grant key 1\n\
             goal p lose | Lose | fail event.storm == 1\nstep p lose | wait 1000\non p lose fail | add trust -10\n\
             goal c late | Late | by 08:30\nstep c late | wait 45\n\
             goal m chain | Chain | when goal.c.late == -1\nstep m chain | note Marlowe heard.",
        );
        let mut vm = begun(&s);
        vm.vars.insert("trust".into(), 3);
        vm.pass_time(&s, 1);
        assert_eq!((vm.goal_status(&s, "q", "win"), vm.has(&s, "q", "key")), (1, 1), "done when its conditions hold, steps or not");
        vm.events.insert("storm".into());
        vm.pass_time(&s, 1);
        assert_eq!((vm.goal_status(&s, "p", "lose"), vm.var("trust")), (-1, -7));
        // the deadline: still pursued at 08:30, failed after it, and another goal takes that up in the same tick
        vm.pass_time(&s, 28);
        assert_eq!((time_text(vm.clock), vm.goal_status(&s, "c", "late")), ("08:30".to_string(), 0));
        vm.pass_time(&s, 1);
        assert_eq!(vm.goal_status(&s, "c", "late"), -1);
        // (Marlowe comes before Cook in the cast, so hears of it on the next tick)
        assert_eq!(vm.goal_status(&s, "m", "chain"), 0);
        vm.pass_time(&s, 1);
        assert_eq!(vm.goal_status(&s, "m", "chain"), 1);
        // ended goals stay ended
        vm.events.clear();
        vm.vars.insert("trust".into(), 0);
        vm.pass_time(&s, 60);
        assert_eq!((vm.goal_status(&s, "q", "win"), vm.goal_status(&s, "p", "lose")), (1, -1));
        let news = kinds(&vm.take_goal_news());
        assert_eq!(news, ["p lose taken", "q win taken", "c late taken", "q win done", "p lose failed", "c late failed", "m chain taken", "m chain note", "m chain done"]);
        // a deadline taken up after its hour is tomorrow's
        let (_, s) = household("goal q later | Later | when event.go == 1 | by 08:30\nstep q later | wait 2000");
        let mut vm = begun(&s);
        vm.time_to(&s, 9 * 60);
        vm.events.insert("go".into());
        vm.pass_time(&s, 1);
        assert_eq!(vm.goal_state(&s, "q", "later").due, Some(DAY + 8 * 60 + 30));
        vm.time_to(&s, 8 * 60 + 30);
        assert_eq!(vm.goal_status(&s, "q", "later"), 0);
        vm.pass_time(&s, 1);
        assert_eq!(vm.goal_status(&s, "q", "later"), -1);
    }

    #[test]
    fn goals_move_a_line_at_a_time_without_a_clock() {
        let (doc, errors) = Doc::parse("character q | Q | #ffffff | q\nvar n | N\ngoal q count | Count\nstep q count | wait 2\nstep q count | add n 1\n*start\nn: a\nn: b\nif goal.q.count == 1 goto yes\nend No\n*yes\nend Yes\n");
        assert!(errors.is_empty(), "{:?}", errors);
        assert!(problems(&doc).iter().all(|p| p.level != "error"), "{:?}", problems(&doc));
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        let mut said = Vec::new();
        let end = loop {
            match vm.next(&s) {
                Some((_, Cmd::Say { text, .. })) => said.push((text, vm.var("n"))),
                Some((_, Cmd::End(title, _))) => break title,
                Some(_) => {}
                None => panic!("ran off the end"),
            }
        };
        assert_eq!(said, vec![("a".to_string(), 0), ("b".to_string(), 0)]);
        assert_eq!((end.as_str(), vm.var("n")), ("Yes", 1));
        // and with a clock that only moves when told to, a line is not a minute
        let (doc, _) = Doc::parse("character q | Q | #ffffff | q\nclock 08:00 | 0\nvar n | N\ngoal q count | Count\nstep q count | wait 2\nstep q count | add n 1\n*start\nn: a\nn: b\nn: c\npass 2\nn: d\nend X\n");
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        let mut seen = Vec::new();
        while let Some((_, cmd)) = vm.next(&s) {
            match cmd {
                Cmd::Say { text, .. } => seen.push((text, vm.var("n"))),
                Cmd::End(..) => break,
                _ => {}
            }
        }
        assert_eq!(seen.last(), Some(&("d".to_string(), 1)));
        assert_eq!(seen[2], ("c".to_string(), 0));
    }

    /// Play the example to its end with fixed picks: (ending, what was said about goals, the VM).
    fn play_goals(picks: &[usize]) -> (String, Vec<GoalNews>, Vm) {
        let (doc, _) = Doc::parse(include_str!("../assets/example_goals.txt"));
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        let (mut news, mut picks) = (Vec::new(), picks.iter());
        loop {
            let next = vm.next(&s);
            news.extend(vm.take_goal_news());
            match next {
                Some((_, Cmd::End(title, _))) => return (title, news, vm),
                Some((_, Cmd::Choice(opts))) => {
                    let open: Vec<&Opt> = opts.iter().filter(|o| o.cond.as_ref().map_or(true, |c| vm.test(&s, c))).collect();
                    vm.jump(&s, &open[*picks.next().unwrap_or(&0)].target);
                }
                Some(_) => {}
                None => panic!("ran off the end"),
            }
        }
    }

    #[test]
    fn the_example_household_pursues_its_goals() {
        let (doc, _) = Doc::parse(include_str!("../assets/example_goals.txt"));
        let s = Script::compile(&doc);
        let (end, news, vm) = play_goals(&[0]);
        assert_eq!(end, "A Grudge");
        assert_eq!(
            kinds(&news),
            ["q find_key taken", "q find_key note", "q find_key done", "q deliver taken", "c grudge taken", "q deliver done", "c grudge note", "c grudge done"]
        );
        assert_eq!(news[1].text, "Quince is asking after the cellar key.");
        assert_eq!(news[0].text, "Find the cellar key");
        assert_eq!((vm.has(&s, "p", "key"), vm.has(&s, "c", "key"), vm.var("trust")), (1, 0, 0));
        assert!(vm.events.contains("key_found"));
        assert_eq!(vm.where_is(&s, "q"), Some("dock"), "back to the dock once it is all done");
        // the other way through, and every way through, ends
        assert_eq!(play_goals(&[1]).0, "Quiet");
        let mut vm = Vm::new(&s);
        vm.jump(&s, "start");
        let (mut endings, mut paths) = (BTreeSet::new(), 0);
        explore(&s, vm, &mut endings, &mut paths);
        assert_eq!(endings.into_iter().collect::<Vec<_>>(), ["A Grudge", "Quiet"]);
        // the same story played twice goes exactly the same way
        let (a, b) = (play_goals(&[0]), play_goals(&[0]));
        assert_eq!((a.0, a.1, a.2.clock, a.2.vars, a.2.holdings, a.2.goals), (b.0, b.1, b.2.clock, b.2.vars, b.2.holdings, b.2.goals));
        // Quince never found the key if Cook had none to take
        let mut doc2 = doc.clone();
        doc2.characters[3].holds.clear();
        let s2 = Script::compile(&doc2);
        let mut vm = Vm::new(&s2);
        while let Some((_, cmd)) = vm.next(&s2) {
            if let Cmd::End(title, _) = cmd {
                assert_eq!(title, "Nothing");
                break;
            }
        }
        assert_eq!(vm.goal_state(&s2, "q", "find_key").step, 2, "still waiting to take it");
        vm.time_to(&s2, 12 * 60 + 1);
        assert_eq!(vm.value(&s2, "goal.q.find_key"), -1, "and gave up at noon");
    }

    #[test]
    fn goal_state_survives_a_save_and_can_be_set() {
        let (doc, _) = Doc::parse(include_str!("../assets/example_goals.txt"));
        let s = Script::compile(&doc);
        for st in [GoalState::default(), GoalState { status: -1, taken: true, step: 3, left: Some(7), due: Some(1500) }] {
            assert_eq!(GoalState::from_save_text(&st.save_text()), Some(st));
        }
        assert_eq!(GoalState::from_save_text("1 1 x - -"), None);
        let mut vm = Vm::new(&s);
        // a starting state: ended, with nothing following from it
        assert!(vm.set_goal_status(&s, "q", "find_key", 1) && !vm.set_goal_status(&s, "q", "nope", 1));
        assert_eq!((vm.value(&s, "goal.q.find_key"), vm.var("trust")), (1, 0));
        assert!(vm.set_goal_status(&s, "q", "find_key", 0));
        assert_eq!(vm.goal_state(&s, "q", "find_key"), GoalState::default());
        // the console's finish and fail: what follows does follow, once
        assert!(vm.finish_goal(&s, "q", "find_key", true));
        assert!(!vm.finish_goal(&s, "q", "find_key", false), "already over");
        assert_eq!((vm.var("trust"), vm.events.contains("key_found")), (1, true));
        assert_eq!(kinds(&vm.take_goal_news()), ["q find_key done"]);
        assert!(vm.finish_goal(&s, "c", "grudge", false) && vm.goal_status(&s, "c", "grudge") == -1);
        // a step past the end (an edited story) is brought within it
        assert!(vm.set_goal_state(&s, "q", "deliver", GoalState { taken: true, step: 99, ..GoalState::default() }));
        assert_eq!(vm.goal_state(&s, "q", "deliver").step, 3);
    }

    #[test]
    fn cheat_codes_do_what_they_say() {
        let (doc, _) = Doc::parse(include_str!("../assets/example_goals.txt"));
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        vm.begin_goals(&s);
        assert_eq!(cheat_key(" rose Bud "), "ROSEBUD");
        assert_eq!(vm.apply_cheat(&s, "rose bud").as_deref(), Some("Every key in the house"));
        assert_eq!((vm.has(&s, "m", "key"), vm.var("trust")), (5, 3));
        assert_eq!(vm.changes, vec![("m".to_string(), "key".to_string(), 5)]);
        assert_eq!(vm.apply_cheat(&s, "nothing"), None);
        assert_eq!(vm.apply_cheat(&s, "   "), None);
        // time passes for everyone: Quince's goals are worked on through the hour
        let before = vm.clock;
        assert_eq!(vm.apply_cheat(&s, "LATE").as_deref(), Some("An hour later"));
        assert_eq!(vm.clock, before + 60);
        assert_eq!((vm.goal_status(&s, "q", "find_key"), vm.goal_status(&s, "q", "deliver"), vm.goal_status(&s, "c", "grudge")), (1, 1, 1));
        // the other effects
        let (_, s) = household("cheat all | All | grant secret 1 to q | set trust 4 | add trust 1 | event party on | note A party! | time 5\ncheat off | Off | event party off");
        let mut vm = Vm::new(&s);
        vm.apply_cheat(&s, "all");
        assert_eq!((vm.has(&s, "q", "secret"), vm.var("trust"), vm.events.contains("party"), vm.clock), (1, 5, true, 8 * 60 + 5));
        assert_eq!(vm.take_goal_news(), vec![GoalNews { who: String::new(), goal: String::new(), kind: "note", text: "A party!".into() }]);
        vm.apply_cheat(&s, "Off");
        assert!(!vm.events.contains("party"));
    }
}
