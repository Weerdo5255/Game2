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
/// event (var on), note (text), time (n minutes; cheat codes only) and
/// craft (the recipe in thing).
pub const ACTIONS: [&str; 11] = ["go", "wait", "take", "give", "grant", "add", "set", "event", "note", "time", "craft"];
/// What a goal's steps can do.
pub const STEP_ACTIONS: [&str; 10] = ["go", "wait", "take", "give", "grant", "add", "set", "event", "note", "craft"];
/// What can follow a goal's success or failure: done at once (a take, give or craft that cannot be is skipped).
pub const OUTCOME_ACTIONS: [&str; 8] = ["take", "give", "grant", "add", "set", "event", "note", "craft"];
/// What a cheat code can do.
pub const CHEAT_ACTIONS: [&str; 7] = ["grant", "add", "set", "event", "note", "time", "craft"];
/// What can follow a quest's success or failure (a grant with nobody named goes to the player, and so does a craft).
pub const QUEST_ACTIONS: [&str; 6] = ["grant", "add", "set", "event", "note", "craft"];
/// What else making something can do (a grant with nobody named goes to whoever made it).
pub const RECIPE_ACTIONS: [&str; 5] = ["grant", "add", "set", "event", "note"];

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
            "craft" => self.thing = id(&old.thing),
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

/// So many of one thing: what a recipe uses up or makes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Amount {
    pub thing: String,
    #[serde(default)]
    pub n: i32,
}

/// One part of a quest: something the player is to do, ticked off in the journal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Objective {
    /// Unique within its quest; conditions read it as `quest.<quest>.<id>`.
    pub id: String,
    /// What the journal says.
    #[serde(default)]
    pub text: String,
    /// Met when this holds; none: only when a scene's Quest block says so ("meet").
    #[serde(default)]
    pub done: Option<Cond>,
    /// Hidden (and not yet to be met) until the objective before it is met.
    #[serde(default)]
    pub after: bool,
    /// Not needed for the quest to succeed.
    #[serde(default)]
    pub optional: bool,
}

/// A quest of the player's own: taken up when a condition holds (or a
/// scene says so), worked through objective by objective, and ended in
/// success or failure, with what follows either. Conditions read how it
/// stands as `quest.<id>`: 0 not taken up, 1 under way, 2 succeeded, -1 failed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestDef {
    pub id: String,
    /// What the journal calls it.
    #[serde(default)]
    pub title: String,
    /// A description for the journal.
    #[serde(default)]
    pub about: String,
    /// Not listed in the journal until it is taken up.
    #[serde(default)]
    pub hidden: bool,
    /// Taken up when this holds; none: only by a scene's Quest block.
    #[serde(default)]
    pub when: Option<Cond>,
    /// Failed when this holds.
    #[serde(default)]
    pub fail: Option<Cond>,
    /// A deadline, minutes after midnight: failed if not done by then (needs a clock).
    #[serde(default)]
    pub by: Option<i32>,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    /// Extra conditions: it succeeds when every objective that is not optional is met and all of these hold.
    #[serde(default)]
    pub done: Vec<Cond>,
    #[serde(default)]
    pub on_done: Vec<Action>,
    #[serde(default)]
    pub on_fail: Vec<Action>,
}

/// Something that can be made from other things: what it uses up, what
/// it needs to hand without using it, what it makes, where and how long.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RecipeDef {
    pub id: String,
    #[serde(default)]
    pub label: String,
    /// Used up.
    #[serde(default)]
    pub inputs: Vec<Amount>,
    /// Needed, but kept (a needle, an oven).
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub outputs: Vec<Amount>,
    /// Where it must be made ("" anywhere): the player is where the story is, anyone else where they are.
    #[serde(default)]
    pub place: String,
    /// Minutes on the clock that making it takes.
    #[serde(default)]
    pub minutes: i32,
    /// Known when this holds; none: known from the start.
    #[serde(default)]
    pub known: Option<Cond>,
    /// What else follows making it.
    #[serde(default)]
    pub effects: Vec<Action>,
}

/// A place on the story's map.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MapPlace {
    /// A background name.
    pub place: String,
    #[serde(default)]
    pub label: String,
    /// Where it is drawn, 0..1 across and down the frame.
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    /// On the map only while this holds; none: always.
    #[serde(default)]
    pub show: Option<Cond>,
    /// Can be gone to only while this holds (shown locked otherwise); none: always.
    #[serde(default)]
    pub open: Option<Cond>,
    /// The scene the story goes on from on arriving.
    #[serde(default)]
    pub scene: String,
    /// How long the journey takes, in minutes on the clock.
    #[serde(default)]
    pub minutes: i32,
    /// Shown as a hint while it is locked.
    #[serde(default)]
    pub note: String,
}

/// The story's map: places the player can travel between.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MapDef {
    #[serde(default)]
    pub title: String,
    /// A background drawn faded under the map; "" for drawn parchment.
    #[serde(default)]
    pub image: String,
    /// While this holds the player may open the map at any time (M) and leave the scene; none: never.
    #[serde(default)]
    pub roam: Option<Cond>,
    #[serde(default)]
    pub places: Vec<MapPlace>,
    /// Roads drawn between two places (for the look of it: travel is from anywhere to anywhere open).
    #[serde(default)]
    pub paths: Vec<[String; 2]>,
}

/// A place as the map screen shows it now (see `Vm::map_places`).
#[derive(Clone, Debug, PartialEq)]
pub struct MapSpot {
    pub place: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
    /// Can be gone to now.
    pub open: bool,
    /// The hint shown while it is locked.
    pub note: String,
    /// Journey time in minutes.
    pub minutes: i32,
}

/// What a scene's Quest block can do to a quest.
pub const QUEST_ACTS: [&str; 4] = ["start", "done", "fail", "meet"];

/// What using something on a hotspot can do besides what it says (a grant
/// with nobody named goes to the player, who also makes what a craft makes).
pub const SPOT_ACTIONS: [&str; 6] = ["grant", "add", "set", "event", "note", "craft"];

/// Something in a place the player can click while exploring it: a box on
/// the painting, with what is said on looking at it, what can be taken from
/// it, where it leads, and what using things on it does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpotDef {
    /// The place (a background name) it is in.
    pub place: String,
    /// Unique within its place; conditions read `spot.<place>.<id>` (1 once taken).
    pub id: String,
    /// What the cursor shows over it.
    #[serde(default)]
    pub label: String,
    /// The box, 0..1 across and down the frame: its top left corner, width and height.
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub w: f32,
    #[serde(default)]
    pub h: f32,
    /// There only while this holds; none: always (until taken).
    #[serde(default)]
    pub show: Option<Cond>,
    /// Said when it is looked at, or clicked with nothing in hand.
    #[serde(default)]
    pub look: String,
    /// Put in the player's inventory when it is clicked; the spot is gone afterwards.
    #[serde(default)]
    pub take: Option<Amount>,
    /// A scene the story goes on from when it is clicked (a door, a path).
    #[serde(default)]
    pub go: String,
    /// What using things on it does, first match first.
    #[serde(default)]
    pub uses: Vec<SpotUse>,
}

/// Using something on a hotspot (or, with no thing, clicking it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpotUse {
    /// An item the player uses on it; "" for clicking it with nothing in hand.
    #[serde(default)]
    pub thing: String,
    /// Only while this holds; none: always.
    #[serde(default)]
    pub when: Option<Cond>,
    /// What is said.
    #[serde(default)]
    pub say: String,
    #[serde(default)]
    pub effects: Vec<Action>,
    /// A scene the story goes on from afterwards ("" stays exploring).
    #[serde(default)]
    pub goto: String,
    /// The item is used up.
    #[serde(default)]
    pub consume: bool,
}

/// Someone the player can click while exploring, to talk to them: while
/// they are in the place being explored (and the condition holds), clicking
/// them goes on to a scene.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TalkDef {
    pub who: String,
    /// Where ("" anywhere they are found).
    #[serde(default)]
    pub place: String,
    pub scene: String,
    #[serde(default)]
    pub when: Option<Cond>,
}

/// What clicking a hotspot did (see `Vm::click_spot`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpotOutcome {
    /// What to say (the spot's look, or what the use says).
    pub say: String,
    /// The scene the story has gone on to: the Explore is over.
    pub goto: Option<String>,
    /// What went into the player's inventory.
    pub took: Option<Amount>,
    /// Nothing came of it ("Nothing happens.", which is also what `say` holds).
    pub nothing: bool,
}

/// A scene that plays by itself when its condition holds: the story leaves
/// what it is doing, plays the scene, and comes back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CutsceneDef {
    pub when: Cond,
    /// Played once only (else every time the condition holds again).
    #[serde(default = "yes")]
    pub once: bool,
    /// Of two due at once, the higher plays first.
    #[serde(default)]
    pub priority: i32,
}

/// What a Fade block fades to: black, white, or back in from either.
pub const FADES: [&str; 3] = ["black", "white", "in"];

/// A cutscene being played: where the story goes back to when it is over.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// The cutscene's scene.
    pub label: String,
    /// The scene its flow is in now (another, after a choice in it); when that runs out, it returns.
    pub scene: String,
    /// The command the story comes back to.
    pub back: usize,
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
/// `goal.<who>.<id>` (how a character's goal went: 0 not yet, 1 done, -1 failed),
/// `quest.<id>` (the player's quest: 0 not taken up, 1 under way, 2 succeeded,
/// -1 failed), `quest.<id>.<objective>` (1 once met), `crafted.<recipe>` (how
/// many times it was made), `visited.<place>` (arrivals there by the map),
/// `spot.<place>.<id>` (1 once that hotspot's thing was taken) and
/// `seen.<scene>` (how many times that cutscene has played). The second part
/// returned is the character, quest, recipe, place or scene named. (These
/// names are listed in `SPECIAL_VARS`.)
pub fn special_var(name: &str) -> Option<(&str, &str)> {
    if name == "clock" || name == "day" {
        return Some((name, ""));
    }
    if let Some(rest) = name.strip_prefix("quest.") {
        let (quest, objective) = rest.split_once('.').unwrap_or((rest, ""));
        return (valid_id(quest) && (objective.is_empty() || valid_id(objective))).then_some(("quest", quest));
    }
    for kind in ["crafted", "visited", "seen"] {
        if let Some(id) = name.strip_prefix(kind).and_then(|r| r.strip_prefix('.')) {
            return valid_id(id).then_some((kind, id));
        }
    }
    if let Some((place, id)) = name.strip_prefix("spot.").and_then(|rest| rest.split_once('.')) {
        return (valid_id(place) && valid_id(id)).then_some(("spot", place));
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

/// The names `special_var` takes, as written in a condition, and what
/// they read (for the docs and the help).
#[allow(dead_code)] // (a table for the docs: only the tests read it so far)
pub const SPECIAL_VARS: &[(&str, &str)] = &[
    ("clock", "minutes after midnight"),
    ("day", "the day: 1, 2, ..."),
    ("event.<name>", "1 while that event is on, else 0"),
    ("@<who>", "1 while that character is in the place the story is in"),
    ("@<who>.<place>", "1 while that character is in that place"),
    ("<who>.<thing>", "how much of an attribute, item or piece of information that character has"),
    ("goal.<who>.<id>", "0 not ended yet, 1 succeeded, -1 failed"),
    ("quest.<id>", "0 not taken, 1 under way, 2 succeeded, -1 failed"),
    ("quest.<id>.<objective>", "1 once met, else 0"),
    ("crafted.<recipe>", "how many times it has been made"),
    ("visited.<place>", "how many times the player has arrived there by the map"),
    ("spot.<place>.<id>", "1 once that hotspot's thing has been taken"),
    ("seen.<scene>", "how many times that cutscene has played"),
];

/// Every kind of line a story file can hold, by the word it starts with,
/// with an example of each (for the docs and the help). Top-level lines
/// come first, then what goes in a scene. The examples name a character
/// `q`, their goal `fetch`, a quest `find` and a hotspot `yard key`.
#[allow(dead_code)] // (a table for the docs: only the tests read it so far)
pub const LINE_KEYWORDS: &[(&str, &str)] = &[
    ("title", "title The Long Night | A story below stairs"),
    ("character", "character q | Quince | #c8b4ff | quince | hair=red"),
    ("player", "player q"),
    ("var", "var trust | Trust | 0 | meter=5 good character=q"),
    ("attribute", "attribute strength | Strength | 1"),
    ("item", "item key | Brass key | 0 | hidden | opens the study"),
    ("info", "info secret | The secret"),
    ("holds", "holds q | gold 5 | key"),
    ("model", "model q | quince.glb | 1.2"),
    ("clock", "clock 07:00 | 2"),
    ("schedule", "schedule q | 07:00 hall breakfast | 22:00 away"),
    ("interrupt", "interrupt q | event alarm | hall | runs to look"),
    ("goal", "goal q fetch | Fetch the key | when trust >= 1 | done q.key >= 1 | fail event.dawn == 1 | by 18:00"),
    ("step", "step q fetch | take key 1 from m"),
    ("on", "on q fetch done | add trust 1 | event key_found on"),
    ("cheat", "cheat ROSEBUD | All the keys | grant key 5 to q | add trust 3"),
    ("quest", "quest find | Find the brass key | when trust >= 1 | done q.key >= 1 | fail event.dawn == 1 | by 18:00"),
    ("about", "about find | Quince lost the key in the pantry."),
    ("objective", "objective find get_key | Find the brass key | done q.key >= 1 | after | optional"),
    ("on", "on quest find done | add trust 1"),
    ("recipe", "recipe disguise | A disguise | needs cloth 2, thread 1 | tools needle | makes disguise 1 | at workshop | takes 30 | known trust >= 1 | then add trust 1"),
    ("map", "map Halcyon Reach | image vista | roam trust >= 0"),
    ("map_place", "map_place yard | The yard | 0.30 0.60 | scene yard_visit | show trust >= 0 | open trust >= 1 | minutes 10 | note Locked."),
    ("map_path", "map_path yard hall"),
    ("spot", "spot yard key | The key | 0.40 0.30 0.10 0.12 | look It glints. | take key 1 | show trust >= 0 | go hall"),
    ("use", "use yard key | coin | when trust >= 1 | say It turns. | goto hall | add trust 1 | consume"),
    ("talk", "talk q | yard | q_chat | when trust >= 1"),
    ("render", "render ballroom 3d"),
    ("track", "track theme | Main theme | 120 | a slow waltz"),
    ("chapter", "chapter Act One | 120 80 | the first night"),
    ("*", "*start"),
    ("#", "# a note to yourself"),
    ("# @chapter", "# @chapter Act One"),
    ("# @pos", "# @pos 120 80"),
    ("cutscene", "cutscene trust >= 3 | every | priority 2"),
    ("bg", "bg hall"),
    ("music", "music theme"),
    ("show", "show q happy left"),
    ("hide", "hide left"),
    ("<who>:", "q: Good evening."),
    ("choice", "choice"),
    ("-", "- [trust >= 1] Ask about the key => ask"),
    ("add", "add trust 1"),
    ("set", "set trust 0"),
    ("if", "if trust >= 2 goto ask"),
    ("goto", "goto ask"),
    ("card", "card Chapter Two | The next morning"),
    ("end", "end The End | You found the key."),
    ("time", "time 09:30"),
    ("pass", "pass 30"),
    ("event", "event alarm on"),
    ("give", "give q m key 2"),
    ("copy", "copy q m secret"),
    ("grant", "grant q key 1"),
    ("trade", "trade m q gold 3 for key 1"),
    ("quest", "quest start find"),
    ("quest", "quest meet find get_key"),
    ("travel", "travel"),
    ("explore", "explore yard"),
    ("return", "return"),
    ("camera", "camera 0.3 0.5 1.4 | 2"),
    ("shake", "shake 0.5 | 6"),
    ("letterbox", "letterbox on"),
    ("wait", "wait 1.5"),
    ("fade", "fade black | 1"),
    ("walk", "walk q right | 1.5"),
];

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
    /// Do something to one of the player's quests: `act` is start, done,
    /// fail or meet (an objective, named in `objective`).
    Quest {
        act: String,
        quest: String,
        #[serde(default)]
        objective: String,
    },
    /// The story stops and the player picks somewhere to go on the map.
    Travel {},
    /// The story stops and the player explores a place ("" the one the story
    /// is in), clicking its hotspots and people, until something leads on.
    Explore {
        #[serde(default)]
        place: String,
    },
    /// A cutscene ends here, and the story goes back to where it was.
    Return {},
    /// Pan and zoom the background to a point (0..1 across and down) over
    /// `secs`; zoom 1 shows the whole frame.
    Camera { x: f32, y: f32, zoom: f32, secs: f32 },
    /// Shake the picture for `secs`, by `strength` pixels.
    Shake { secs: f32, strength: f32 },
    /// Black bars above and below slide in (or out).
    Letterbox { on: bool },
    /// A pause, in seconds (not time on the story's clock).
    Wait { secs: f32 },
    /// Fade to black or white, or back in, over `secs`.
    Fade { to: String, secs: f32 },
    /// Someone on stage crosses to another position.
    Walk { who: String, slot: String, secs: f32 },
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
    /// Played by itself, as a cutscene, when its condition holds.
    #[serde(default)]
    pub cutscene: Option<CutsceneDef>,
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
    /// The character the player plays ("" none): what they hold is the inventory.
    #[serde(default)]
    pub player: String,
    /// The player's own quests, shown in the journal.
    #[serde(default)]
    pub quests: Vec<QuestDef>,
    /// What can be made, and from what.
    #[serde(default)]
    pub recipes: Vec<RecipeDef>,
    /// The places the player can travel between, if the story has a map.
    #[serde(default)]
    pub map: Option<MapDef>,
    /// What can be clicked in places the player explores.
    #[serde(default)]
    pub spots: Vec<SpotDef>,
    /// Who can be talked to there, and what that leads to.
    #[serde(default)]
    pub talks: Vec<TalkDef>,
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
/// `event alarm on` / `off`, `note Some words.`, `time 30`, `craft pie`.
fn parse_action(text: &str) -> Result<Action, String> {
    let text = text.trim();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let number = |s: &str| s.parse::<i32>().map_err(|_| format!("bad number '{}'", s));
    let mut a = Action { act: toks.first().copied().unwrap_or("").to_string(), ..Action::default() };
    match toks.as_slice() {
        ["go", place] => a.place = place.to_string(),
        ["craft", recipe] => a.thing = recipe.to_string(),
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
        _ => return Err(format!("cannot understand the action '{}' (go, wait, take, give, grant, add, set, event, note, time, craft)", text)),
    }
    Ok(a)
}

/// An action as the story file writes it (the reverse of `parse_action`).
fn action_text(a: &Action) -> String {
    match a.act.as_str() {
        "go" => format!("go {}", a.place),
        "craft" => format!("craft {}", a.thing),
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

/// `cloth 2, thread 1` (an amount of 1 where none is given).
fn parse_amounts(text: &str) -> Result<Vec<Amount>, String> {
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim) {
        match part.split_whitespace().collect::<Vec<_>>().as_slice() {
            [thing] => out.push(Amount { thing: thing.to_string(), n: 1 }),
            [thing, n] => out.push(Amount { thing: thing.to_string(), n: n.parse().map_err(|_| format!("bad number '{}'", n))? }),
            _ => return Err(format!("'{}' should be a thing and an amount (cloth 2)", part)),
        }
    }
    Ok(out)
}

fn amounts_text(list: &[Amount]) -> String {
    list.iter().map(|a| format!("{} {}", a.thing, a.n)).collect::<Vec<_>>().join(", ")
}

/// A number from 0 to 1 that says where something is across or down the frame.
fn parse_fraction(text: &str) -> Result<f32, String> {
    text.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or(format!("bad position '{}' (a number from 0 to 1)", text))
}

/// A number from the editor kept within its range, to three places (nothing usable: the least).
fn tidy_number(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() { (v.clamp(lo, hi) * 1000.0).round() / 1000.0 } else { lo }
}

/// A number of seconds (or another measure that is a plain number) in a cutscene block.
fn parse_number(text: &str) -> Result<f32, String> {
    text.trim().parse::<f32>().ok().filter(|v| v.is_finite()).ok_or(format!("bad number '{}'", text.trim()))
}

/// The `key value` parts after the first ones of a header line, each
/// split into its key and the rest.
fn keyed<'a>(parts: &[&'a str]) -> Vec<(&'a str, &'a str)> {
    parts.iter().filter(|p| !p.is_empty()).map(|part| part.split_once(char::is_whitespace).map_or((*part, ""), |(k, v)| (k, v.trim()))).collect()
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
    /// `player p`
    Player(String),
    /// `quest id | title | parts`
    Quest(QuestDef),
    /// `about quest | description`
    About(String, String),
    /// `objective quest id | text | parts`
    Objective(String, Objective),
    /// `on quest id done|fail | actions`: (quest, succeeded?, actions)
    QuestOn(String, bool, Vec<Action>),
    Recipe(RecipeDef),
    /// `map title | image ... | roam ...` (its places and paths come on their own lines)
    Map(MapDef),
    MapPlace(MapPlace),
    MapPath(String, String),
    /// `spot place id | label | x y w h | parts`
    Spot(SpotDef),
    /// `use place id | thing | parts`: (place, spot, the use)
    Use(String, String, SpotUse),
    Talk(TalkDef),
    /// `cutscene <condition> | every | priority N`, the first line of a scene
    Cutscene(CutsceneDef),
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
                // on quest find done | add trust 1      (what follows one of the player's quests)
                ("on", ["quest", id, outcome @ ("done" | "fail")]) => {
                    let actions = parts[1..].iter().filter(|p| !p.is_empty()).map(|p| parse_action(p)).collect::<Result<Vec<_>, _>>()?;
                    Ok(Line::QuestOn(id.to_string(), *outcome == "done", actions))
                }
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
        "player" if toks.len() == 2 => return Ok(Line::Player(toks[1].to_string())),
        // quest start find / quest meet find get_key: a scene's Quest block (never a '|' in it)
        "quest" if !line.contains('|') && (toks.len() == 3 || toks.len() == 4) => {
            let act = toks[1];
            if !QUEST_ACTS.contains(&act) {
                return Err(format!("a quest block is quest start, done, fail or meet, not '{}'", act));
            }
            match (act, toks.len()) {
                ("meet", 4) => Item::Quest { act: act.into(), quest: toks[2].into(), objective: toks[3].into() },
                ("meet", _) => return Err("quest meet needs the quest and the objective: quest meet find get_key".into()),
                (_, 3) => Item::Quest { act: act.into(), quest: toks[2].into(), objective: String::new() },
                _ => return Err(format!("quest {} needs just the quest: quest {} find", act, act)),
            }
        }
        "quest" => {
            // quest find | Find the brass key | when heat >= 1 | done ... | fail ... | by 18:00 | hidden
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let [id] = parts[0].split_whitespace().collect::<Vec<_>>()[..] else {
                return Err("quest needs: id | title | when ... | done ... | fail ... | by HH:MM | hidden".into());
            };
            let mut q = QuestDef { id: id.to_string(), title: parts.get(1).unwrap_or(&"").to_string(), ..QuestDef::default() };
            for (key, value) in keyed(parts.get(2..).unwrap_or(&[])) {
                let once = |had: bool| if had { Err(format!("a quest has one '{}' part (only done may be given several times)", key)) } else { Ok(()) };
                match key {
                    "when" => {
                        once(q.when.is_some())?;
                        q.when = Some(parse_goal_cond(value)?)
                    }
                    "done" => q.done.push(parse_goal_cond(value)?),
                    "fail" => {
                        once(q.fail.is_some())?;
                        q.fail = Some(parse_goal_cond(value)?)
                    }
                    "by" => {
                        once(q.by.is_some())?;
                        q.by = Some(parse_time(value).ok_or(format!("a deadline is a time such as 18:00, not '{}'", value))?)
                    }
                    "hidden" if value.is_empty() => q.hidden = true,
                    _ => return Err(format!("a quest's '{} {}' should start with when, done, fail, by or hidden", key, value)),
                }
            }
            return Ok(Line::Quest(q));
        }
        "about" => {
            // about find | Quince says the key was lost in the pantry.
            let (id, about) = rest.split_once('|').ok_or("about needs: quest | description")?;
            return Ok(Line::About(id.trim().to_string(), about.trim().to_string()));
        }
        "objective" => {
            // objective find get_key | Find the brass key | done p.key >= 1 | after | optional
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let [quest, id] = parts[0].split_whitespace().collect::<Vec<_>>()[..] else {
                return Err("objective needs: quest id | text | done ... | after | optional".into());
            };
            let mut o = Objective { id: id.to_string(), text: parts.get(1).unwrap_or(&"").to_string(), ..Objective::default() };
            for (key, value) in keyed(parts.get(2..).unwrap_or(&[])) {
                match key {
                    "done" if o.done.is_none() => o.done = Some(parse_goal_cond(value)?),
                    "after" if value.is_empty() => o.after = true,
                    "optional" if value.is_empty() => o.optional = true,
                    _ => return Err(format!("an objective's '{} {}' should be done ... (once), after or optional", key, value)),
                }
            }
            return Ok(Line::Objective(quest.to_string(), o));
        }
        "recipe" => {
            // recipe disguise | A disguise | needs cloth 2, thread 1 | tools needle | makes disguise 1 | at workshop | takes 30 | known ... | then add favor 1
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let [id] = parts[0].split_whitespace().collect::<Vec<_>>()[..] else {
                return Err("recipe needs: id | label | needs ... | tools ... | makes ... | at place | takes minutes | known ... | then action".into());
            };
            let mut r = RecipeDef { id: id.to_string(), label: parts.get(1).unwrap_or(&"").to_string(), ..RecipeDef::default() };
            let (mut at, mut takes) = (false, false);
            for (key, value) in keyed(parts.get(2..).unwrap_or(&[])) {
                let once = |had: bool| if had { Err(format!("a recipe has one '{}' part", key)) } else { Ok(()) };
                match key {
                    "needs" => r.inputs.extend(parse_amounts(value)?),
                    "makes" => r.outputs.extend(parse_amounts(value)?),
                    "tools" => r.tools.extend(value.split(',').map(|t| t.trim().to_string())),
                    "at" => {
                        once(std::mem::replace(&mut at, true))?;
                        r.place = value.to_string();
                    }
                    "takes" => {
                        once(std::mem::replace(&mut takes, true))?;
                        r.minutes = number(value)?;
                    }
                    "known" => {
                        once(r.known.is_some())?;
                        r.known = Some(parse_goal_cond(value)?);
                    }
                    "then" => r.effects.push(parse_action(value)?),
                    _ => return Err(format!("a recipe's '{} {}' should start with needs, tools, makes, at, takes, known or then", key, value)),
                }
            }
            return Ok(Line::Recipe(r));
        }
        "map" => {
            // map Halcyon Reach | image vista | roam heat >= 0
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let mut m = MapDef { title: parts[0].to_string(), ..MapDef::default() };
            for (key, value) in keyed(parts.get(1..).unwrap_or(&[])) {
                match key {
                    "image" if m.image.is_empty() && !value.is_empty() => m.image = value.to_string(),
                    "roam" if m.roam.is_none() => m.roam = Some(parse_goal_cond(value)?),
                    _ => return Err(format!("the map's '{} {}' should be image ... or roam ... (once each)", key, value)),
                }
            }
            return Ok(Line::Map(m));
        }
        "map_place" => {
            // map_place pantry | The pantry | 0.30 0.60 | scene pantry_visit | show ... | open ... | minutes 10 | note Locked.
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let xy: Vec<&str> = parts.get(2).map_or(Vec::new(), |p| p.split_whitespace().collect());
            if parts.len() < 3 || xy.len() != 2 || parts[0].split_whitespace().count() != 1 {
                return Err("map_place needs: place | label | x y | scene ... | show ... | open ... | minutes ... | note ...".into());
            }
            let mut p = MapPlace { place: parts[0].to_string(), label: parts[1].to_string(), x: parse_fraction(xy[0])?, y: parse_fraction(xy[1])?, ..MapPlace::default() };
            for (key, value) in keyed(&parts[3..]) {
                let once = |had: bool| if had { Err(format!("a map place has one '{}' part", key)) } else { Ok(()) };
                match key {
                    "scene" => {
                        once(!p.scene.is_empty())?;
                        p.scene = value.to_string();
                    }
                    "show" => {
                        once(p.show.is_some())?;
                        p.show = Some(parse_goal_cond(value)?);
                    }
                    "open" => {
                        once(p.open.is_some())?;
                        p.open = Some(parse_goal_cond(value)?);
                    }
                    "minutes" => {
                        once(p.minutes != 0)?;
                        p.minutes = number(value)?;
                    }
                    "note" => {
                        once(!p.note.is_empty())?;
                        p.note = value.to_string();
                    }
                    _ => return Err(format!("a map place's '{} {}' should start with scene, show, open, minutes or note", key, value)),
                }
            }
            return Ok(Line::MapPlace(p));
        }
        "map_path" if toks.len() == 3 => return Ok(Line::MapPath(toks[1].to_string(), toks[2].to_string())),
        "map_path" => return Err("map_path needs two places: map_path pantry axis".into()),
        "travel" if toks.len() == 1 => Item::Travel {},
        "spot" => {
            // spot pantry kettle | The kettle | 0.40 0.30 0.10 0.12 | look It is still warm. | take kettle 1 | show ... | go hall
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let head: Vec<&str> = parts[0].split_whitespace().collect();
            let bounds: Vec<&str> = parts.get(2).map_or(Vec::new(), |p| p.split_whitespace().collect());
            let usage = "spot needs: place id | label | x y width height | look ... | take ... | show ... | go ...";
            let [place, id] = head[..] else { return Err(usage.into()) };
            if bounds.len() != 4 {
                return Err(usage.into());
            }
            let mut sp = SpotDef { place: place.into(), id: id.into(), label: parts[1].to_string(), ..SpotDef::default() };
            sp.x = parse_fraction(bounds[0])?;
            sp.y = parse_fraction(bounds[1])?;
            sp.w = parse_fraction(bounds[2])?;
            sp.h = parse_fraction(bounds[3])?;
            for (key, value) in keyed(&parts[3..]) {
                let once = |had: bool| if had { Err(format!("a spot has one '{}' part", key)) } else { Ok(()) };
                match key {
                    "look" => {
                        once(!sp.look.is_empty())?;
                        sp.look = value.to_string();
                    }
                    "take" => {
                        once(sp.take.is_some())?;
                        // (an amount alone is a take with no thing chosen yet, as `take  1` is written;
                        // the checks point that out)
                        if let Ok(n) = value.parse::<i32>() {
                            sp.take = Some(Amount { thing: String::new(), n });
                            continue;
                        }
                        let mut amounts = parse_amounts(value)?;
                        if amounts.len() != 1 {
                            return Err("a spot's take is one thing and an amount (take key 1)".into());
                        }
                        sp.take = amounts.pop();
                    }
                    "show" => {
                        once(sp.show.is_some())?;
                        sp.show = Some(parse_goal_cond(value)?);
                    }
                    "go" => {
                        once(!sp.go.is_empty())?;
                        sp.go = value.to_string();
                    }
                    _ => return Err(format!("a spot's '{} {}' should start with look, take, show or go", key, value)),
                }
            }
            return Ok(Line::Spot(sp));
        }
        "use" => {
            // use pantry kettle | key | when ... | say The lid opens. | goto found | add trust 1 | consume
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let [place, id] = parts[0].split_whitespace().collect::<Vec<_>>()[..] else {
                return Err("use needs: place spot | item (or nothing, for clicking it) | when ... | say ... | goto ... | actions | consume".into());
            };
            let thing = parts.get(1).copied().unwrap_or("");
            if thing.contains(char::is_whitespace) {
                return Err(format!("the second part of a use is the item used on the spot (or nothing, for clicking it), not '{}'", thing));
            }
            let mut u = SpotUse { thing: thing.to_string(), ..SpotUse::default() };
            for (key, value) in keyed(parts.get(2..).unwrap_or(&[])) {
                let once = |had: bool| if had { Err(format!("a use has one '{}' part", key)) } else { Ok(()) };
                match key {
                    "when" => {
                        once(u.when.is_some())?;
                        u.when = Some(parse_goal_cond(value)?);
                    }
                    "say" => {
                        once(!u.say.is_empty())?;
                        u.say = value.to_string();
                    }
                    "goto" => {
                        once(!u.goto.is_empty())?;
                        u.goto = value.to_string();
                    }
                    "consume" if value.is_empty() => u.consume = true,
                    _ => u.effects.push(parse_action(&format!("{} {}", key, value))?),
                }
            }
            return Ok(Line::Use(place.to_string(), id.to_string(), u));
        }
        "talk" => {
            // talk q | pantry | q_chat | when ...      (no place: wherever they are)
            // (`talk q` and `talk q | pantry` are a talk with no scene yet, as the editor writes one;
            // the checks point out that it goes nowhere)
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            let part = |i: usize| parts.get(i).copied().unwrap_or("");
            if parts[0].split_whitespace().count() != 1 || part(1).contains(char::is_whitespace) {
                return Err("talk needs: who | place (or nothing, for anywhere) | scene | when ...".into());
            }
            let mut t = TalkDef { who: parts[0].into(), place: part(1).into(), scene: part(2).into(), when: None };
            for (key, value) in keyed(parts.get(3..).unwrap_or(&[])) {
                match key {
                    "when" if t.when.is_none() => t.when = Some(parse_goal_cond(value)?),
                    _ => return Err(format!("a talk's '{} {}' should be when ... (once)", key, value)),
                }
            }
            return Ok(Line::Talk(t));
        }
        "cutscene" => {
            // cutscene heat >= 3 | every | priority 2
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            if parts[0].is_empty() {
                return Err("cutscene needs: a condition | every | priority N".into());
            }
            let mut c = CutsceneDef { when: parse_goal_cond(parts[0])?, once: true, priority: 0 };
            let mut prioritised = false;
            for (key, value) in keyed(&parts[1..]) {
                match key {
                    "every" if value.is_empty() => c.once = false,
                    "once" if value.is_empty() => c.once = true,
                    "priority" if !std::mem::replace(&mut prioritised, true) => c.priority = number(value)?,
                    _ => return Err(format!("a cutscene's '{} {}' should be every, once or priority N", key, value)),
                }
            }
            return Ok(Line::Cutscene(c));
        }
        "explore" if toks.len() <= 2 => Item::Explore { place: toks.get(1).unwrap_or(&"").to_string() },
        "return" if toks.len() == 1 => Item::Return {},
        "camera" => {
            // camera 0.3 0.5 1.4 | 2      to that point, at that zoom, over two seconds
            let (head, secs) = split_pair(rest);
            let nums = head.split_whitespace().map(parse_number).collect::<Result<Vec<_>, _>>()?;
            let [x, y, zoom] = nums[..] else { return Err("camera needs: x y zoom | seconds (camera 0.3 0.5 1.4 | 2)".into()) };
            Item::Camera { x, y, zoom, secs: if secs.is_empty() { 0.0 } else { parse_number(&secs)? } }
        }
        "shake" => {
            // shake 0.5 | 6      half a second, six pixels
            let (secs, strength) = split_pair(rest);
            if strength.is_empty() {
                return Err("shake needs: seconds | strength (shake 0.5 | 6)".into());
            }
            Item::Shake { secs: parse_number(&secs)?, strength: parse_number(&strength)? }
        }
        "letterbox" if toks.len() == 2 && (toks[1] == "on" || toks[1] == "off") => Item::Letterbox { on: toks[1] == "on" },
        "wait" if toks.len() == 2 => Item::Wait { secs: parse_number(toks[1])? },
        "fade" => {
            // fade black | 1
            let (to, secs) = split_pair(rest);
            if !FADES.contains(&to.as_str()) {
                return Err(format!("fade is to black, white or in, not '{}'", to));
            }
            Item::Fade { to, secs: if secs.is_empty() { 0.0 } else { parse_number(&secs)? } }
        }
        "walk" => {
            // walk q right | 1.5
            let (head, secs) = split_pair(rest);
            let [who, slot] = head.split_whitespace().collect::<Vec<_>>()[..] else { return Err("walk needs: who position | seconds (walk q right | 1.5)".into()) };
            Item::Walk { who: who.into(), slot: slot.into(), secs: if secs.is_empty() { 0.0 } else { parse_number(&secs)? } }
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
                // ... and a quest's description, objectives and outcomes to a quest
                Line::About(id, _) | Line::Objective(id, _) | Line::QuestOn(id, _, _) if !doc.quests.iter().any(|q| q.id == *id) => Some(format!("quest '{}', which is not", id)),
                // ... and a use to a spot
                Line::Use(place, id, _) if !doc.spots.iter().any(|sp| sp.place == *place && sp.id == *id) => Some(format!("spot '{} {}', which is not", place, id)),
                _ => None,
            };
            // a scene's cutscene line is the first thing in it
            let misplaced = matches!(parsed, Line::Cutscene(_)) && !doc.scenes.last().map_or(false, |sc| sc.items.is_empty() && sc.cutscene.is_none() && !sc.label.is_empty());
            if misplaced {
                errors.push(format!("story line {}: a cutscene line goes straight under a scene's label, once", n + 1));
            }
            let parsed = match orphan {
                _ if misplaced => Line::Item(Item::Comment { text: format!("UNPARSED: {}", line) }),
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
                Line::Player(who) => doc.player = who,
                Line::Quest(q) => doc.quests.push(q),
                // (to the latest quest of that name, as with goals)
                Line::About(id, about) => {
                    if let Some(q) = doc.quests.iter_mut().rev().find(|q| q.id == id) {
                        q.about = about;
                    }
                }
                Line::Objective(id, o) => {
                    if let Some(q) = doc.quests.iter_mut().rev().find(|q| q.id == id) {
                        q.objectives.push(o);
                    }
                }
                Line::QuestOn(id, done, actions) => {
                    if let Some(q) = doc.quests.iter_mut().rev().find(|q| q.id == id) {
                        if done {
                            q.on_done.extend(actions);
                        } else {
                            q.on_fail.extend(actions);
                        }
                    }
                }
                Line::Recipe(r) => doc.recipes.push(r),
                // a map's places and paths may come before its own line: the map is made when first needed
                Line::Map(m) => {
                    let had = doc.map.take().unwrap_or_default();
                    doc.map = Some(MapDef { places: had.places, paths: had.paths, ..m });
                }
                Line::MapPlace(p) => doc.map.get_or_insert_with(MapDef::default).places.push(p),
                Line::MapPath(a, b) => doc.map.get_or_insert_with(MapDef::default).paths.push([a, b]),
                Line::Spot(sp) => doc.spots.push(sp),
                // (to the latest spot of that name, as with goals)
                Line::Use(place, id, u) => {
                    if let Some(sp) = doc.spots.iter_mut().rev().find(|sp| sp.place == place && sp.id == id) {
                        sp.uses.push(u);
                    }
                }
                Line::Talk(t) => doc.talks.push(t),
                Line::Cutscene(c) => {
                    if let Some(scene) = doc.scenes.last_mut() {
                        scene.cutscene = Some(c);
                    }
                }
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
        // (a condition not filled in yet is kept, as for goals: the checks say so)
        let tidy_cond = |c: &mut Cond| {
            c.var = c.var.trim().to_string();
            c.op = c.op.trim().to_string();
        };
        id(&mut self.player);
        for q in &mut self.quests {
            id(&mut q.id);
            pipe_free(&mut q.title);
            q.about = last_field(&q.about);
            q.when.iter_mut().chain(q.fail.iter_mut()).chain(q.done.iter_mut()).for_each(tidy_cond);
            q.by = q.by.map(|t| t.clamp(0, DAY - 1));
            for o in &mut q.objectives {
                id(&mut o.id);
                pipe_free(&mut o.text);
                o.done.iter_mut().for_each(tidy_cond);
            }
            q.on_done.iter_mut().chain(q.on_fail.iter_mut()).for_each(Action::tidy);
        }
        for r in &mut self.recipes {
            id(&mut r.id);
            pipe_free(&mut r.label);
            // (a comma would start another thing in the list)
            r.inputs.iter_mut().chain(r.outputs.iter_mut()).for_each(|a| a.thing = a.thing.trim().replace(',', ""));
            r.tools.iter_mut().for_each(|t| *t = t.trim().replace(',', ""));
            id(&mut r.place);
            r.minutes = r.minutes.clamp(0, 7 * DAY);
            r.known.iter_mut().for_each(tidy_cond);
            r.effects.iter_mut().for_each(Action::tidy);
        }
        if let Some(m) = &mut self.map {
            pipe_free(&mut m.title);
            id(&mut m.image);
            m.roam.iter_mut().for_each(tidy_cond);
            // positions are kept to three places, within the frame
            let fraction = |v: f32| if v.is_finite() { (v.clamp(0.0, 1.0) * 1000.0).round() / 1000.0 } else { 0.5 };
            for p in &mut m.places {
                id(&mut p.place);
                pipe_free(&mut p.label);
                p.x = fraction(p.x);
                p.y = fraction(p.y);
                p.show.iter_mut().chain(p.open.iter_mut()).for_each(tidy_cond);
                id(&mut p.scene);
                p.minutes = p.minutes.clamp(0, 7 * DAY);
                pipe_free(&mut p.note);
            }
            m.paths.iter_mut().flatten().for_each(id);
            m.paths.retain(|[a, b]| !a.is_empty() && !b.is_empty());
        }
        // hotspots: boxes within the frame, kept to three places like the map's positions
        let fraction = |v: &mut f32| *v = if v.is_finite() { (v.clamp(0.0, 1.0) * 1000.0).round() / 1000.0 } else { 0.0 };
        for sp in &mut self.spots {
            id(&mut sp.place);
            id(&mut sp.id);
            pipe_free(&mut sp.label);
            [&mut sp.x, &mut sp.y, &mut sp.w, &mut sp.h].into_iter().for_each(fraction);
            sp.show.iter_mut().for_each(tidy_cond);
            pipe_free(&mut sp.look);
            // (a comma would start another thing, and the take is one thing)
            if let Some(t) = &mut sp.take {
                t.thing = t.thing.trim().replace([',', ' '], "");
            }
            id(&mut sp.go);
            for u in &mut sp.uses {
                id(&mut u.thing);
                u.when.iter_mut().for_each(tidy_cond);
                pipe_free(&mut u.say);
                u.effects.iter_mut().for_each(Action::tidy);
                id(&mut u.goto);
            }
        }
        for t in &mut self.talks {
            id(&mut t.who);
            id(&mut t.place);
            id(&mut t.scene);
            t.when.iter_mut().for_each(tidy_cond);
        }
        for scene in &mut self.scenes {
            if let Some(c) = &mut scene.cutscene {
                tidy_cond(&mut c.when);
            }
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
                    Item::Quest { act, quest, objective } => {
                        id(act);
                        id(quest);
                        id(objective);
                        if act != "meet" {
                            objective.clear();
                        }
                    }
                    Item::Travel {} | Item::Return {} | Item::Letterbox { .. } => {}
                    Item::Explore { place } => id(place),
                    // (seconds and the like to three places, never less than none)
                    Item::Camera { x, y, zoom, secs } => {
                        *x = tidy_number(*x, 0.0, 1.0);
                        *y = tidy_number(*y, 0.0, 1.0);
                        *zoom = tidy_number(*zoom, 1.0, 20.0);
                        *secs = tidy_number(*secs, 0.0, 600.0);
                    }
                    Item::Shake { secs, strength } => {
                        *secs = tidy_number(*secs, 0.0, 600.0);
                        *strength = tidy_number(*strength, 0.0, 200.0);
                    }
                    Item::Wait { secs } => *secs = tidy_number(*secs, 0.0, 600.0),
                    Item::Fade { to, secs } => {
                        id(to);
                        *secs = tidy_number(*secs, 0.0, 600.0);
                    }
                    Item::Walk { who, slot, secs } => {
                        id(who);
                        id(slot);
                        *secs = tidy_number(*secs, 0.0, 600.0);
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
        // how long a cutscene block takes, left out when it is at once
        let seconds = |secs: f32| if secs == 0.0 { String::new() } else { format!(" | {}", secs) };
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
        if !self.player.is_empty() {
            out.push_str(&format!("player {}\n", self.player));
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
        let line = |out: &mut String, parts: Vec<String>| {
            out.push_str(parts.join(" | ").trim_end_matches([' ', '|']));
            out.push('\n');
        };
        if !self.quests.is_empty() {
            out.push('\n');
        }
        for q in &self.quests {
            let mut parts = vec![format!("quest {}", q.id), q.title.clone()];
            parts.extend(q.when.iter().map(|w| format!("when {}", cond_text(w))));
            parts.extend(q.done.iter().map(|d| format!("done {}", cond_text(d))));
            parts.extend(q.fail.iter().map(|f| format!("fail {}", cond_text(f))));
            parts.extend(q.by.map(|t| format!("by {}", time_text(t))));
            if q.hidden {
                parts.push("hidden".into());
            }
            line(&mut out, parts);
            if !q.about.is_empty() {
                out.push_str(&format!("about {} | {}\n", q.id, q.about));
            }
            for o in &q.objectives {
                let mut parts = vec![format!("objective {} {}", q.id, o.id), o.text.clone()];
                parts.extend(o.done.iter().map(|d| format!("done {}", cond_text(d))));
                if o.after {
                    parts.push("after".into());
                }
                if o.optional {
                    parts.push("optional".into());
                }
                line(&mut out, parts);
            }
            for (outcome, actions) in [("done", &q.on_done), ("fail", &q.on_fail)] {
                if !actions.is_empty() {
                    let list: Vec<String> = actions.iter().map(action_text).collect();
                    out.push_str(&format!("on quest {} {} | {}\n", q.id, outcome, list.join(" | ")));
                }
            }
        }
        if !self.recipes.is_empty() {
            out.push('\n');
        }
        for r in &self.recipes {
            let mut parts = vec![format!("recipe {}", r.id), r.label.clone()];
            if !r.inputs.is_empty() {
                parts.push(format!("needs {}", amounts_text(&r.inputs)));
            }
            if !r.tools.is_empty() {
                parts.push(format!("tools {}", r.tools.join(", ")));
            }
            if !r.outputs.is_empty() {
                parts.push(format!("makes {}", amounts_text(&r.outputs)));
            }
            if !r.place.is_empty() {
                parts.push(format!("at {}", r.place));
            }
            if r.minutes != 0 {
                parts.push(format!("takes {}", r.minutes));
            }
            parts.extend(r.known.iter().map(|k| format!("known {}", cond_text(k))));
            parts.extend(r.effects.iter().map(|a| format!("then {}", action_text(a))));
            line(&mut out, parts);
        }
        if let Some(m) = &self.map {
            out.push('\n');
            let mut parts = vec![format!("map {}", m.title)];
            if !m.image.is_empty() {
                parts.push(format!("image {}", m.image));
            }
            parts.extend(m.roam.iter().map(|r| format!("roam {}", cond_text(r))));
            line(&mut out, parts);
            for p in &m.places {
                let mut parts = vec![format!("map_place {}", p.place), p.label.clone(), format!("{} {}", p.x, p.y)];
                if !p.scene.is_empty() {
                    parts.push(format!("scene {}", p.scene));
                }
                parts.extend(p.show.iter().map(|c| format!("show {}", cond_text(c))));
                parts.extend(p.open.iter().map(|c| format!("open {}", cond_text(c))));
                if p.minutes != 0 {
                    parts.push(format!("minutes {}", p.minutes));
                }
                if !p.note.is_empty() {
                    parts.push(format!("note {}", p.note));
                }
                line(&mut out, parts);
            }
            for [a, b] in &m.paths {
                out.push_str(&format!("map_path {} {}\n", a, b));
            }
        }
        if !self.spots.is_empty() || !self.talks.is_empty() {
            out.push('\n');
        }
        for sp in &self.spots {
            let mut parts = vec![format!("spot {} {}", sp.place, sp.id), sp.label.clone(), format!("{} {} {} {}", sp.x, sp.y, sp.w, sp.h)];
            if !sp.look.is_empty() {
                parts.push(format!("look {}", sp.look));
            }
            parts.extend(sp.take.iter().map(|t| format!("take {} {}", t.thing, t.n)));
            parts.extend(sp.show.iter().map(|c| format!("show {}", cond_text(c))));
            if !sp.go.is_empty() {
                parts.push(format!("go {}", sp.go));
            }
            line(&mut out, parts);
            for u in &sp.uses {
                let mut parts = vec![format!("use {} {}", sp.place, sp.id), u.thing.clone()];
                parts.extend(u.when.iter().map(|c| format!("when {}", cond_text(c))));
                if !u.say.is_empty() {
                    parts.push(format!("say {}", u.say));
                }
                if !u.goto.is_empty() {
                    parts.push(format!("goto {}", u.goto));
                }
                parts.extend(u.effects.iter().map(action_text));
                if u.consume {
                    parts.push("consume".into());
                }
                line(&mut out, parts);
            }
        }
        for t in &self.talks {
            let mut parts = vec![format!("talk {}", t.who), t.place.clone(), t.scene.clone()];
            parts.extend(t.when.iter().map(|c| format!("when {}", cond_text(c))));
            line(&mut out, parts);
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
                if let Some(c) = &scene.cutscene {
                    let mut parts = vec![format!("cutscene {}", cond_text(&c.when))];
                    if !c.once {
                        parts.push("every".into());
                    }
                    if c.priority != 0 {
                        parts.push(format!("priority {}", c.priority));
                    }
                    out.push_str(&parts.join(" | "));
                    out.push('\n');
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
                    Item::Quest { act, quest, objective } => out.push_str(&format!("{}\n", format!("quest {} {} {}", act, quest, objective).trim_end())),
                    Item::Travel {} => out.push_str("travel\n"),
                    Item::Explore { place } => out.push_str(&format!("{}\n", format!("explore {}", place).trim_end())),
                    Item::Return {} => out.push_str("return\n"),
                    Item::Camera { x, y, zoom, secs } => out.push_str(&format!("camera {} {} {}{}\n", x, y, zoom, seconds(*secs))),
                    Item::Shake { secs, strength } => out.push_str(&format!("shake {} | {}\n", secs, strength)),
                    Item::Letterbox { on } => out.push_str(&format!("letterbox {}\n", if *on { "on" } else { "off" })),
                    Item::Wait { secs } => out.push_str(&format!("wait {}\n", secs)),
                    Item::Fade { to, secs } => out.push_str(&format!("fade {}{}\n", to, seconds(*secs))),
                    Item::Walk { who, slot, secs } => out.push_str(&format!("walk {} {}{}\n", who, slot, seconds(*secs))),
                    Item::Comment { text } => comment(&mut out, text),
                }
            }
        }
        out
    }

    /// Where a scene's flow can go next: (target label, falls-through?).
    fn exits(&self, i: usize) -> Vec<String> {
        let mut out = Vec::new();
        // can flow run off the end of this scene? (a cutscene goes back to where it was instead)
        let mut open = self.scenes[i].cutscene.is_none();
        for (ii, item) in self.scenes[i].items.iter().enumerate() {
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
                Item::Travel {} => {
                    let (targets, settled) = self.travel_exits();
                    out.extend(targets);
                    if settled {
                        open = false;
                        break;
                    }
                }
                Item::Explore { .. } => {
                    let (targets, settled) = self.explore_exits(self.explore_place(i, ii).as_deref());
                    out.extend(targets);
                    if settled {
                        open = false;
                        break;
                    }
                }
                Item::Return {} if self.scenes[i].cutscene.is_some() => {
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
                Item::Say { .. } | Item::Choice { .. } | Item::Card { .. } | Item::End { .. } | Item::Travel {} | Item::Explore { .. } => return out,
                // (a cutscene goes back to where it was, which was showing something)
                Item::Return {} if self.scenes[i].cutscene.is_some() => return out,
                _ => {}
            }
        }
        if self.scenes[i].cutscene.is_none() {
            out.push(self.scenes.get(i + 1).map(|s| s.label.clone()).unwrap_or_default());
        }
        out
    }

    /// The place an Explore block (item `ii` of scene `si`) explores, or any
    /// other block is shown over: the one an Explore names, else the last
    /// background set before it in its scene (none:
    /// wherever the story was when it came there, which cannot be told here).
    fn explore_place(&self, si: usize, ii: usize) -> Option<String> {
        let items = &self.scenes[si].items;
        match items.get(ii) {
            Some(Item::Explore { place }) if !place.is_empty() => Some(place.clone()),
            _ => items[..ii.min(items.len())].iter().rev().find_map(|it| if let Item::Bg { name } = it { Some(name.clone()) } else { None }),
        }
    }

    /// Where exploring a place (none: anywhere) can lead: the scenes its
    /// hotspots go to and the people there can be talked into, and whether
    /// the story surely stops there (a spot that leads on is always there to
    /// click; with nothing that leads on, the story would go straight on).
    fn explore_exits(&self, place: Option<&str>) -> (Vec<String>, bool) {
        let here = |p: &str| place.map_or(true, |at| at == p);
        let mut targets = Vec::new();
        let mut settled = false;
        for sp in self.spots.iter().filter(|sp| here(&sp.place)) {
            // (with nothing in hand a click tries the uses for clicking first, as click_spot does:
            // one with no condition always answers, so its door and the uses after it are never reached,
            // and one that may answer without a goto keeps the door from being a sure way on)
            let plain = |u: &SpotUse| u.thing.is_empty();
            let first_sure = sp.uses.iter().position(|u| plain(u) && u.when.is_none());
            for (k, u) in sp.uses.iter().enumerate().filter(|(_, u)| !u.goto.is_empty()) {
                if plain(u) && first_sure.map_or(false, |f| k > f) {
                    continue;
                }
                targets.push(u.goto.clone());
                // (an earlier use for clicking that may answer without a goto comes first, condition or not)
                let blocked = sp.uses[..k].iter().any(|e| plain(e) && e.goto.is_empty());
                settled |= sp.show.is_none() && u.when.is_none() && plain(u) && !blocked;
            }
            if !sp.go.is_empty() && first_sure.is_none() {
                targets.push(sp.go.clone());
                settled |= sp.show.is_none() && !sp.uses.iter().any(|u| plain(u) && u.goto.is_empty());
            }
        }
        // (whether someone is there to talk to depends on the time and their goals)
        targets.extend(self.talks.iter().filter(|t| t.place.is_empty() || here(&t.place)).map(|t| t.scene.clone()));
        (targets, settled)
    }

    /// Whether an 'every' cutscene would play again and again: `Some(true)`
    /// if what it does leaves its own condition holding, `Some(false)` if
    /// nothing in it changes what the condition tests, `None` if it changes
    /// it some other way (or leaves for good by a jump).
    fn cutscene_loop(&self, scene: &Scene, when: &Cond) -> Option<bool> {
        let holds = |v: i32| match when.op.as_str() {
            "==" => v == when.val,
            "!=" => v != when.val,
            ">=" => v >= when.val,
            "<=" => v <= when.val,
            ">" => v > when.val,
            _ => v < when.val,
        };
        // the last change it makes to what is tested: Some(stays true?), or None when that cannot be told
        let mut last: Option<Option<bool>> = None;
        // (each time it plays, its own seen.<label> goes up by one before anything in it is done)
        if when.var == format!("seen.{}", scene.label) {
            last = Some(match when.op.as_str() {
                ">=" | ">" => Some(true),
                "<=" | "<" => Some(false),
                _ => None,
            });
        }
        let (who, thing) = when.var.split_once('.').unwrap_or(("", ""));
        for item in &scene.items {
            let change = match item {
                // (what comes after a return is never done)
                Item::Return {} => break,
                // (where it may go, and what that changes, cannot be told from here)
                Item::Goto { .. } | Item::If { .. } | Item::Choice { .. } | Item::Travel {} | Item::Explore { .. } => return None,
                Item::Set { var, n } if *var == when.var => Some(holds(*n)),
                Item::Add { var, n } if *var == when.var && *n != 0 => match when.op.as_str() {
                    ">=" | ">" => Some(*n > 0),
                    "<=" | "<" => Some(*n < 0),
                    _ => None,
                },
                Item::Event { name, on } if when.var == format!("event.{}", name) => Some(holds(*on as i32)),
                Item::Give { from, to, thing: t, .. } | Item::Copy { from, to, thing: t, .. } if t == thing && (from == who || to == who) => None,
                Item::Grant { who: w, thing: t, .. } if t == thing && w == who => None,
                Item::Trade { a, b, thing: t, thing2: t2, .. } if (t == thing || t2 == thing) && (a == who || b == who) => None,
                Item::Quest { quest, .. } if when.var.starts_with(&format!("quest.{}", quest)) => None,
                Item::Time { .. } | Item::Pass { .. } if matches!(when.var.as_str(), "clock" | "day") => None,
                _ => continue,
            };
            last = Some(change);
        }
        match last {
            None => Some(false),
            Some(Some(true)) => Some(true),
            Some(_) => None,
        }
    }

    /// Where a Travel block can lead: every map place's scene, and whether
    /// the story surely stops there (some place is always shown and open;
    /// with none open, the story would go straight on past it).
    fn travel_exits(&self) -> (Vec<String>, bool) {
        let places = self.map.as_ref().map_or(&[][..], |m| &m.places[..]);
        let targets = places.iter().map(|p| p.scene.clone()).collect();
        (targets, places.iter().any(|p| p.show.is_none() && p.open.is_none()))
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
        self.adventure_problems(&push, &vars, &labels, bgs);
        self.spot_problems(&push, &vars, &labels, bgs);
        self.unseen_problems(&push);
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
                    Item::Quest { act, quest, objective } => {
                        if !QUEST_ACTS.contains(&act.as_str()) {
                            err(format!("a quest block is start, done, fail or meet, not '{}'", act));
                        }
                        match self.quests.iter().find(|q| q.id == *quest) {
                            None if quest.is_empty() => err("which quest is not chosen".into()),
                            None => err(format!("unknown quest '{}'", quest)),
                            Some(q) if act == "meet" && !q.objectives.iter().any(|o| o.id == *objective) => {
                                err(if objective.is_empty() { "which objective is met is not chosen".to_string() } else { format!("quest '{}' has no objective '{}'", quest, objective) })
                            }
                            _ => {}
                        }
                    }
                    Item::Explore { place } => {
                        if !place.is_empty() && !bgs.contains(&place.as_str()) {
                            err(format!("explores a place that does not exist: '{}'", place));
                        } else if let Some(at) = self.explore_place(si, i) {
                            let (targets, settled) = self.explore_exits(Some(&at));
                            let clickable = self.spots.iter().any(|sp| sp.place == at) || self.talks.iter().any(|t| t.place.is_empty() || t.place == at);
                            if !clickable {
                                err(format!("there is nothing to click in '{}': give it hotspots in the hotspot editor", at));
                            } else if targets.is_empty() {
                                err(format!("nothing in '{}' leads on (a spot that goes somewhere, a use with a goto, or someone to talk to), so the player would be stuck there", at));
                            } else if settled {
                                ended = true;
                            } else {
                                push("warning", s, Some(i), format!("everything that leads on from '{}' has a condition, needs someone there or may be answered first by a click that leads nowhere: if none leads on, the story goes straight on past this", at));
                            }
                        }
                    }
                    Item::Return {} => {
                        if scene.cutscene.is_some() {
                            ended = true;
                        } else if self.scenes.iter().all(|sc| sc.cutscene.is_none()) {
                            push("warning", s, Some(i), "a return ends a cutscene, and the story has none: it does nothing".into());
                        }
                    }
                    Item::Camera { x, y, zoom, secs } => {
                        if !((0.0..=1.0).contains(x) && (0.0..=1.0).contains(y)) {
                            err(format!("the camera's point must be from 0 to 1 across and down ({} {})", x, y));
                        }
                        if !(1.0..=20.0).contains(zoom) {
                            err(format!("the camera's zoom must be from 1 (the whole picture) to 20, not {}", zoom));
                        }
                        if !(0.0..=600.0).contains(secs) {
                            err("the camera's move must take from 0 to 600 seconds".into());
                        }
                    }
                    Item::Shake { secs, strength } => {
                        if !(*secs > 0.0 && *secs <= 600.0) {
                            err("a shake needs to last a while (up to 600 seconds)".into());
                        }
                        if !(*strength > 0.0 && *strength <= 200.0) {
                            err("a shake needs a strength, in pixels (up to 200)".into());
                        }
                    }
                    Item::Wait { secs } => {
                        if !(*secs > 0.0 && *secs <= 600.0) {
                            err("a wait needs a number of seconds (up to 600)".into());
                        }
                    }
                    Item::Fade { to, secs } => {
                        if !FADES.contains(&to.as_str()) {
                            err(format!("a fade is to black, white or in, not '{}'", to));
                        }
                        if !(0.0..=600.0).contains(secs) {
                            err("a fade must take from 0 to 600 seconds".into());
                        }
                    }
                    Item::Walk { who, slot, secs } => {
                        match chars.get(who.as_str()) {
                            None => err(format!("unknown character '{}'", who)),
                            Some(c) if c.sprite.is_empty() => err(format!("'{}' has no portrait to walk across the stage", who)),
                            _ => {}
                        }
                        if !SLOTS.contains(&slot.as_str()) {
                            err(format!("unknown position '{}'", slot));
                        }
                        if !(0.0..=600.0).contains(secs) {
                            err("a walk must take from 0 to 600 seconds".into());
                        }
                    }
                    Item::Letterbox { .. } => {}
                    Item::Travel {} => match &self.map {
                        None => err("the story has no map to travel on: make one in the Map view".into()),
                        Some(m) if m.places.is_empty() => err("the map has no places to travel to".into()),
                        Some(_) => {
                            let (_, settled) = self.travel_exits();
                            if settled {
                                ended = true;
                            } else {
                                push("warning", s, Some(i), "every place on the map has a condition: if none is open the story goes straight on past this".into());
                            }
                        }
                    },
                    Item::Comment { text } => {
                        if text.starts_with("UNPARSED: ") {
                            err("this line could not be understood".into());
                        }
                    }
                }
            }
            if let Some(c) = &scene.cutscene {
                if let Some(msg) = self.goal_cond_problem(&c.when, &vars, bgs) {
                    push("error", s, None, format!("the cutscene's condition: {}", msg));
                } else if !c.once {
                    match self.cutscene_loop(scene, &c.when) {
                        Some(true) => push("error", s, None, format!("the cutscene keeps its own condition ('{}') true, so with 'every' it would play again and again: make it change that, or play it once", c.when.var)),
                        Some(false) => push("warning", s, None, format!("nothing in the cutscene changes what it tests ('{}'): with 'every', it plays again after every line while that holds", c.when.var)),
                        None => {}
                    }
                }
            }
            if !ended && si + 1 == self.scenes.len() && scene.cutscene.is_none() {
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
        // (a cutscene plays by itself, when its condition holds)
        stack.extend(self.scenes.iter().enumerate().filter(|(_, sc)| sc.cutscene.is_some()).map(|(i, _)| i));
        // (a map the player may open at any time leads to all its places' scenes)
        if let Some(m) = self.map.as_ref().filter(|m| m.roam.is_some()) {
            stack.extend(m.places.iter().filter_map(|p| index.get(p.scene.as_str()).copied()));
        }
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
    /// A scene's Quest block (carried out by the VM; never handed to the game).
    Quest { act: String, quest: String, objective: String },
    /// The player picks a place on the map: the game shows `Vm::map_places` and calls `Vm::travel`.
    Travel,
    /// The player explores this place (worked out already: never ""): the game
    /// shows `Vm::spots_here` and `Vm::talkers_here`, and calls `Vm::click_spot`
    /// or `Vm::talk_to` until one leads on.
    Explore(String),
    /// The end of a cutscene (carried out by the VM; never handed to the game).
    Return,
    /// Pan and zoom the background (see `Item::Camera`).
    #[allow(dead_code)] // (the presentation blocks are passed by until the game draws them)
    Camera { x: f32, y: f32, zoom: f32, secs: f32 },
    #[allow(dead_code)]
    Shake { secs: f32, strength: f32 },
    #[allow(dead_code)]
    Letterbox(bool),
    /// A pause, in seconds.
    #[allow(dead_code)]
    Wait(f32),
    /// To "black", "white" or "in".
    #[allow(dead_code)]
    Fade { to: String, secs: f32 },
    /// Someone on stage crosses to another position.
    #[allow(dead_code)]
    Walk { who: String, slot: usize, secs: f32 },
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
    /// The character the player plays ("" none).
    pub player: String,
    pub quests: Vec<QuestDef>,
    pub recipes: Vec<RecipeDef>,
    pub map: Option<MapDef>,
    pub spots: Vec<SpotDef>,
    pub talks: Vec<TalkDef>,
    /// The scenes that play by themselves, and when, in the order the story lists them.
    pub cutscenes: Vec<(String, CutsceneDef)>,
}

/// Something a starting state or the console can set, as `Script::settable`
/// finds it in the story (see `Vm::apply_set` for what the numbers mean).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settable {
    /// A story property.
    Var(String),
    /// An event, by its bare name: on for any number but 0.
    Event(String),
    /// A character's goal: 0 not ended, 1 succeeded, -1 failed.
    Goal { who: String, id: String },
    /// How much of a thing a character has.
    Has { who: String, thing: String },
    /// The player's quest: 0 not taken up, 1 under way, 2 succeeded, -1 failed.
    Quest(String),
    /// A quest's objective: met for any number but 0.
    Objective { quest: String, id: String },
    /// Arrivals at a map place.
    Visited(String),
    /// How many times a recipe has been made.
    Crafted(String),
    /// How many times a cutscene has played.
    Seen(String),
    /// A hotspot whose thing has been taken (1).
    Spot { place: String, id: String },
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
            Some(("quest", id)) => {
                let objective = name["quest.".len()..].split_once('.').map_or("", |(_, o)| o);
                match self.quests.iter().find(|q| q.id == id) {
                    None => Some(format!("'{}' asks after a quest '{}' that the story does not have", name, id)),
                    Some(q) if !objective.is_empty() && !q.objectives.iter().any(|o| o.id == objective) => Some(format!("'{}' names an objective that quest '{}' does not have", name, id)),
                    _ => None,
                }
            }
            Some(("crafted", id)) if !self.recipes.iter().any(|r| r.id == id) => Some(format!("'{}' counts a recipe that the story does not have", name)),
            Some(("visited", place)) if !bgs.contains(&place) => Some(format!("'{}' names a place that does not exist", name)),
            Some(("spot", place)) => {
                let id = name.rsplit_once('.').map_or("", |(_, id)| id);
                (!self.spots.iter().any(|sp| sp.place == place && sp.id == id)).then(|| format!("'{}' names a spot that the story does not have", name))
            }
            Some(("seen", label)) => match self.scenes.iter().find(|sc| sc.label == label) {
                None => Some(format!("'{}' counts the plays of a scene that does not exist", name)),
                Some(sc) if sc.cutscene.is_none() => Some(format!("'{}' counts the plays of a cutscene, and '{}' is not one", name, label)),
                _ => None,
            },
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
            "craft" => {
                if a.thing.is_empty() {
                    out.push("'craft' needs a recipe".into());
                } else if !self.recipes.iter().any(|r| r.id == a.thing) {
                    out.push(format!("unknown recipe '{}'", a.thing));
                }
                // (a goal's character makes it; anywhere else, the player)
                if me.map_or(true, str::is_empty) && self.player.is_empty() {
                    out.push("'craft' here is done by the player, and the story has no player character".into());
                }
            }
            _ => {}
        }
        out
    }

    /// What is wrong with the player character, quests, recipes and the map.
    fn adventure_problems(&self, push: &dyn Fn(&'static str, &str, Option<usize>, String), vars: &HashSet<&str>, labels: &HashSet<&str>, bgs: &[&str]) {
        let error = |msg: String| push("error", "", None, msg);
        let warn = |msg: String| push("warning", "", None, msg);
        let cond = |at: &str, c: &Cond| {
            if let Some(msg) = self.goal_cond_problem(c, vars, bgs) {
                error(format!("{}: {}", at, msg));
            }
        };
        let actions = |at: &str, list: &[Action], me: Option<&str>, allowed: &[&str]| {
            for (i, a) in list.iter().enumerate() {
                for msg in self.action_problems(a, me, allowed, vars, bgs) {
                    error(format!("{} {}: {}", at, i + 1, msg));
                }
            }
        };
        let scene = |at: &str, label: &str| {
            if label.is_empty() {
                error(format!("{} goes to no scene", at));
            } else if !labels.contains(label) {
                error(format!("{} goes to '{}', which does not exist", at, label));
            }
        };
        let place = |at: &str, p: &str| {
            if !bgs.contains(&p) {
                error(format!("{} names a place that does not exist: '{}'", at, p));
            }
        };
        if !self.player.is_empty() && !self.characters.iter().any(|c| c.id == self.player) {
            error(format!("the player character '{}' is not a character", self.player));
        }
        // names that conditions read in their own way
        for (word, used) in [("quest", !self.quests.is_empty()), ("crafted", !self.recipes.is_empty()), ("visited", self.map.is_some())] {
            if self.characters.iter().any(|c| c.id == word && (used || (word == "quest" && !c.goals.is_empty()))) {
                error(format!("a character cannot have the id '{}' here: '{}.x' means something else", word, word));
            }
        }
        // the player's quests
        let player = Some(self.player.as_str()).filter(|p| !p.is_empty());
        let mut ids = HashSet::new();
        let blocks: Vec<(&str, &str)> = self.scenes.iter().flat_map(|s| &s.items).filter_map(|i| if let Item::Quest { act, quest, .. } = i { Some((act.as_str(), quest.as_str())) } else { None }).collect();
        for q in &self.quests {
            let at = format!("quest '{}'", q.id);
            if !valid_id(&q.id) {
                error(format!("a quest's id '{}' is not usable (letters, digits and _ only)", q.id));
            }
            if !ids.insert(q.id.as_str()) {
                error(format!("two quests are called '{}'", q.id));
            }
            if q.title.is_empty() {
                warn(format!("{} has no title to show in the journal", at));
            }
            if q.by.is_some() && self.clock.is_none() {
                error(format!("{} has a deadline but the story keeps no clock: give it one under Scenes > This story", at));
            }
            for (what, c) in q.when.iter().map(|w| ("when it is taken up", w)).chain(q.fail.iter().map(|f| ("failing", f))).chain(q.done.iter().map(|d| ("success", d))) {
                cond(&format!("{}, {}", at, what), c);
            }
            if q.when.is_none() && !blocks.iter().any(|(act, id)| *id == q.id && *act != "meet") {
                warn(format!("{} is never taken up: it has no condition for it, and no Quest block starts it", at));
            }
            let mut seen = HashSet::new();
            for (i, o) in q.objectives.iter().enumerate() {
                let here = format!("{}, objective '{}'", at, o.id);
                if !valid_id(&o.id) {
                    error(format!("{} has an objective whose id '{}' is not usable (letters, digits and _ only)", at, o.id));
                }
                if !seen.insert(o.id.as_str()) {
                    error(format!("{} has two objectives called '{}'", at, o.id));
                }
                if o.text.is_empty() {
                    warn(format!("{} has no text for the journal", here));
                }
                if o.after && i == 0 {
                    warn(format!("{} comes after the one before it, but it is the first", here));
                }
                if let Some(c) = &o.done {
                    cond(&here, c);
                } else if !self.scenes.iter().flat_map(|s| &s.items).any(|it| matches!(it, Item::Quest { act, quest, objective } if act == "meet" && *quest == q.id && *objective == o.id)) {
                    warn(format!("{} is never met: it has no condition, and no Quest block meets it", here));
                }
            }
            if q.done.is_empty() && q.objectives.iter().all(|o| o.optional) {
                warn(format!("{} has no objectives that must be met and no conditions for success, so it succeeds as soon as it is taken up", at));
            }
            actions(&format!("{}, when it succeeds", at), &q.on_done, player, &QUEST_ACTIONS);
            actions(&format!("{}, when it fails", at), &q.on_fail, player, &QUEST_ACTIONS);
        }
        // crafting
        if !self.recipes.is_empty() && self.player.is_empty() {
            error("the story has recipes but no player character to make them: choose one under Scenes > This story".into());
        }
        let thing = |at: &str, id: &str| {
            if id.is_empty() {
                error(format!("{} has a thing not filled in", at));
            } else if !self.things.iter().any(|t| t.id == id) {
                error(format!("{}: unknown attribute, item or information '{}'", at, id));
            }
        };
        ids.clear();
        for r in &self.recipes {
            let at = format!("recipe '{}'", r.id);
            if !valid_id(&r.id) {
                error(format!("a recipe's id '{}' is not usable (letters, digits and _ only)", r.id));
            }
            if !ids.insert(r.id.as_str()) {
                error(format!("two recipes are called '{}'", r.id));
            }
            if r.label.is_empty() {
                warn(format!("{} has no label to show on the crafting screen", at));
            }
            for a in r.inputs.iter().chain(&r.outputs) {
                thing(&at, &a.thing);
                if a.n < 1 {
                    error(format!("{}: '{}' needs an amount of at least 1", at, a.thing));
                }
            }
            for t in &r.tools {
                thing(&at, t);
            }
            let mut uses = HashSet::new();
            for t in r.inputs.iter().map(|a| a.thing.as_str()).chain(r.tools.iter().map(String::as_str)) {
                if !uses.insert(t) {
                    warn(format!("{} names '{}' twice among what it needs", at, t));
                }
            }
            if r.outputs.is_empty() && r.effects.is_empty() {
                warn(format!("{} makes nothing", at));
            }
            if r.inputs.is_empty() && r.tools.is_empty() {
                warn(format!("{} needs nothing at all, so it can be made again and again from nothing", at));
            }
            if !r.place.is_empty() {
                place(&at, &r.place);
            }
            if r.minutes < 0 {
                error(format!("{} cannot take less than no time", at));
            } else if r.minutes > 0 && self.clock.is_none() {
                warn(format!("{} takes {} minutes, but the story keeps no clock, so it takes none", at, r.minutes));
            }
            if let Some(c) = &r.known {
                cond(&format!("{}, when it is known", at), c);
            }
            actions(&format!("{}, effect", at), &r.effects, Some(""), &RECIPE_ACTIONS);
        }
        // the map
        let Some(m) = &self.map else { return };
        if !m.image.is_empty() {
            place("the map's picture", &m.image);
        }
        if let Some(c) = &m.roam {
            cond("the map, when it can be opened", c);
        }
        let mut on_map = HashSet::new();
        for p in &m.places {
            let at = format!("map place '{}'", p.place);
            place(&at, &p.place);
            if !on_map.insert(p.place.as_str()) {
                error(format!("'{}' is on the map twice", p.place));
            }
            if p.label.is_empty() {
                warn(format!("{} has no label", at));
            }
            if !(p.x.is_finite() && p.y.is_finite() && (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y)) {
                error(format!("{} is off the map: its position must be from 0 to 1 across and down ({} {})", at, p.x, p.y));
            }
            scene(&at, &p.scene);
            for (what, c) in p.show.iter().map(|c| ("when it is shown", c)).chain(p.open.iter().map(|c| ("when it is open", c))) {
                cond(&format!("{}, {}", at, what), c);
            }
            if p.minutes < 0 {
                error(format!("{}: a journey cannot take less than no time", at));
            } else if p.minutes > 0 && self.clock.is_none() {
                warn(format!("{}: the journey takes {} minutes, but the story keeps no clock, so it takes none", at, p.minutes));
            }
        }
        let mut roads = HashSet::new();
        for [a, b] in &m.paths {
            for end in [a, b] {
                if !on_map.contains(end.as_str()) {
                    error(format!("a path on the map goes to '{}', which is not on the map", end));
                }
            }
            if a == b {
                warn(format!("a path on the map goes from '{}' to itself", a));
            } else if !roads.insert(if a < b { (a, b) } else { (b, a) }) {
                warn(format!("the map has the path between '{}' and '{}' twice", a, b));
            }
        }
        let travels = self.scenes.iter().flat_map(|s| &s.items).any(|i| matches!(i, Item::Travel {}));
        if !m.places.is_empty() && !travels && m.roam.is_none() {
            warn("the map is never opened: no scene has a Travel block, and the player is never allowed to roam".into());
        }
    }

    /// What is wrong with the hotspots, what using things on them does, and who can be talked to.
    /// What the story asks for that the player would never see: meters past
    /// the four the screen has room for, hotspots and exploring in a place
    /// shown in 3D (which shows its painting to explore), and camera, shake
    /// and walk blocks over a 3D place (which they do not move).
    fn unseen_problems(&self, push: &dyn Fn(&'static str, &str, Option<usize>, String)) {
        let meters: Vec<&str> = self.vars.iter().filter(|v| v.meter > 0).map(|v| v.id.as_str()).collect();
        if meters.len() > 4 {
            push("warning", "", None, format!("only the first four meters are shown on screen ({} are not)", meters[4..].join(", ")));
        }
        let explore_3d = |place: &str| format!("place {} is 3D, but exploring it shows its painting", place);
        let mut told = BTreeSet::new();
        for (si, scene) in self.scenes.iter().enumerate() {
            for (i, item) in scene.items.iter().enumerate() {
                let staged = matches!(item, Item::Camera { .. } | Item::Shake { .. } | Item::Walk { .. });
                if !staged && !matches!(item, Item::Explore { .. }) {
                    continue;
                }
                let Some(place) = self.explore_place(si, i).filter(|p| self.is_3d(p)) else { continue };
                if staged {
                    push("warning", &scene.label, Some(i), format!("camera/shake/walk have no effect in the 3D place {}", place));
                } else if told.insert(place.clone()) {
                    push("warning", &scene.label, Some(i), explore_3d(&place));
                }
            }
        }
        let spotted: BTreeSet<&str> = self.spots.iter().map(|sp| sp.place.as_str()).filter(|p| self.is_3d(p) && !told.contains(*p)).collect();
        for place in spotted {
            push("warning", "", None, explore_3d(place));
        }
    }

    fn spot_problems(&self, push: &dyn Fn(&'static str, &str, Option<usize>, String), vars: &HashSet<&str>, labels: &HashSet<&str>, bgs: &[&str]) {
        let error = |msg: String| push("error", "", None, msg);
        let warn = |msg: String| push("warning", "", None, msg);
        let cond = |at: &str, c: &Cond| {
            if let Some(msg) = self.goal_cond_problem(c, vars, bgs) {
                error(format!("{}: {}", at, msg));
            }
        };
        let scene = |at: &str, label: &str| {
            if !labels.contains(label) {
                error(format!("{} goes to '{}', which does not exist", at, label));
            }
        };
        let item = |at: &str, id: &str| {
            if !self.things.iter().any(|t| t.id == id) {
                error(format!("{}: unknown attribute, item or information '{}'", at, id));
            }
        };
        let player = Some(self.player.as_str()).filter(|p| !p.is_empty());
        for (word, used) in [("spot", !self.spots.is_empty()), ("seen", self.scenes.iter().any(|sc| sc.cutscene.is_some()))] {
            if used && self.characters.iter().any(|c| c.id == word) {
                error(format!("a character cannot have the id '{}' here: '{}.x' means something else", word, word));
            }
        }
        let mut ids = HashSet::new();
        for sp in &self.spots {
            let at = format!("spot '{} {}'", sp.place, sp.id);
            if !bgs.contains(&sp.place.as_str()) {
                error(format!("{} is in a place that does not exist: '{}'", at, sp.place));
            }
            if !valid_id(&sp.id) {
                error(format!("a spot's id '{}' is not usable (letters, digits and _ only)", sp.id));
            }
            if !ids.insert((sp.place.as_str(), sp.id.as_str())) {
                error(format!("'{}' has two spots called '{}'", sp.place, sp.id));
            }
            if sp.label.is_empty() {
                warn(format!("{} has no label to show under the cursor", at));
            }
            let inside = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
            if ![sp.x, sp.y, sp.w, sp.h].into_iter().all(inside) || sp.w <= 0.0 || sp.h <= 0.0 || sp.x + sp.w > 1.0001 || sp.y + sp.h > 1.0001 {
                error(format!("{} must be a box with some width and height inside the picture (0 to 1 across and down): {} {} {} {}", at, sp.x, sp.y, sp.w, sp.h));
            }
            if let Some(c) = &sp.show {
                cond(&format!("{}, when it is there", at), c);
            }
            if let Some(t) = &sp.take {
                if t.thing.is_empty() {
                    error(format!("{}: what is taken is not chosen", at));
                } else {
                    item(&at, &t.thing);
                }
                if t.n < 1 {
                    error(format!("{}: what is taken needs an amount of at least 1", at));
                }
                if player.is_none() {
                    error(format!("{} is taken into the inventory, and the story has no player character: choose one under Scenes > This story", at));
                }
            }
            if !sp.go.is_empty() {
                scene(&at, &sp.go);
            }
            if sp.look.is_empty() && sp.take.is_none() && sp.go.is_empty() && sp.uses.is_empty() {
                warn(format!("{} does nothing when it is clicked: give it something to say, to take, somewhere to go or a use", at));
            }
            let mut always = HashSet::new();
            for (i, u) in sp.uses.iter().enumerate() {
                let here = format!("{}, use {}", at, i + 1);
                if !u.thing.is_empty() {
                    item(&here, &u.thing);
                    if player.is_none() {
                        error(format!("{} is of something from the inventory, and the story has no player character", here));
                    }
                } else if u.consume {
                    warn(format!("{} uses nothing up: it is for clicking the spot with nothing in hand", here));
                }
                if let Some(c) = &u.when {
                    cond(&here, c);
                }
                if !u.goto.is_empty() {
                    scene(&here, &u.goto);
                }
                for (j, a) in u.effects.iter().enumerate() {
                    for msg in self.action_problems(a, player, &SPOT_ACTIONS, vars, bgs) {
                        error(format!("{}, effect {}: {}", here, j + 1, msg));
                    }
                }
                if u.say.is_empty() && u.effects.is_empty() && u.goto.is_empty() && !u.consume {
                    warn(format!("{} does nothing", here));
                }
                if !always.insert(u.thing.as_str()) {
                    warn(format!("{} is never used: one before it, with no condition, is for the same {}", here, if u.thing.is_empty() { "click".to_string() } else { format!("'{}'", u.thing) }));
                } else if u.when.is_some() {
                    always.remove(u.thing.as_str());
                }
            }
        }
        for t in &self.talks {
            let at = format!("talking to {}", t.who);
            match self.characters.iter().find(|c| c.id == t.who) {
                None => error(format!("{} names someone who is not a character", at)),
                Some(c) if c.sprite.is_empty() => warn(format!("{}: they have no portrait to click", at)),
                Some(c) if c.schedule.is_empty() && c.interrupts.is_empty() && c.goals.iter().all(|g| !g.steps.iter().any(|a| a.act == "go")) => {
                    warn(format!("{}: they keep no schedule, so are never found anywhere to be talked to", at))
                }
                _ => {}
            }
            if t.who == self.player && !t.who.is_empty() {
                error(format!("{}: that is the player character", at));
            }
            if !t.place.is_empty() && !bgs.contains(&t.place.as_str()) {
                error(format!("{} names a place that does not exist: '{}'", at, t.place));
            }
            if t.scene.is_empty() {
                error(format!("{} goes to no scene", at));
            } else {
                scene(&at, &t.scene);
            }
            if let Some(c) = &t.when {
                cond(&at, c);
            }
        }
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
                    Item::Quest { act, quest, objective } => Cmd::Quest { act, quest, objective },
                    Item::Travel {} => Cmd::Travel,
                    Item::Explore { place } => Cmd::Explore(place),
                    Item::Return {} => Cmd::Return,
                    Item::Camera { x, y, zoom, secs } => Cmd::Camera { x, y, zoom, secs },
                    Item::Shake { secs, strength } => Cmd::Shake { secs, strength },
                    Item::Letterbox { on } => Cmd::Letterbox(on),
                    Item::Wait { secs } => Cmd::Wait(secs),
                    Item::Fade { to, secs } => Cmd::Fade { to, secs },
                    Item::Walk { who, slot: s, secs } => match slot(&s) {
                        Some(slot) => Cmd::Walk { who, slot, secs },
                        None => continue,
                    },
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
        Script {
            title: doc.title.clone(),
            subtitle: doc.subtitle.clone(),
            cmds,
            labels,
            characters,
            vars: doc.vars.clone(),
            world,
            clock: doc.clock.clone(),
            things: doc.things.clone(),
            scenes,
            cheats: doc.cheats.clone(),
            player: doc.player.clone(),
            quests: doc.quests.clone(),
            recipes: doc.recipes.clone(),
            map: doc.map.clone(),
            spots: doc.spots.clone(),
            talks: doc.talks.clone(),
            cutscenes: doc.scenes.iter().filter_map(|sc| sc.cutscene.clone().map(|c| (sc.label.clone(), c))).collect(),
        }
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
        for q in &self.quests {
            q.when.iter().chain(&q.done).chain(&q.fail).chain(q.objectives.iter().filter_map(|o| o.done.as_ref())).for_each(&mut tested);
        }
        self.recipes.iter().filter_map(|r| r.known.as_ref()).for_each(&mut tested);
        if let Some(m) = &self.map {
            m.roam.iter().chain(m.places.iter().flat_map(|p| p.show.iter().chain(&p.open))).for_each(&mut tested);
        }
        for sp in &self.spots {
            sp.show.iter().chain(sp.uses.iter().filter_map(|u| u.when.as_ref())).for_each(&mut tested);
        }
        self.talks.iter().filter_map(|t| t.when.as_ref()).chain(self.cutscenes.iter().map(|(_, c)| &c.when)).for_each(&mut tested);
        names.extend(self.cmds.iter().filter_map(|c| if let Cmd::Event(name, _) = c { Some(name.clone()) } else { None }));
        // ... and those that goals and cheat codes start or end
        let actions = self.characters.iter().flat_map(|c| &c.goals).flat_map(|g| g.steps.iter().chain(&g.on_done).chain(&g.on_fail)).chain(self.cheats.iter().flat_map(|c| &c.effects));
        let actions = actions.chain(self.quests.iter().flat_map(|q| q.on_done.iter().chain(&q.on_fail))).chain(self.recipes.iter().flat_map(|r| &r.effects));
        let actions = actions.chain(self.spots.iter().flat_map(|sp| &sp.uses).flat_map(|u| &u.effects));
        names.extend(actions.filter(|a| a.act == "event" && !a.var.is_empty()).map(|a| a.var.clone()));
        names
    }

    /// What a name given from outside the story (a starting state, the
    /// console) can set, checked against what the story has. Takes the
    /// names conditions use: a property, `event.x` (or just `x`) for an
    /// event, `goal.<who>.<id>`, `<who>.<thing>`, `quest.<id>`,
    /// `quest.<id>.<objective>`, `visited.<place>`, `crafted.<recipe>`,
    /// `seen.<cutscene>` and `spot.<place>.<id>`.
    pub fn settable(&self, id: &str) -> Result<Settable, String> {
        if self.var_def(id).is_some() {
            return Ok(Settable::Var(id.to_string()));
        }
        let events = self.event_names();
        let event = id.strip_prefix("event.").unwrap_or(id);
        if events.contains(event) {
            return Ok(Settable::Event(event.to_string()));
        }
        if let Some(found) = self.special_settable(id) {
            return Ok(found);
        }
        // `q.key` is how conditions name what someone has
        if let Some((who, thing)) = id.split_once('.').filter(|(w, t)| self.character(w).is_some() && self.things.iter().any(|d| d.id == *t)) {
            return Ok(Settable::Has { who: who.to_string(), thing: thing.to_string() });
        }
        Err(format!("the story has no property, event, goal, quest, objective, place, recipe, cutscene or hotspot called '{}'", id))
    }

    /// The part of `settable` for the names with a prefix of their own
    /// (`goal.`, `quest.`, `visited.`, `crafted.`, `seen.`, `spot.`), when
    /// they name something the story has.
    fn special_settable(&self, id: &str) -> Option<Settable> {
        let (kind, rest) = id.split_once('.')?;
        let two = rest.split_once('.');
        let own = |s: &str| s.to_string();
        match (kind, two) {
            ("goal", Some((who, goal))) if self.goal(who, goal).is_some() => Some(Settable::Goal { who: own(who), id: own(goal) }),
            ("quest", None) if self.quest(rest).is_some() => Some(Settable::Quest(own(rest))),
            ("quest", Some((quest, o))) if self.quest(quest).map_or(false, |q| q.objectives.iter().any(|ob| ob.id == o)) => Some(Settable::Objective { quest: own(quest), id: own(o) }),
            ("visited", None) if self.map.as_ref().map_or(false, |m| m.places.iter().any(|p| p.place == rest)) => Some(Settable::Visited(own(rest))),
            ("crafted", None) if self.recipe(rest).is_some() => Some(Settable::Crafted(own(rest))),
            ("seen", None) if self.cutscenes.iter().any(|(label, _)| label == rest) => Some(Settable::Seen(own(rest))),
            ("spot", Some((place, spot))) if self.spots.iter().any(|sp| sp.place == place && sp.id == spot) => Some(Settable::Spot { place: own(place), id: own(spot) }),
            _ => None,
        }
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

    /// Whether time passing has anything to work on: characters' goals or the player's quests.
    fn has_ticks(&self) -> bool {
        self.has_goals() || !self.quests.is_empty()
    }

    /// One of the player's quests, by its id.
    pub fn quest(&self, id: &str) -> Option<&QuestDef> {
        self.quests.iter().find(|q| q.id == id)
    }

    pub fn recipe(&self, id: &str) -> Option<&RecipeDef> {
        self.recipes.iter().find(|r| r.id == id)
    }

    /// What the player is to be told a thing is called: its label (lower case, as
    /// in "needs 1 more thread", unless it starts with a capitalised word like a
    /// name) or else its id.
    pub fn thing_name(&self, id: &str) -> String {
        let label = self.things.iter().find(|t| t.id == id).map_or("", |t| t.label.as_str());
        if label.is_empty() {
            return id.to_string();
        }
        // "Brass key" reads as "brass key"; "NASA" and "Captain's Log" are left as they are
        let ordinary = label.chars().nth(1).map_or(false, char::is_lowercase) && label.split_whitespace().skip(1).all(|w| !w.starts_with(char::is_uppercase));
        let mut chars = label.chars();
        match chars.next() {
            Some(first) if ordinary => first.to_lowercase().chain(chars).collect(),
            _ => label.to_string(),
        }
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
    /// A character's goal: "taken", "done", "failed" or "note". The player's
    /// quest (`who` is "", `goal` the quest's id): "quest_taken", "objective",
    /// "quest_done" or "quest_failed". Something made (`goal` the recipe's id,
    /// `who` who made it): "crafted".
    pub kind: &'static str,
    /// The goal's label, the quest's title, the objective's text, the recipe's label, or what a note says.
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
    /// When each of the player's quests under way with a deadline falls, on the running clock.
    /// (How the quests stand is kept with the properties, as `quest.<id>` and `quest.<id>.<objective>`.)
    pub quest_due: BTreeMap<String, i32>,
    /// The cutscenes being played, innermost last: where each goes back to.
    pub calls: Vec<Call>,
    /// Cutscenes that have just ended: not due again until the story has shown a line
    /// since, so that one whose condition still holds cannot play over and over at one spot.
    /// (Kept in a save, so that one does not play again straight after a load.)
    pub quiet: BTreeSet<String>,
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
            quest_due: BTreeMap::new(),
            calls: Vec::new(),
            quiet: BTreeSet::new(),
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
            // made at once, if it can be (a goal's character makes it; with nobody, the player)
            "craft" => {
                let by = if who.is_empty() { s.player.as_str() } else { who };
                let Some(r) = s.recipe(&a.thing).filter(|_| self.can_craft(s, by, &a.thing).is_ok()) else { return false };
                self.make(s, by, r, false);
            }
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
        self.check_quests(s);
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
                // made when it can be (like a take, it waits until then), and then it takes
                // its minutes on the clock, as a wait would, before the next step
                "craft" => match st.left {
                    None => {
                        self.put(s, ci, gi, st.clone());
                        let minutes = s.recipe(&a.thing).filter(|_| s.clock.is_some()).map_or(0, |r| r.minutes.max(0));
                        let made = self.act(s, &c.id, &g.id, a);
                        if made && minutes > 0 {
                            st.left = Some(minutes);
                        } else if made {
                            st.step += 1;
                        }
                        made && minutes == 0
                    }
                    Some(left) if left <= 1 => {
                        st.left = None;
                        st.step += 1;
                        true
                    }
                    Some(left) => {
                        st.left = Some(left - 1);
                        false
                    }
                },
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
        if !s.has_ticks() {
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
        if !std::mem::replace(&mut self.goals_begun, true) && s.has_ticks() {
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
                // the player makes it, taking its time
                "craft" => {
                    let kept = std::mem::take(&mut self.changes);
                    let _ = self.craft(s, &s.player, &a.thing);
                    self.changes = kept.into_iter().chain(std::mem::take(&mut self.changes)).collect();
                }
                _ => {
                    self.act(s, "", "", a);
                }
            }
        }
        Some(if cheat.label.is_empty() { cheat.code.clone() } else { cheat.label.clone() })
    }

    // ------------------------------------------------- the player's quests

    /// 0 not taken up, 1 under way, 2 succeeded, -1 failed (what `quest.<id>` reads).
    pub fn quest_status(&self, id: &str) -> i32 {
        self.var(&format!("quest.{}", id))
    }

    /// Whether an objective of a quest has been met (`quest.<quest>.<objective>`).
    pub fn objective_met(&self, quest: &str, objective: &str) -> bool {
        self.var(&format!("quest.{}.{}", quest, objective)) == 1
    }

    /// Whether the journal shows a quest's objective (by its place in the
    /// list) yet: one that comes after another shows once that one is met.
    pub fn objective_shown(&self, s: &Script, quest: &str, index: usize) -> bool {
        let Some(q) = s.quest(quest) else { return false };
        match (q.objectives.get(index), index.checked_sub(1).and_then(|i| q.objectives.get(i))) {
            (Some(o), Some(before)) if o.after => self.objective_met(quest, &before.id),
            (Some(_), _) => true,
            _ => false,
        }
    }

    /// The deadline the next time that hour comes round: today's, or tomorrow's if it has gone.
    fn due(&self, s: &Script, by: Option<i32>) -> Option<i32> {
        by.filter(|_| s.clock.is_some()).map(|by| {
            let today = self.clock - self.clock.rem_euclid(DAY);
            let due = today.saturating_add(by.rem_euclid(DAY));
            if due < self.clock { due.saturating_add(DAY) } else { due }
        })
    }

    fn set_quest(&mut self, id: &str, status: i32) {
        self.vars.insert(format!("quest.{}", id), status);
    }

    /// Take up a quest now (a scene's `quest start`). False if there is no
    /// such quest or it has already been taken up.
    pub fn start_quest(&mut self, s: &Script, id: &str) -> bool {
        let Some(q) = s.quest(id).filter(|_| self.quest_status(id) == 0) else { return false };
        self.set_quest(id, 1);
        if let Some(due) = self.due(s, q.by) {
            self.quest_due.insert(id.to_string(), due);
        }
        self.tell("", id, "quest_taken", &q.title);
        // (what already holds counts at once: objectives met, or the whole quest)
        self.check_quests(s);
        true
    }

    /// End a quest now, success or failure (a scene's `quest done` / `quest
    /// fail`, or the console), with what follows from it. One not yet taken
    /// up is taken up first. False if there is no such quest or it is over.
    pub fn finish_quest(&mut self, s: &Script, id: &str, success: bool) -> bool {
        let Some(q) = s.quest(id) else { return false };
        if self.quest_status(id) == 0 {
            self.set_quest(id, 1);
            self.tell("", id, "quest_taken", &q.title);
        }
        if self.quest_status(id) != 1 {
            return false;
        }
        self.end_quest(s, q, success);
        self.check_quests(s);
        true
    }

    /// Mark an objective met (a scene's `quest meet`), whether or not its
    /// condition holds, and whether or not the quest has been taken up yet
    /// (it counts once it is). False if there is no such objective, or it was met already.
    pub fn meet_objective(&mut self, s: &Script, quest: &str, objective: &str) -> bool {
        let Some(o) = s.quest(quest).and_then(|q| q.objectives.iter().find(|o| o.id == objective)) else { return false };
        if self.objective_met(quest, objective) || self.quest_status(quest) < 0 || self.quest_status(quest) == 2 {
            return false;
        }
        self.vars.insert(format!("quest.{}.{}", quest, objective), 1);
        if self.quest_status(quest) == 1 {
            self.tell("", quest, "objective", &o.text);
        }
        self.check_quests(s);
        true
    }

    /// Set something `Script::settable` found to `n`, as a starting state or
    /// the console does. A quest is taken up at 1, succeeds at 2 or more
    /// and fails below 0, each with what follows from it (0 forgets it); an
    /// objective is met for any number but 0 (0 forgets it); an event is on
    /// for any number but 0; a goal ends by the sign of `n`; what someone
    /// has is kept within what the thing allows; the rest are set as given.
    pub fn apply_set(&mut self, s: &Script, what: &Settable, n: i32) {
        match what {
            Settable::Var(id) => {
                self.vars.insert(id.clone(), n);
            }
            Settable::Event(e) if n != 0 => {
                self.events.insert(e.clone());
            }
            Settable::Event(e) => {
                self.events.remove(e);
            }
            Settable::Goal { who, id } => {
                self.set_goal_status(s, who, id, n.signum());
            }
            Settable::Has { who, thing } => {
                let n = s.things.iter().find(|d| d.id == *thing).map_or(n, |d| d.fit(n));
                self.holdings.insert((who.clone(), thing.clone()), n);
            }
            Settable::Quest(id) => match n {
                0 => {
                    self.vars.remove(&format!("quest.{}", id));
                    self.quest_due.remove(id);
                }
                1 => {
                    self.start_quest(s, id);
                }
                _ => {
                    self.finish_quest(s, id, n > 0);
                }
            },
            Settable::Objective { quest, id } if n != 0 => {
                // (an objective of a quest already over is not met now, but a starting state that
                // ticks it keeps it ticked: it was met on the way to that end)
                let known = s.quest(quest).map_or(false, |q| q.objectives.iter().any(|o| o.id == *id));
                if !self.meet_objective(s, quest, id) && known {
                    self.vars.insert(format!("quest.{}.{}", quest, id), 1);
                }
            }
            Settable::Objective { quest, id } => {
                self.vars.remove(&format!("quest.{}.{}", quest, id));
            }
            Settable::Visited(place) => {
                self.vars.insert(format!("visited.{}", place), n);
            }
            Settable::Crafted(recipe) => {
                self.vars.insert(format!("crafted.{}", recipe), n);
            }
            Settable::Seen(scene) => {
                self.vars.insert(format!("seen.{}", scene), n);
            }
            Settable::Spot { place, id } => {
                self.vars.insert(format!("spot.{}.{}", place, id), n);
            }
        }
    }

    /// A quest ends: what follows from it is done (by the player), and the player is told.
    fn end_quest(&mut self, s: &Script, q: &QuestDef, success: bool) {
        self.set_quest(&q.id, if success { 2 } else { -1 });
        self.quest_due.remove(&q.id);
        for a in if success { &q.on_done } else { &q.on_fail } {
            match a.act.as_str() {
                // (heard by the player, like a cheat code's note: it belongs to no character's goal)
                "note" => self.tell("", &q.id, "note", &a.text),
                // (with no character named, a grant goes to the player, who also makes what a craft makes)
                _ => {
                    self.act(s, &s.player, &q.id, a);
                }
            }
        }
        self.tell("", &q.id, if success { "quest_done" } else { "quest_failed" }, &q.title);
    }

    /// Look at every quest, in the order the story lists them: take up those
    /// whose condition holds, meet objectives, and end those that have
    /// succeeded, failed or run out of time. Done again while that changes
    /// anything (one quest's outcome can be what another waits for), a few times at most.
    fn check_quests(&mut self, s: &Script) {
        for _ in 0..=s.quests.len().min(16) {
            let mut changed = false;
            for q in &s.quests {
                changed |= self.check_quest(s, q);
            }
            if !changed {
                break;
            }
        }
    }

    /// One quest's look: whether anything changed.
    fn check_quest(&mut self, s: &Script, q: &QuestDef) -> bool {
        let mut changed = false;
        if self.quest_status(&q.id) == 0 {
            if !q.when.as_ref().map_or(false, |w| self.test(s, w)) {
                return false;
            }
            self.set_quest(&q.id, 1);
            if let Some(due) = self.due(s, q.by) {
                self.quest_due.insert(q.id.clone(), due);
            }
            self.tell("", &q.id, "quest_taken", &q.title);
            changed = true;
        }
        if self.quest_status(&q.id) != 1 {
            return changed;
        }
        if q.fail.as_ref().map_or(false, |f| self.test(s, f)) || self.quest_due.get(&q.id).map_or(false, |due| self.clock > *due) {
            self.end_quest(s, q, false);
            return true;
        }
        // objectives in order: one that comes after another waits for it
        for (i, o) in q.objectives.iter().enumerate() {
            if self.objective_met(&q.id, &o.id) || !self.objective_shown(s, &q.id, i) {
                continue;
            }
            if o.done.as_ref().map_or(false, |c| self.test(s, c)) {
                self.vars.insert(format!("quest.{}.{}", q.id, o.id), 1);
                self.tell("", &q.id, "objective", &o.text);
                changed = true;
            }
        }
        let needed = q.objectives.iter().filter(|o| !o.optional).all(|o| self.objective_met(&q.id, &o.id));
        if needed && q.done.iter().all(|c| self.test(s, c)) {
            self.end_quest(s, q, true);
            return true;
        }
        changed
    }

    // ------------------------------------------------- making things

    /// Where someone is, for making things: the player is wherever the story is.
    fn crafter_place<'a>(&'a self, s: &'a Script, who: &str) -> Option<&'a str> {
        if !who.is_empty() && who == s.player {
            Some(self.place.as_str()).filter(|p| !p.is_empty())
        } else {
            self.where_is(s, who)
        }
    }

    /// Whether a recipe is known now.
    pub fn knows_recipe(&self, s: &Script, id: &str) -> bool {
        s.recipe(id).map_or(false, |r| r.known.as_ref().map_or(true, |c| self.test(s, c)))
    }

    /// Whether `who` can make a recipe now; if not, why not, as the crafting
    /// screen says it ("not known", "must be at the workshop", "needs 1 more thread").
    pub fn can_craft(&self, s: &Script, who: &str, id: &str) -> Result<(), String> {
        let r = s.recipe(id).ok_or_else(|| format!("there is no recipe '{}'", id))?;
        if s.character(who).is_none() {
            return Err("nobody to make it".into());
        }
        if !self.knows_recipe(s, id) {
            return Err("not known".into());
        }
        if !r.place.is_empty() && self.crafter_place(s, who) != Some(r.place.as_str()) {
            return Err(format!("must be at the {}", r.place));
        }
        // (a thing named more than once, or both used up and as a tool, needs all of it at once:
        // make takes each amount in turn, so the amounts are added up per thing before they are compared)
        let mut need: Vec<(&str, i32)> = Vec::new();
        for (thing, n) in r.inputs.iter().map(|a| (a.thing.as_str(), a.n.max(1))) {
            match need.iter_mut().find(|(t, _)| *t == thing) {
                Some((_, m)) => *m = m.saturating_add(n),
                None => need.push((thing, n)),
            }
        }
        for (thing, n) in &need {
            let short = n - self.has(s, who, thing);
            if short > 0 {
                return Err(format!("needs {} more {}", short, s.thing_name(thing)));
            }
        }
        for t in &r.tools {
            let used = need.iter().find(|(n, _)| *n == t.as_str()).map_or(0, |(_, n)| *n);
            if self.has(s, who, t) < used.saturating_add(1) {
                return Err(if used > 0 { format!("needs 1 more {} (one is the tool)", s.thing_name(t)) } else { format!("needs the {}", s.thing_name(t)) });
            }
        }
        Ok(())
    }

    /// Make it: what it needs is used up, what it makes is handed over, and
    /// (`pass`) its minutes go by, then its effects follow; counted, and told.
    fn make(&mut self, s: &Script, who: &str, r: &RecipeDef, pass: bool) {
        for a in &r.inputs {
            self.alter(s, who, &a.thing, -a.n.max(1));
        }
        for a in &r.outputs {
            self.alter(s, who, &a.thing, a.n.max(1));
        }
        if pass && r.minutes > 0 && s.clock.is_some() {
            let kept = std::mem::take(&mut self.changes);
            self.pass_time(s, r.minutes);
            self.changes = kept;
        }
        for a in &r.effects {
            match a.act.as_str() {
                "note" => self.tell("", "", "note", &a.text),
                _ => {
                    self.act(s, who, "", a);
                }
            }
        }
        let n = self.var(&format!("crafted.{}", r.id)).saturating_add(1);
        self.vars.insert(format!("crafted.{}", r.id), n);
        self.tell(who, &r.id, "crafted", &r.label);
    }

    /// `who` makes a recipe now (the crafting screen, for the player): see
    /// `can_craft` for why it cannot be. Its minutes pass, with everyone's
    /// goals and the quests worked on as they do; what changed hands is left in `changes`.
    pub fn craft(&mut self, s: &Script, who: &str, id: &str) -> Result<(), String> {
        self.can_craft(s, who, id)?;
        let r = s.recipe(id).expect("checked by can_craft");
        self.changes.clear();
        self.make(s, who, r, true);
        self.check_quests(s);
        Ok(())
    }

    /// A known recipe that uses both of these things (among what it uses up
    /// or needs to hand): what the game tries when one is used on the other.
    #[allow(dead_code)] // (for the game's inventory)
    pub fn recipe_combining<'a>(&self, s: &'a Script, a: &str, b: &str) -> Option<&'a RecipeDef> {
        let uses = |r: &RecipeDef, t: &str| r.inputs.iter().any(|i| i.thing == t) || r.tools.iter().any(|x| x == t);
        s.recipes.iter().filter(|r| self.knows_recipe(s, &r.id)).find(|r| a != b && uses(r, a) && uses(r, b))
    }

    // ------------------------------------------------- the map

    /// The places the map shows now, in the order the story lists them.
    pub fn map_places(&self, s: &Script) -> Vec<MapSpot> {
        let Some(m) = &s.map else { return Vec::new() };
        let holds = |c: &Option<Cond>| c.as_ref().map_or(true, |c| self.test(s, c));
        m.places
            .iter()
            .filter(|p| holds(&p.show))
            .map(|p| MapSpot { place: p.place.clone(), label: p.label.clone(), x: p.x, y: p.y, open: holds(&p.open), note: p.note.clone(), minutes: p.minutes })
            .collect()
    }

    /// Whether the player may open the map now and leave the scene for somewhere on it.
    #[allow(dead_code)] // (for the game's map screen)
    pub fn can_roam(&self, s: &Script) -> bool {
        s.map.as_ref().and_then(|m| m.roam.as_ref()).map_or(false, |c| self.test(s, c))
    }

    /// Go to a place on the map: the journey's minutes pass (with everyone's
    /// goals and the quests worked on), the arrival is counted as
    /// `visited.<place>`, and the story goes on from the place's scene.
    pub fn travel(&mut self, s: &Script, place: &str) -> Result<(), String> {
        let spot = self.map_places(s).into_iter().find(|p| p.place == place).ok_or_else(|| format!("'{}' is not on the map", place))?;
        if !spot.open {
            return Err(if spot.note.is_empty() { format!("{} cannot be reached yet", if spot.label.is_empty() { &spot.place } else { &spot.label }) } else { spot.note });
        }
        let scene = s.map.as_ref().and_then(|m| m.places.iter().find(|p| p.place == place)).map_or("", |p| p.scene.as_str());
        if !s.labels.contains_key(scene) {
            return Err(format!("'{}' leads to no scene", place));
        }
        if spot.minutes > 0 && s.clock.is_some() {
            let kept = std::mem::take(&mut self.changes);
            self.pass_time(s, spot.minutes);
            self.changes = kept;
        }
        let n = self.var(&format!("visited.{}", place)).saturating_add(1);
        self.vars.insert(format!("visited.{}", place), n);
        self.place = place.to_string();
        // (a journey from inside a cutscene leaves it for good, like a goto)
        self.calls.clear();
        self.jump(s, scene);
        self.check_quests(s);
        Ok(())
    }

    // ------------------------------------------------- exploring a place

    /// The hotspots in a place that are there now (their condition holds,
    /// and what could be taken from them has not been), in the story's order.
    pub fn spots_here<'a>(&self, s: &'a Script, place: &str) -> Vec<&'a SpotDef> {
        s.spots
            .iter()
            .filter(|sp| sp.place == place && sp.show.as_ref().map_or(true, |c| self.test(s, c)))
            .filter(|sp| sp.take.is_none() || self.var(&format!("spot.{}.{}", sp.place, sp.id)) != 1)
            .collect()
    }

    /// The use of a spot that applies to clicking it with this thing (or with
    /// nothing): the first whose condition holds, of a thing the player has.
    fn spot_use<'a>(&self, s: &Script, sp: &'a SpotDef, with: Option<&str>) -> Option<&'a SpotUse> {
        let thing = with.unwrap_or("");
        if !thing.is_empty() && self.has(s, &s.player, thing) < 1 {
            return None;
        }
        sp.uses.iter().find(|u| u.thing == thing && u.when.as_ref().map_or(true, |c| self.test(s, c)))
    }

    /// Click a hotspot of a place, with an item of the player's in hand or
    /// with nothing. With an item: the first use of it that applies is carried
    /// out (or "Nothing happens."). With nothing: a use for clicking, if one
    /// applies; else the spot is looked at, what it holds is taken into the
    /// inventory (and the spot is gone), and its door is gone through. A goto
    /// moves the story on at once (leaving a cutscene for good): the Explore is
    /// over. What changed hands is left in `changes`.
    pub fn click_spot(&mut self, s: &Script, place: &str, id: &str, with: Option<&str>) -> SpotOutcome {
        let nothing = SpotOutcome { say: "Nothing happens.".into(), nothing: true, ..SpotOutcome::default() };
        self.changes.clear();
        let Some(sp) = self.spots_here(s, place).into_iter().find(|sp| sp.id == id) else { return nothing };
        let with = with.filter(|t| !t.is_empty());
        let mut out = SpotOutcome::default();
        let goto = match self.spot_use(s, sp, with) {
            Some(u) => {
                out.say = u.say.clone();
                for a in &u.effects {
                    match a.act.as_str() {
                        "note" => self.tell("", "", "note", &a.text),
                        // (with nobody named, a grant goes to the player, who also makes what a craft makes)
                        _ => {
                            self.act(s, &s.player, "", a);
                        }
                    }
                }
                if let (true, Some(thing)) = (u.consume, with) {
                    self.alter(s, &s.player, thing, -1);
                }
                u.goto.as_str()
            }
            None if with.is_some() => return nothing,
            None => {
                out.say = sp.look.clone();
                if let Some(t) = sp.take.as_ref().filter(|_| s.character(&s.player).is_some()) {
                    self.alter(s, &s.player, &t.thing, t.n.max(1));
                    self.vars.insert(format!("spot.{}.{}", sp.place, sp.id), 1);
                    out.took = Some(t.clone());
                }
                if out.say.is_empty() && out.took.is_none() && sp.go.is_empty() {
                    return nothing;
                }
                sp.go.as_str()
            }
        };
        if s.labels.contains_key(goto) {
            out.goto = Some(goto.to_string());
            self.calls.clear();
            self.jump(s, goto);
        }
        let kept = std::mem::take(&mut self.changes);
        self.check_quests(s);
        self.changes = kept;
        out
    }

    /// Who can be clicked to talk to in a place now, and the scene each leads
    /// to: those there (not the player), with a talk for there whose condition holds.
    pub fn talkers_here(&self, s: &Script, place: &str) -> Vec<(String, String)> {
        s.characters
            .iter()
            .filter(|c| c.id != s.player && !place.is_empty() && self.where_is(s, &c.id) == Some(place))
            .filter_map(|c| {
                let t = s.talks.iter().find(|t| t.who == c.id && (t.place.is_empty() || t.place == place) && t.when.as_ref().map_or(true, |w| self.test(s, w)) && s.labels.contains_key(&t.scene))?;
                Some((c.id.clone(), t.scene.clone()))
            })
            .collect()
    }

    /// Talk to someone found in a place: the story goes on from their talk's
    /// scene (leaving a cutscene for good). The scene, or `None` if they cannot be talked to there now.
    pub fn talk_to(&mut self, s: &Script, place: &str, who: &str) -> Option<String> {
        let (_, scene) = self.talkers_here(s, place).into_iter().find(|(w, _)| w == who)?;
        self.calls.clear();
        self.jump(s, &scene);
        Some(scene)
    }

    /// Explore a place as a headless run does: follow the first spot (in the
    /// story's order) that leads on, clicked with nothing or with something
    /// the player holds, else talk to the first person there who can be;
    /// failing both, take what can be taken and try each use once, and look
    /// again. The scene it led to, or `None` if nothing did (the story then
    /// goes straight on past the Explore).
    pub fn auto_explore(&mut self, s: &Script, place: &str) -> Option<String> {
        let mut tried: HashSet<(String, String)> = HashSet::new();
        for _ in 0..64 {
            let spots = self.spots_here(s, place);
            let lead = spots.iter().find_map(|sp| {
                if self.spot_use(s, sp, None).map_or(!sp.go.is_empty(), |u| !u.goto.is_empty()) {
                    return Some((sp.id.clone(), None));
                }
                sp.uses.iter().find(|u| !u.thing.is_empty() && !u.goto.is_empty() && self.spot_use(s, sp, Some(&u.thing)) == Some(u)).map(|u| (sp.id.clone(), Some(u.thing.clone())))
            });
            if let Some((id, with)) = lead {
                return self.click_spot(s, place, &id, with.as_deref()).goto;
            }
            if let Some((who, _)) = self.talkers_here(s, place).into_iter().next() {
                return self.talk_to(s, place, &who);
            }
            let untried = |sp: &SpotDef, thing: &str| !tried.contains(&(sp.id.clone(), thing.to_string()));
            let next = spots.iter().find_map(|sp| {
                if (sp.take.is_some() || self.spot_use(s, sp, None).is_some()) && untried(sp, "") {
                    return Some((sp.id.clone(), String::new()));
                }
                sp.uses.iter().find(|u| !u.thing.is_empty() && untried(sp, &u.thing) && self.spot_use(s, sp, Some(&u.thing)) == Some(u)).map(|u| (sp.id.clone(), u.thing.clone()))
            });
            let (id, thing) = next?;
            self.click_spot(s, place, &id, Some(thing.as_str()));
            tried.insert((id, thing));
        }
        None
    }

    /// Whether anything in a place could still lead on, whatever the player
    /// does there, in whatever order: a search over the states the player
    /// can bring about (each click, each item used on a hotspot, each recipe
    /// made, one at a time), from the state now, until one of them has
    /// something that leads on (yes) or none is left to look at (no). So a
    /// lever pulled three times, levers set just so, a key kept for the
    /// right door and the right one of two recipes are all found. A search
    /// that grows past its bound (a use that only counts something down,
    /// say) answers no: a way on that takes that much is not looked for.
    pub fn could_lead_on(&self, s: &Script, place: &str) -> bool {
        const BOUND: usize = 3000;
        let player = s.player.clone();
        let mut seen: HashSet<u64> = HashSet::new();
        seen.insert(self.state_key());
        let mut queue: std::collections::VecDeque<Vm> = std::collections::VecDeque::from([self.clone()]);
        while let Some(vm) = queue.pop_front() {
            if vm.leads_on_here(s, place) {
                return true;
            }
            // every single thing the player could do next, each tried on its own copy
            let mut next: Vec<Vm> = Vec::new();
            for sp in vm.spots_here(s, place) {
                if sp.take.is_some() || vm.spot_use(s, sp, None).is_some() {
                    let mut v = vm.clone();
                    if v.click_spot(s, place, &sp.id, None).goto.is_some() {
                        return true;
                    }
                    next.push(v);
                }
                for u in sp.uses.iter().filter(|u| !u.thing.is_empty() && vm.spot_use(s, sp, Some(&u.thing)) == Some(*u)) {
                    let mut v = vm.clone();
                    if v.click_spot(s, place, &sp.id, Some(&u.thing)).goto.is_some() {
                        return true;
                    }
                    next.push(v);
                }
            }
            if !player.is_empty() {
                for r in s.recipes.iter().filter(|r| vm.knows_recipe(s, &r.id) && vm.can_craft(s, &player, &r.id).is_ok()) {
                    let mut v = vm.clone();
                    if v.craft(s, &player, &r.id).is_ok() {
                        next.push(v);
                    }
                }
            }
            for mut v in next {
                v.changes.clear();
                if seen.insert(v.state_key()) {
                    if seen.len() > BOUND {
                        return false;
                    }
                    queue.push_back(v);
                }
            }
        }
        false
    }

    /// Whether something in a place leads on as things stand: a click (with
    /// nothing, or with something the player holds) that goes to a scene, or
    /// someone there to talk to.
    fn leads_on_here(&self, s: &Script, place: &str) -> bool {
        !self.talkers_here(s, place).is_empty()
            || self.spots_here(s, place).iter().any(|sp| {
                self.spot_use(s, sp, None).map_or(!sp.go.is_empty(), |u| !u.goto.is_empty())
                    || sp.uses.iter().any(|u| !u.thing.is_empty() && !u.goto.is_empty() && self.spot_use(s, sp, Some(&u.thing)) == Some(u))
            })
    }

    /// A fingerprint of what clicking and making can change: the
    /// properties, what everyone holds and the events (not the clock).
    pub fn state_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut vars: Vec<_> = self.vars.iter().collect();
        vars.sort();
        vars.hash(&mut h);
        self.holdings.hash(&mut h);
        self.events.hash(&mut h);
        h.finish()
    }

    // ------------------------------------------------- cutscenes

    /// The cutscene to play now, if any: of the scenes whose cutscene
    /// condition holds, not playing already, not just ended, and (if they play
    /// once) never played, the one of highest priority (the first listed, of equals).
    pub fn due_cutscene(&self, s: &Script) -> Option<String> {
        let mut best: Option<&(String, CutsceneDef)> = None;
        for c in &s.cutscenes {
            let (label, def) = c;
            let playing = self.calls.iter().any(|k| k.label == *label) || self.quiet.contains(label);
            if playing || (def.once && self.var(&format!("seen.{}", label)) > 0) || !self.test(s, &def.when) {
                continue;
            }
            if best.map_or(true, |(_, b)| def.priority > b.priority) {
                best = Some(c);
            }
        }
        best.map(|(label, _)| label.clone())
    }

    /// Play a scene as a cutscene now: where the story is is remembered, and
    /// it comes back there when the scene's own commands run out (it does not
    /// fall through into the next scene) or at a `return`. `seen.<label>`
    /// counts the plays. False if there is no such scene.
    pub fn call_scene(&mut self, s: &Script, label: &str) -> bool {
        if !s.labels.contains_key(label) {
            return false;
        }
        self.calls.push(Call { label: label.to_string(), scene: label.to_string(), back: self.pc });
        let n = self.var(&format!("seen.{}", label)).saturating_add(1);
        self.vars.insert(format!("seen.{}", label), n);
        self.jump(s, label);
        true
    }

    /// Whether a cutscene is playing (its lines move on by themselves, and it can be skipped).
    #[allow(dead_code)] // (for the game's cutscene presentation)
    pub fn in_cutscene(&self) -> bool {
        !self.calls.is_empty()
    }

    /// Go on from an option the player chose. Inside a cutscene the option's
    /// scene is played as part of it (it comes back when that runs out, or
    /// at a `return`); anywhere else this is a plain jump.
    pub fn choose(&mut self, s: &Script, target: &str) {
        if let Some(call) = self.calls.last_mut() {
            call.scene = target.to_string();
        }
        self.jump(s, target);
    }

    /// Go to a scene (the start of a run, a save's resume point). A cutscene
    /// being played is left as it is: see `choose` and `call_scene`.
    pub fn jump(&mut self, s: &Script, label: &str) {
        self.pc = s.labels.get(label).copied().unwrap_or(s.cmds.len());
    }

    /// The innermost cutscene ends: back to where the story was.
    fn end_call(&mut self) {
        if let Some(call) = self.calls.pop() {
            self.pc = call.back;
            self.quiet.insert(call.label);
        }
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
                None if s.has_ticks() => self.tick(s),
                None => {}
            }
            // the player's quests are looked at with every line, whether or not the clock moved
            // (what the scene just did, a key found, should not wait for the next minute)
            self.check_quests(s);
        }
        for _ in 0..100_000 {
            // a cutscene whose scene has run out goes back to where the story was
            if let Some(call) = self.calls.last() {
                if !s.scene_range(&call.scene).map_or(false, |r| r.contains(&self.pc)) {
                    self.end_call();
                    continue;
                }
            }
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
                    // (a cutscene that has ended may play again once the story has moved on)
                    if self.calls.is_empty() {
                        self.quiet.clear();
                    }
                    return Some((i, cmd));
                }
                // a jump from inside a cutscene leaves it for good
                Cmd::If(c, l) => {
                    if self.test(s, c) {
                        self.calls.clear();
                        self.jump(s, l);
                    }
                }
                Cmd::Goto(l) => {
                    self.calls.clear();
                    self.jump(s, l);
                }
                Cmd::Return => {
                    if !self.calls.is_empty() {
                        self.end_call();
                    }
                }
                // exploring a place: the story is there now
                Cmd::Explore(place) => {
                    let place = if place.is_empty() { self.place.clone() } else { place.clone() };
                    self.place = place.clone();
                    return Some((i, Cmd::Explore(place)));
                }
                Cmd::Quest { act, quest, objective } => {
                    match act.as_str() {
                        "start" => self.start_quest(s, quest),
                        "done" => self.finish_quest(s, quest, true),
                        "fail" => self.finish_quest(s, quest, false),
                        _ => self.meet_objective(s, quest, objective),
                    };
                }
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
            // as the game does: a cutscene that has become due plays at a safe point
            if let Some(label) = vm.due_cutscene(s) {
                vm.call_scene(s, &label);
            }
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
                        branch.choose(s, &o.target);
                        explore(s, branch, endings, paths);
                    }
                    return;
                }
                // as a headless run goes: the first place open on the map
                Some((_, Cmd::Travel)) => {
                    if let Some(spot) = vm.map_places(s).into_iter().find(|p| p.open) {
                        vm.travel(s, &spot.place).unwrap();
                    }
                }
                // ... and the first spot or person that leads on
                Some((_, Cmd::Explore(place))) => {
                    vm.auto_explore(s, &place);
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

    // ------------------------------------------- player, quests, crafting, the map

    const ADVENTURE: &str = include_str!("../assets/example_adventure.txt");

    /// A small house for the player's own adventure: Peregrine (the player)
    /// and Cook in the pantry, with cloth and thread about. `header` goes
    /// under the cast, `scenes` after the opening one.
    fn manor(header: &str, scenes: &str) -> (Doc, Script) {
        let src = format!(
            "character p | Peregrine | #c8b4ff | p\ncharacter c | Cook | #ffb070 | c\nplayer p\n\
             item key | Key\nitem cloth | Cloth\nitem thread | Thread\nitem needle | Needle\nitem coat | Warm coat\n\
             holds p | cloth 3 | thread 1\nholds c | cloth 2 | thread 1 | needle 1\n\
             clock 08:00 | 1\nschedule c | 05:00 pantry\nvar trust | Trust | 0 | good\n{}\n\
             *start\nbg pantry\nn: One.\nn: Two.\nn: Three.\nend Done\n{}",
            header, scenes
        );
        let (doc, errors) = Doc::parse(&src);
        assert!(errors.is_empty(), "{:?}", errors);
        let errs: Vec<Problem> = problems(&doc).into_iter().filter(|p| p.level == "error").collect();
        assert!(errs.is_empty(), "{:#?}", errs);
        let s = Script::compile(&doc);
        (doc, s)
    }

    #[test]
    fn the_adventure_round_trips_through_text_and_json() {
        let (doc, errors) = Doc::parse(ADVENTURE);
        assert!(errors.is_empty(), "{:?}", errors);
        let p = problems(&doc);
        assert!(p.is_empty(), "{:#?}", p);
        assert_eq!(doc.player, "p");
        let find = &doc.quests[0];
        assert_eq!((find.id.as_str(), find.title.as_str(), find.by, find.hidden), ("find", "Find the brass key", Some(18 * 60), false));
        assert_eq!(find.about, "Quince lost the brass key somewhere below stairs. Cook may know.");
        assert_eq!(find.when, Some(Cond { var: "event.heard".into(), op: "==".into(), val: 1 }));
        assert_eq!(find.objectives[1], Objective { id: "get_key".into(), text: "Find the key in the pantry".into(), done: Some(Cond { var: "p.key".into(), op: ">=".into(), val: 1 }), after: true, optional: false });
        assert!(find.objectives[2].optional);
        assert_eq!(find.on_done[1], Action { act: "note".into(), text: "Quince will be pleased.".into(), ..Action::default() });
        assert_eq!((doc.quests[1].hidden, doc.quests[1].objectives[1].done.is_none()), (true, true));
        let r = &doc.recipes[0];
        assert_eq!(r.inputs, vec![Amount { thing: "cloth".into(), n: 2 }, Amount { thing: "thread".into(), n: 1 }]);
        assert_eq!((r.tools.clone(), r.outputs.clone(), r.place.as_str(), r.minutes), (vec!["needle".to_string()], vec![Amount { thing: "disguise".into(), n: 1 }], "study", 30));
        assert_eq!(r.effects, vec![Action { act: "add".into(), var: "trust".into(), n: 1, ..Action::default() }]);
        assert_eq!(doc.characters[2].goals[0].steps[0], Action { act: "craft".into(), thing: "pie".into(), ..Action::default() });
        let m = doc.map.as_ref().unwrap();
        assert_eq!((m.title.as_str(), m.image.as_str(), m.places.len(), m.paths.clone()), ("Below Stairs", "vista", 3, vec![["pantry".to_string(), "study".to_string()], ["study".to_string(), "ballroom".to_string()]]));
        assert_eq!(m.places[0], MapPlace {
            place: "ballroom".into(),
            label: "The ballroom".into(),
            x: 0.5,
            y: 0.2,
            show: None,
            open: Some(Cond { var: "p.key".into(), op: ">=".into(), val: 1 }),
            scene: "ball".into(),
            minutes: 5,
            note: "Locked: you need the brass key.".into(),
        });
        assert!(doc.scenes[0].items.contains(&Item::Quest { act: "start".into(), quest: "ball".into(), objective: String::new() }));
        assert!(doc.scenes[0].items.contains(&Item::Travel {}));
        // the file is in the editor's own layout, and comes back the same through text and JSON
        assert_eq!(doc.to_text(), ADVENTURE);
        doc.survives_text().unwrap();
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains(r#""t":"travel""#) && json.contains(r#""t":"quest","act":"start""#), "{}", json);
        let mut back: Doc = serde_json::from_str(&json).unwrap();
        back.sanitize();
        assert_eq!(back, doc);
        // a story without any of it still writes the fields, so the editor can count on them
        let plain = serde_json::to_string(&story()).unwrap();
        for key in [r#""player":"""#, r#""quests":[]"#, r#""recipes":[]"#, r#""map":null"#] {
            assert!(plain.contains(key), "{}", key);
        }
        // ... and JSON from before them still reads
        let old: Doc = serde_json::from_str(r#"{"scenes":[{"label":"start","items":[{"t":"end","title":"X","text":""}]}]}"#).unwrap();
        assert_eq!((old.player.as_str(), old.quests.len(), old.map.is_none()), ("", 0, true));
    }

    #[test]
    fn adventure_lines_written_by_hand_are_read_or_reported() {
        // every part, in any order; a map's places before its own line
        let (doc, errors) = Doc::parse(
            "character p | P\nplayer p\nitem cloth | Cloth\n\
             quest a | A | hidden | by 7:05 | done x >= 1 | when event alarm | done y == 2 | fail event.dawn == 1\n\
             objective a one | One | optional | after | done event go\nobjective a two |\non quest a fail | set x 3\non quest a fail | add y -1\non quest a done | craft r\n\
             recipe r | R | takes 5 | needs cloth, cloth 2 | tools a, b | makes cloth 1 | then add x 1 | then event e on | at pantry\n\
             map_place dock |  | 1 0 | note Closed for now | minutes 3\nmap | roam x >= 1\nmap_path dock pantry\n*start\nquest meet a one\nquest fail a\ntravel\nend X\n",
        );
        assert!(errors.is_empty(), "{:?}", errors);
        let q = &doc.quests[0];
        assert_eq!((q.hidden, q.by, q.done.len(), q.when.as_ref().unwrap().var.as_str(), q.fail.as_ref().unwrap().var.as_str()), (true, Some(425), 2, "event.alarm", "event.dawn"));
        assert_eq!(q.objectives[0], Objective { id: "one".into(), text: "One".into(), done: Some(Cond { var: "event.go".into(), op: "==".into(), val: 1 }), after: true, optional: true });
        assert_eq!(q.objectives[1], Objective { id: "two".into(), ..Objective::default() });
        assert_eq!((q.on_fail.len(), q.on_done[0].act.as_str()), (2, "craft"));
        let r = &doc.recipes[0];
        assert_eq!((r.inputs.len(), r.inputs[0].n, r.tools.len(), r.effects.len(), r.place.as_str()), (2, 1, 2, 2, "pantry"));
        let m = doc.map.as_ref().unwrap();
        assert_eq!((m.title.as_str(), m.roam.is_some(), m.places[0].label.as_str(), m.places[0].x, m.places[0].note.as_str(), m.paths.len()), ("", true, "", 1.0, "Closed for now", 1));
        assert_eq!(doc.scenes[0].items[0], Item::Quest { act: "meet".into(), quest: "a".into(), objective: "one".into() });
        let (again, errors) = Doc::parse(&doc.to_text());
        assert!(errors.is_empty(), "{:?}", errors);
        assert_eq!(again, doc);
        // parts that belong to a quest nobody declared above are kept as notes
        let (orphan, errors) = Doc::parse("objective z one | One\nabout z | Z\non quest z done | add x 1\nquest z | Z\n*start\nend X\n");
        assert_eq!(errors.len(), 3, "{:?}", errors);
        assert!(orphan.to_text().contains("# UNPARSED: objective z one | One"));
        // bad lines say what is wrong
        for bad in [
            "quest | X",
            "quest a b | X",
            "quest a | X | soon",
            "quest a | X | by noon",
            "quest a | X | when x >= 1 | when y >= 1",
            "objective a | X",
            "objective a b | X | maybe",
            "objective a b | X | done x >= 1 | done y >= 1",
            "about a",
            "recipe r | R | needs cloth two",
            "recipe r | R | takes long",
            "recipe r | R | at a | at b",
            "recipe r | R | then dance",
            "recipe r | R | brews ale",
            "map M | image",
            "map M | roam x",
            "map_place dock | Dock | 0.5",
            "map_place dock | Dock | 0.5 far",
            "map_place dock | Dock | 0.5 0.5 | smells nice",
            "map_path dock",
            "player",
            "*s\nquest begin a",
            "*s\nquest meet a",
            "*s\nquest start a b",
            "*s\ntravel now",
            "on quest a later | add x 1",
        ] {
            assert_eq!(Doc::parse(&format!("quest a | A\n{}\n*start\nend X\n", bad)).1.len(), 1, "{}", bad);
        }
        // what the editor leaves half done is tidied, or kept for the checks to point out
        let mut d = doc.clone();
        d.quests[0].title = "Two | parts\nlines".into();
        d.quests[0].about = "About |".into();
        d.quests[0].objectives[0].text = "x | y".into();
        d.quests[0].on_done[0].n = 4;
        d.recipes[0].inputs[0].thing = " cloth, ".into();
        let map = d.map.as_mut().unwrap();
        map.places[0].x = 1.23456;
        map.places[0].y = f32::NAN;
        map.places[0].note = "a | b".into();
        map.paths.push([String::new(), "dock".into()]);
        d.scenes[0].items[1] = Item::Quest { act: " fail ".into(), quest: "a".into(), objective: "one".into() };
        d.sanitize();
        d.survives_text().unwrap();
        assert_eq!((d.quests[0].title.as_str(), d.quests[0].about.as_str(), d.quests[0].objectives[0].text.as_str()), ("Two / parts lines", "About", "x / y"));
        assert_eq!((d.quests[0].on_done[0].n, d.recipes[0].inputs[0].thing.as_str()), (0, "cloth"));
        let map = d.map.as_ref().unwrap();
        assert_eq!((map.places[0].x, map.places[0].y, map.places[0].note.as_str(), map.paths.len()), (1.0, 0.5, "a / b", 1));
        assert_eq!(d.scenes[0].items[1], Item::Quest { act: "fail".into(), quest: "a".into(), objective: String::new() });
        for broken in [
            |d: &mut Doc| d.quests[0].id.clear(),
            |d: &mut Doc| d.quests[0].objectives[0].id.clear(),
            |d: &mut Doc| d.recipes[0].id = "two words".into(),
            |d: &mut Doc| d.recipes[0].outputs[0].thing.clear(),
            |d: &mut Doc| d.map.as_mut().unwrap().places[0].place.clear(),
            |d: &mut Doc| d.scenes[0].items[0] = Item::Quest { act: "meet".into(), quest: "a".into(), objective: String::new() },
        ] {
            let mut d = doc.clone();
            broken(&mut d);
            d.sanitize();
            assert!(d.survives_text().is_err());
        }
    }

    #[test]
    fn adventure_problems_are_found() {
        let src = "character p | P | #ffffff | p\ncharacter quest | Q\ncharacter visited | V\nplayer nobody\nitem key | Key\nvar trust | Trust\n\
                   quest a | A | by 10:00 | done nope >= 1\nobjective a one | One | after\nobjective a one | | done quest.zz == 1\nobjective a two | Two | done quest.a.three == 1\n\
                   on quest a done | go dock\non quest a fail | craft zz\n\
                   quest b |\nquest b | B | when crafted.zz >= 1 | fail visited.attic >= 1\n\
                   recipe r | | needs key 0, crown 1, key 1 | tools spoon | at attic | takes 30 | known quest.a.nine == 1 | then craft r\nrecipe r | R\n\
                   map M | image attic | roam nope >= 1\nmap_place pantry | | 1.5 0.5 | scene nowhere\nmap_place pantry | Pantry | 0 0 | minutes -3\nmap_place attic | Attic | 0.5 0.5 | scene start\n\
                   map_path pantry pantry\nmap_path pantry cellar\n\
                   *start\nquest start zz\nquest meet a nine\nend X\n";
        let (mut doc, errors) = Doc::parse(src);
        assert!(errors.is_empty(), "{:?}", errors);
        doc.quests[0].objectives[0].done = Some(Cond { var: "trust".into(), op: "~".into(), val: 1 });
        doc.scenes[0].items[0] = Item::Quest { act: "dance".into(), quest: String::new(), objective: String::new() };
        doc.scenes[0].items.insert(1, Item::Quest { act: "meet".into(), quest: "a".into(), objective: String::new() });
        let found: Vec<String> = problems(&doc).into_iter().map(|p| p.msg).collect();
        for want in [
            "the player character 'nobody' is not a character",
            "a character cannot have the id 'quest' here",
            "a character cannot have the id 'visited' here",
            "quest 'a' has a deadline but the story keeps no clock",
            "quest 'a', success: unknown property 'nope'",
            "quest 'a' has two objectives called 'one'",
            "objective 'one' comes after the one before it, but it is the first",
            "objective 'one': unknown comparison '~'",
            "asks after a quest 'zz' that the story does not have",
            "names an objective that quest 'a' does not have",
            "quest 'a', when it succeeds 1: 'go' cannot be done here",
            "quest 'a', when it fails 1: unknown recipe 'zz'",
            "two quests are called 'b'",
            "quest 'b' has no title to show in the journal",
            "quest 'b' is never taken up",
            "'crafted.zz' counts a recipe that the story does not have",
            "'visited.attic' names a place that does not exist",
            "recipe 'r': 'key' needs an amount of at least 1",
            "recipe 'r': unknown attribute, item or information 'crown'",
            "recipe 'r': unknown attribute, item or information 'spoon'",
            "recipe 'r' names 'key' twice among what it needs",
            "recipe 'r' names a place that does not exist: 'attic'",
            "recipe 'r' takes 30 minutes, but the story keeps no clock",
            "recipe 'r', when it is known: 'quest.a.nine' names an objective",
            "recipe 'r', effect 1: 'craft' cannot be done here",
            "two recipes are called 'r'",
            "recipe 'r' has no label",
            "recipe 'r' makes nothing",
            "the map's picture names a place that does not exist: 'attic'",
            "the map, when it can be opened: unknown property 'nope'",
            "map place 'pantry' is off the map",
            "map place 'pantry' goes to 'nowhere', which does not exist",
            "map place 'pantry' goes to no scene",
            "'pantry' is on the map twice",
            "map place 'pantry': a journey cannot take less than no time",
            "map place 'attic' names a place that does not exist",
            "a path on the map goes from 'pantry' to itself",
            "a path on the map goes to 'cellar', which is not on the map",
            "a quest block is start, done, fail or meet, not 'dance'",
            "which quest is not chosen",
            "quest 'a' has no objective 'nine'",
            "which objective is met is not chosen",
        ] {
            assert!(found.iter().any(|f| f.contains(want)), "missing '{}' in {:#?}", want, found);
        }
        // features that need the player's holdings, with no player
        let (doc, _) = Doc::parse("item cloth | Cloth\nrecipe r | R | needs cloth 1 | makes cloth 2\ncheat x | X | craft r\n*start\ntravel\nend X\n");
        let found: Vec<String> = problems(&doc).into_iter().map(|p| p.msg).collect();
        for want in ["the story has recipes but no player character", "'craft' here is done by the player, and the story has no player character", "the story has no map to travel on"] {
            assert!(found.iter().any(|f| f.contains(want)), "missing '{}' in {:#?}", want, found);
        }
        // a travel with every place behind a condition may be passed straight by
        let (doc, _) = Doc::parse("map M\nmap_place pantry | P | 0.5 0.5 | scene start | open trust >= 1\nvar trust | T\n*start\ntravel\nend X\n");
        let p = problems(&doc);
        assert!(p.iter().any(|p| p.level == "warning" && p.msg.contains("every place on the map has a condition")), "{:#?}", p);
        // a map nobody can open
        let (doc, _) = Doc::parse("map M\nmap_place pantry | P | 0.5 0.5 | scene start\n*start\nend X\n");
        assert!(problems(&doc).iter().any(|p| p.msg.contains("the map is never opened")), "{:#?}", problems(&doc));
        // scenes reached only by roaming the map are reached all the same
        let (doc, _) = Doc::parse("map M | roam trust >= 1\nmap_place pantry | P | 0.5 0.5 | scene far\nvar trust | T\n*start\nend X\n*far\nend Y\n");
        assert!(problems(&doc).iter().all(|p| !p.msg.contains("nothing leads")), "{:#?}", problems(&doc));
    }

    fn quest_news(news: &[GoalNews]) -> Vec<String> {
        news.iter().map(|n| format!("{} {} {}", n.kind, n.goal, n.text)).collect()
    }

    #[test]
    fn quests_are_taken_up_worked_through_and_ended() {
        let (_, s) = manor(
            "quest a | Find the key | when trust >= 1 | by 09:00\n\
             objective a look | Look around | done event.looked == 1\nobjective a get | Get the key | done p.key >= 1 | after\nobjective a extra | Something extra | done trust >= 50 | optional\n\
             on quest a done | add trust 10 | grant coat 1 | note Well done.\non quest a fail | set trust -5\n\
             quest b | Be told\nobjective b told | Be told\n\
             quest c | Keep calm | when trust >= 1 | fail event.panic == 1 | done event.calm == 1",
            "",
        );
        let mut vm = begun(&s);
        assert_eq!((vm.quest_status("a"), vm.value(&s, "quest.a")), (0, 0));
        vm.vars.insert("trust".into(), 1);
        vm.check_quests(&s);
        assert_eq!((vm.quest_status("a"), vm.quest_due.get("a").copied()), (1, Some(9 * 60)));
        assert_eq!(quest_news(&vm.take_goal_news()), ["quest_taken a Find the key", "quest_taken c Keep calm"]);
        // an objective that comes after another waits for it, even when its own condition holds
        vm.alter(&s, "p", "key", 1);
        vm.check_quests(&s);
        assert!(!vm.objective_met("a", "get") && !vm.objective_shown(&s, "a", 1) && vm.objective_shown(&s, "a", 0));
        vm.events.insert("looked".into());
        vm.check_quests(&s);
        // ... and the optional one is not waited for
        assert_eq!((vm.value(&s, "quest.a.look"), vm.value(&s, "quest.a.get"), vm.value(&s, "quest.a.extra")), (1, 1, 0));
        assert_eq!((vm.quest_status("a"), vm.var("trust"), vm.has(&s, "p", "coat")), (2, 11, 1));
        assert_eq!(quest_news(&vm.take_goal_news()), ["objective a Look around", "objective a Get the key", "note a Well done.", "quest_done a Find the key"]);
        assert!(vm.quest_due.is_empty());
        // over is over
        assert!(!vm.finish_quest(&s, "a", false) && vm.quest_status("a") == 2);
        vm.events.insert("panic".into());
        vm.check_quests(&s);
        assert_eq!((vm.quest_status("c"), quest_news(&vm.take_goal_news())), (-1, vec!["quest_failed c Keep calm".to_string()]));
        // out of time: failed, with what follows
        let mut vm = begun(&s);
        vm.vars.insert("trust".into(), 1);
        vm.check_quests(&s);
        vm.time_to(&s, 9 * 60);
        assert_eq!(vm.quest_status("a"), 1, "still the very minute");
        vm.pass_time(&s, 1);
        assert_eq!((vm.quest_status("a"), vm.var("trust")), (-1, -5));
        // taken up after its hour, the deadline is the next day's
        let mut vm = begun(&s);
        vm.time_to(&s, 10 * 60);
        vm.vars.insert("trust".into(), 1);
        vm.check_quests(&s);
        assert_eq!(vm.quest_due.get("a").copied(), Some(DAY + 9 * 60));
        // a quest with no condition is taken up only when a scene says so, and its objective met the same way
        let mut vm = begun(&s);
        vm.pass_time(&s, 60);
        assert_eq!(vm.quest_status("b"), 0);
        assert!(vm.start_quest(&s, "b") && !vm.start_quest(&s, "b") && !vm.start_quest(&s, "nope"));
        assert!(vm.meet_objective(&s, "b", "told") && !vm.meet_objective(&s, "b", "told") && !vm.meet_objective(&s, "b", "nope"));
        assert_eq!(vm.quest_status("b"), 2, "its one objective met");
        assert_eq!(quest_news(&vm.take_goal_news()), ["quest_taken b Be told", "objective b Be told", "quest_done b Be told"]);
        // met before it was taken up: it counts once it is (with nothing said of it before)
        let mut vm = begun(&s);
        assert!(vm.meet_objective(&s, "b", "told"));
        assert!(vm.take_goal_news().is_empty());
        vm.start_quest(&s, "b");
        assert_eq!(vm.quest_status("b"), 2);
        // ended by a scene before it was even taken up
        let mut vm = begun(&s);
        assert!(vm.finish_quest(&s, "a", false));
        assert_eq!((vm.quest_status("a"), quest_news(&vm.take_goal_news())), (-1, vec!["quest_taken a Find the key".to_string(), "quest_failed a Find the key".to_string()]));
    }

    #[test]
    fn quest_blocks_run_in_scenes_and_are_looked_at_with_every_line() {
        // a clock that does not move with lines: the quests are looked at all the same
        let (doc, errors) = Doc::parse(
            "character p | P | #ffffff | p\nplayer p\nitem key | Key\nclock 08:00 | 0\n\
             quest k | Key | when p.key >= 1 | done event.never == 1\nquest s | Story\nobjective s one | One\nobjective s two | Two | optional\n\
             *start\nn: One.\ngrant p key 1\nn: Two.\nquest start s\nquest meet s one\nn: Three.\nquest fail s\nquest done s\nend X\n",
        );
        assert!(errors.is_empty() && problems(&doc).iter().all(|p| p.level != "error"), "{:?} {:#?}", errors, problems(&doc));
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        let mut said = Vec::new();
        while let Some((_, cmd)) = vm.next(&s) {
            if let Cmd::Say { text, .. } = &cmd {
                said.push((text.clone(), vm.quest_status("k"), vm.quest_status("s")));
            }
            if matches!(cmd, Cmd::End(..)) {
                break;
            }
        }
        assert_eq!(said, [("One.".to_string(), 0, 0), ("Two.".to_string(), 0, 0), ("Three.".to_string(), 1, 2)]);
        assert_eq!(vm.clock, 8 * 60);
        assert_eq!(vm.quest_status("s"), 2, "a quest that is over stays over");
    }

    #[test]
    fn a_thing_named_twice_in_a_recipe_is_needed_all_at_once() {
        let (_, s) = manor(
            "recipe twice | Twice | needs cloth, cloth 3 | makes coat 1\nrecipe stitch | Stitch | needs thread 1 | tools thread | makes key 1",
            "",
        );
        let mut vm = begun(&s);
        // (3 cloth held, 1 + 3 needed; 1 thread held, 1 used up and 1 to hand)
        assert_eq!(vm.can_craft(&s, "p", "twice"), Err("needs 1 more cloth".into()));
        assert_eq!(vm.can_craft(&s, "p", "stitch"), Err("needs 1 more thread (one is the tool)".into()));
        vm.alter(&s, "p", "cloth", 1);
        vm.alter(&s, "p", "thread", 1);
        assert_eq!((vm.can_craft(&s, "p", "twice"), vm.can_craft(&s, "p", "stitch")), (Ok(()), Ok(())));
        vm.craft(&s, "p", "twice").unwrap();
        vm.craft(&s, "p", "stitch").unwrap();
        assert_eq!((vm.has(&s, "p", "cloth"), vm.has(&s, "p", "coat"), vm.has(&s, "p", "thread"), vm.has(&s, "p", "key")), (0, 1, 1, 1));
    }

    #[test]
    fn things_are_made_from_other_things() {
        let (_, s) = manor(
            "recipe coat | A coat | needs cloth 2, thread 1 | tools needle | makes coat 1 | at pantry | takes 30 | known trust >= 1 | then add trust 1 | then note Snug.\n\
             recipe rag | A rag | needs cloth 1 | makes key 1\ncheat sew | Sewn | craft rag",
            "",
        );
        let mut vm = begun(&s);
        assert_eq!(vm.can_craft(&s, "p", "coat"), Err("not known".into()));
        assert_eq!(vm.can_craft(&s, "p", "nope"), Err("there is no recipe 'nope'".into()));
        assert_eq!(vm.can_craft(&s, "nobody", "rag"), Err("nobody to make it".into()));
        vm.vars.insert("trust".into(), 1);
        assert_eq!(vm.can_craft(&s, "p", "coat"), Err("must be at the pantry".into()));
        vm.place = "pantry".into();
        assert_eq!(vm.can_craft(&s, "p", "coat"), Err("needs the needle".into()));
        assert_eq!(vm.craft(&s, "p", "coat"), Err("needs the needle".into()));
        vm.alter(&s, "p", "needle", 1);
        assert_eq!(vm.can_craft(&s, "p", "coat"), Ok(()));
        let before = vm.clock;
        vm.take_goal_news();
        vm.craft(&s, "p", "coat").unwrap();
        assert_eq!((vm.has(&s, "p", "cloth"), vm.has(&s, "p", "thread"), vm.has(&s, "p", "needle"), vm.has(&s, "p", "coat")), (1, 0, 1, 1));
        assert_eq!((vm.clock - before, vm.var("trust"), vm.value(&s, "crafted.coat")), (30, 2, 1));
        assert_eq!(vm.changes, vec![("p".to_string(), "cloth".to_string(), -2), ("p".to_string(), "thread".to_string(), -1), ("p".to_string(), "coat".to_string(), 1)]);
        assert_eq!(vm.take_goal_news(), vec![
            GoalNews { who: String::new(), goal: String::new(), kind: "note", text: "Snug.".into() },
            GoalNews { who: "p".into(), goal: "coat".into(), kind: "crafted", text: "A coat".into() },
        ]);
        assert_eq!(vm.can_craft(&s, "p", "coat"), Err("needs 1 more cloth".into()));
        assert_eq!(s.thing_name("coat"), "warm coat");
        // two things used together: a recipe that knows them both
        assert_eq!(vm.recipe_combining(&s, "cloth", "needle").map(|r| r.id.as_str()), Some("coat"));
        assert_eq!(vm.recipe_combining(&s, "needle", "thread").map(|r| r.id.as_str()), Some("coat"));
        assert!(vm.recipe_combining(&s, "cloth", "cloth").is_none() && vm.recipe_combining(&s, "key", "cloth").is_none());
        vm.vars.insert("trust".into(), 0);
        assert!(vm.recipe_combining(&s, "cloth", "needle").is_none(), "not known any more");
        // a cheat code makes it as the player
        assert_eq!(vm.apply_cheat(&s, "SEW").as_deref(), Some("Sewn"));
        assert_eq!((vm.has(&s, "p", "cloth"), vm.has(&s, "p", "key"), vm.value(&s, "crafted.rag")), (0, 1, 1));
        assert_eq!(vm.changes.len(), 2);
        // someone else makes it where they are, as a step of a goal: when they can, and it takes its time
        let (_, s) = manor(
            "recipe coat | A coat | needs cloth 2, thread 1 | tools needle | makes coat 1 | at pantry | takes 30 | known trust >= 1\n\
             goal c sew | Sew a coat | when trust >= 1\nstep c sew | craft coat\nstep c sew | note Cook is wearing a new coat.",
            "",
        );
        let mut vm = begun(&s);
        vm.pass_time(&s, 5);
        assert_eq!(vm.has(&s, "c", "coat"), 0, "not known yet");
        vm.vars.insert("trust".into(), 1);
        vm.pass_time(&s, 1);
        assert_eq!((vm.has(&s, "c", "coat"), vm.has(&s, "c", "cloth"), vm.goal_status(&s, "c", "sew")), (1, 0, 0));
        vm.pass_time(&s, 29);
        assert_eq!(vm.goal_status(&s, "c", "sew"), 0, "still at it");
        vm.pass_time(&s, 1);
        assert_eq!(vm.goal_status(&s, "c", "sew"), 1);
        assert_eq!(kinds(&vm.take_goal_news()), ["c sew taken", "c coat crafted", "c sew note", "c sew done"]);
    }

    #[test]
    fn the_map_shows_places_and_takes_the_player_there() {
        let (_, s) = manor(
            "map House | image vista | roam trust >= 1\n\
             map_place pantry | The pantry | 0.2 0.3 | scene pantry_s | minutes 15\n\
             map_place study | The study | 0.8 0.4 | scene study_s | open p.key >= 1 | note Locked.\n\
             map_place dock | The dock | 0.5 0.9 | scene study_s | show trust >= 2\nmap_path pantry study",
            "*pantry_s\nn: The pantry.\ntravel\n*study_s\nend Study\n",
        );
        let mut vm = begun(&s);
        let spots = vm.map_places(&s);
        assert_eq!(spots.iter().map(|p| (p.place.as_str(), p.open)).collect::<Vec<_>>(), [("pantry", true), ("study", false)]);
        assert_eq!(spots[1], MapSpot { place: "study".into(), label: "The study".into(), x: 0.8, y: 0.4, open: false, note: "Locked.".into(), minutes: 0 });
        assert!(!vm.can_roam(&s));
        vm.vars.insert("trust".into(), 2);
        assert!(vm.can_roam(&s) && vm.map_places(&s).len() == 3);
        assert_eq!(vm.travel(&s, "study"), Err("Locked.".into()));
        assert_eq!(vm.travel(&s, "attic"), Err("'attic' is not on the map".into()));
        vm.vars.insert("trust".into(), 0);
        assert!(vm.travel(&s, "dock").is_err(), "not shown now");
        let before = vm.clock;
        vm.travel(&s, "pantry").unwrap();
        assert_eq!((vm.clock - before, vm.value(&s, "visited.pantry"), vm.place.as_str()), (15, 1, "pantry"));
        assert_eq!(s.label_at(vm.pc).map(|(l, _)| l), Some("pantry_s"));
        // a Travel block stops the story for the player to pick
        let mut stops = Vec::new();
        while let Some((_, cmd)) = vm.next(&s) {
            match cmd {
                Cmd::Travel => {
                    stops.push("travel");
                    vm.alter(&s, "p", "key", 1);
                    vm.travel(&s, "study").unwrap();
                }
                Cmd::End(title, _) => {
                    assert_eq!(title, "Study");
                    break;
                }
                _ => {}
            }
        }
        assert_eq!((stops, vm.value(&s, "visited.study")), (vec!["travel"], 1));
        // no map: nowhere to go, and nothing to roam
        let (_, s) = manor("", "");
        assert!(Vm::new(&s).map_places(&s).is_empty() && !Vm::new(&s).can_roam(&s) && Vm::new(&s).travel(&s, "pantry").is_err());
    }

    #[test]
    fn the_example_adventure_plays_to_its_endings() {
        let (doc, _) = Doc::parse(ADVENTURE);
        let s = Script::compile(&doc);
        let mut vm = Vm::new(&s);
        vm.jump(&s, "start");
        let (mut endings, mut paths) = (BTreeSet::new(), 0);
        explore(&s, vm, &mut endings, &mut paths);
        assert_eq!(endings.into_iter().collect::<Vec<_>>(), ["Kept", "Thanks"]);
        // one way through, with what was said about the quests and the pie, and what the cutscene showed
        let mut vm = Vm::new(&s);
        let (mut news, mut shown) = (Vec::new(), Vec::new());
        for _ in 0..1000 {
            if let Some(label) = vm.due_cutscene(&s) {
                shown.push(format!("cutscene {}", label));
                vm.call_scene(&s, &label);
            }
            let next = vm.next(&s);
            news.extend(vm.take_goal_news());
            match next {
                Some((_, Cmd::Travel)) => {
                    let first = vm.map_places(&s).into_iter().find(|p| p.open).unwrap();
                    vm.travel(&s, &first.place).unwrap();
                }
                Some((_, Cmd::Explore(place))) => shown.push(format!("explore {} -> {}", place, vm.auto_explore(&s, &place).unwrap_or_default())),
                Some((_, Cmd::Choice(opts))) => vm.choose(&s, &opts[0].target),
                Some((_, Cmd::End(title, _))) => {
                    assert_eq!(title, "Thanks");
                    break;
                }
                Some((_, cmd @ (Cmd::Camera { .. } | Cmd::Shake { .. } | Cmd::Letterbox(_) | Cmd::Wait(_) | Cmd::Fade { .. } | Cmd::Walk { .. }))) => shown.push(format!("{:?}", cmd)),
                Some((_, Cmd::Say { text, .. })) if vm.in_cutscene() => shown.push(text),
                Some(_) => {}
                None => panic!("ran off the end"),
            }
        }
        assert_eq!(
            news.iter().map(|n| format!("{} {}", n.kind, n.goal)).collect::<Vec<_>>(),
            ["quest_taken ball", "quest_taken find", "taken bake", "crafted pie", "objective find", "objective find", "note find", "quest_done find", "note bake", "done bake", "objective ball", "objective ball", "quest_done ball"]
        );
        assert_eq!(shown, [
            "Walk { who: \"q\", slot: 0, secs: 1.0 }",
            "explore pantry -> found_key",
            "cutscene bell",
            "Letterbox(true)",
            "Camera { x: 0.5, y: 0.3, zoom: 1.5, secs: 2.0 }",
            "Shake { secs: 0.6, strength: 5.0 }",
            "Somewhere upstairs, a bell rings for the ball.",
            "Wait(1.0)",
            "Camera { x: 0.5, y: 0.5, zoom: 1.0, secs: 1.0 }",
            "Letterbox(false)",
            "Fade { to: \"black\", secs: 1.0 }",
            "Fade { to: \"in\", secs: 1.0 }",
        ]);
        assert_eq!((vm.value(&s, "seen.bell"), vm.value(&s, "spot.pantry.shelf"), vm.has(&s, "p", "key")), (1, 0, 1));
        assert_eq!((vm.quest_status("find"), vm.quest_status("ball"), vm.var("trust"), vm.has(&s, "c", "pie")), (2, 2, 2, 1));
        assert_eq!((vm.value(&s, "visited.pantry"), vm.value(&s, "visited.ballroom"), vm.value(&s, "visited.study")), (1, 1, 0));
        // the disguise can be made in the study, and is counted
        vm.place = "study".into();
        vm.craft(&s, "p", "disguise").unwrap();
        assert_eq!((vm.has(&s, "p", "disguise"), vm.value(&s, "crafted.disguise")), (1, 1));
    }


    // ------------------------------------------- exploring places, and cutscenes

    #[test]
    fn spots_talks_and_cutscenes_round_trip_through_text_and_json() {
        let src = "character p | P | #ffffff | p\ncharacter c | Cook | #ffb070 | c\nplayer p\nitem key | Key\nschedule c | 05:00 pantry\nclock 08:00 | 1\nvar heat | Heat\n\
                   spot pantry kettle | The kettle | 0.4 0.3 0.1 0.12 | look It is still warm. | take key 2 | show heat >= 0 | go hall\n\
                   use pantry kettle | key | when heat >= 1 | say The lid opens. | goto hall | add heat 1 | note Hot. | consume\n\
                   use pantry kettle\n\
                   spot pantry door |  | 0.8 0 0.2 1\n\
                   talk c | pantry | hall | when heat >= 0\ntalk c |  | hall\n\
                   *start\nbg pantry\nexplore\nexplore pantry\nend X\n\
                   *hall\ncutscene heat >= 3 | every | priority 2\nletterbox on\ncamera 0.3 0.5 1.4 | 2\ncamera 0.5 0.5 1\nshake 0.5 | 6\nwait 1.5\nfade black | 1\nfade in\n\
                   walk c right | 1.5\nwalk c left\nletterbox off\nreturn\n*calm\ncutscene event.calm == 1\nn: Calm.\n";
        let (doc, errors) = Doc::parse(src);
        assert!(errors.is_empty(), "{:?}", errors);
        let k = &doc.spots[0];
        assert_eq!((k.place.as_str(), k.id.as_str(), k.label.as_str(), k.x, k.y, k.w, k.h), ("pantry", "kettle", "The kettle", 0.4, 0.3, 0.1, 0.12));
        assert_eq!((k.look.as_str(), k.take.clone(), k.go.as_str()), ("It is still warm.", Some(Amount { thing: "key".into(), n: 2 }), "hall"));
        assert_eq!(k.uses[0], SpotUse {
            thing: "key".into(),
            when: Some(Cond { var: "heat".into(), op: ">=".into(), val: 1 }),
            say: "The lid opens.".into(),
            effects: vec![Action { act: "add".into(), var: "heat".into(), n: 1, ..Action::default() }, Action { act: "note".into(), text: "Hot.".into(), ..Action::default() }],
            goto: "hall".into(),
            consume: true,
        });
        assert_eq!(k.uses[1], SpotUse::default());
        assert_eq!(doc.talks[1], TalkDef { who: "c".into(), place: String::new(), scene: "hall".into(), when: None });
        assert_eq!(doc.scenes[0].items[1..3], [Item::Explore { place: String::new() }, Item::Explore { place: "pantry".into() }]);
        assert_eq!(doc.scenes[1].cutscene, Some(CutsceneDef { when: Cond { var: "heat".into(), op: ">=".into(), val: 3 }, once: false, priority: 2 }));
        assert_eq!(doc.scenes[2].cutscene, Some(CutsceneDef { when: Cond { var: "event.calm".into(), op: "==".into(), val: 1 }, once: true, priority: 0 }));
        assert_eq!(doc.scenes[1].items[1..4], [Item::Camera { x: 0.3, y: 0.5, zoom: 1.4, secs: 2.0 }, Item::Camera { x: 0.5, y: 0.5, zoom: 1.0, secs: 0.0 }, Item::Shake { secs: 0.5, strength: 6.0 }]);
        assert_eq!(doc.scenes[1].items[7], Item::Walk { who: "c".into(), slot: "right".into(), secs: 1.5 });
        assert_eq!(doc.scenes[1].items.last(), Some(&Item::Return {}));
        // through text and back, and through the editor's JSON
        let (again, errors) = Doc::parse(&doc.to_text());
        assert!(errors.is_empty(), "{:?}", errors);
        assert_eq!(again, doc);
        assert_eq!(again.to_text(), doc.to_text());
        doc.survives_text().unwrap();
        let json = serde_json::to_string(&doc).unwrap();
        for key in [r#""t":"explore","place":"""#, r#""t":"return""#, r#""t":"camera","x":0.3"#, r#""cutscene":{"when""#, r#""cutscene":null"#, r#""consume":true"#] {
            assert!(json.contains(key), "{} in {}", key, json);
        }
        let mut back: Doc = serde_json::from_str(&json).unwrap();
        back.sanitize();
        assert_eq!(back, doc);
        // a story without any of it still writes the fields
        let plain = serde_json::to_string(&story()).unwrap();
        assert!(plain.contains(r#""spots":[]"#) && plain.contains(r#""talks":[]"#), "{}", plain);
        // a cutscene written with only a condition plays once
        let old: CutsceneDef = serde_json::from_str(r#"{"when":{"var":"heat","op":">=","val":1}}"#).unwrap();
        assert!(old.once && old.priority == 0);
        // what the editor leaves behind is tidied into something the file can hold
        let mut messy = doc.clone();
        messy.spots[0].x = 1.7;
        messy.spots[0].look = "two\nlines | here".into();
        messy.spots[0].uses[0].say = "a | b".into();
        messy.scenes[1].items[1] = Item::Camera { x: f32::NAN, y: 0.12345, zoom: 0.5, secs: -1.0 };
        messy.sanitize();
        assert_eq!((messy.spots[0].x, messy.spots[0].look.as_str(), messy.spots[0].uses[0].say.as_str()), (1.0, "two lines / here", "a / b"));
        assert_eq!(messy.scenes[1].items[1], Item::Camera { x: 0.0, y: 0.123, zoom: 1.0, secs: 0.0 });
        messy.survives_text().unwrap();
    }

    #[test]
    fn a_talk_with_no_scene_and_a_take_with_no_thing_survive_text() {
        let base = "character p | P | #ffffff | p\ncharacter c | C | #ffffff | c\nplayer p\nitem key | Key\n\
                    spot pantry k | K | 0.1 0.1 0.1 0.1 | take key 1\ntalk c | pantry | start\n*start\nbg pantry\nexplore\nend X\n";
        let (mut doc, errors) = Doc::parse(base);
        assert!(errors.is_empty(), "{:?}", errors);
        doc.talks[0].scene.clear();
        doc.spots[0].take.as_mut().unwrap().thing.clear();
        for place in ["pantry", ""] {
            doc.talks[0].place = place.into();
            doc.survives_text().unwrap();
        }
        let text = doc.to_text();
        assert!(text.contains("\ntalk c\n") && text.contains("| take  1"), "{}", text);
        let found: Vec<String> = problems(&doc).into_iter().map(|p| p.msg).collect();
        for want in ["talking to c goes to no scene", "spot 'pantry k': what is taken is not chosen"] {
            assert!(found.iter().any(|f| f.contains(want)), "missing '{}' in {:#?}", want, found);
        }
    }

    #[test]
    fn a_door_behind_a_click_with_no_goto_is_not_a_sure_way_on() {
        let story = |use_line: &str| format!(
            "character p | P | #ffffff | p\nplayer p\nvar heat | Heat\nspot pantry door | Door | 0.1 0.1 0.2 0.2 | go hall\n{}\n\
             *start\nbg pantry\nn: Look.\nexplore\nend Fell\n*hall\nend Hall\n",
            use_line
        );
        let found = |use_line: &str| {
            let (doc, errors) = Doc::parse(&story(use_line));
            assert!(errors.is_empty(), "{:?}", errors);
            problems(&doc).into_iter().map(|p| format!("{} {}", p.level, p.msg)).collect::<Vec<_>>()
        };
        // (a click with no condition always answers first: the door is never gone through)
        let p = found("use pantry door |  | say It is stuck.");
        assert!(p.iter().any(|m| m.starts_with("error") && m.contains("nothing in 'pantry' leads on")), "{:#?}", p);
        // (one with a condition may answer instead of the door)
        let p = found("use pantry door |  | when heat >= 1 | say It is stuck.");
        assert!(p.iter().any(|m| m.starts_with("warning") && m.contains("everything that leads on from 'pantry'")), "{:#?}", p);
        // (nor is a use that goes somewhere while an earlier one with a condition may answer instead)
        let p = found("use pantry door |  | when heat >= 1 | say It is stuck.\nuse pantry door |  | say Through. | goto hall");
        assert!(p.iter().any(|m| m.contains("everything that leads on from 'pantry'")), "{:#?}", p);
        // (one that goes somewhere itself is still a sure way on, and so is a use of a thing:
        // then what follows the explore is never reached, as after any sure way on)
        for use_line in ["use pantry door |  | say Through. | goto hall", "use pantry door | key | say Unlocked."] {
            let p = found(&format!("item key | Key\n{}", use_line));
            assert!(!p.iter().any(|m| m.contains("leads on")), "{}: {:#?}", use_line, p);
            assert!(p.iter().any(|m| m.contains("never reached")), "{}: {:#?}", use_line, p);
        }
    }

    #[test]
    fn a_way_on_is_found_in_whatever_order_the_player_does_things() {
        let leads = |text: &str| {
            let (doc, errors) = Doc::parse(text);
            assert!(errors.is_empty(), "{:?}", errors);
            let s = Script::compile(&doc);
            Vm::new(&s).could_lead_on(&s, "pantry")
        };
        // the key kept for the door, not spent on the chest listed first
        assert!(leads("title Key
character p | Pip | #c8b4ff | p
player p
item key | Key
item coin | Coin
var open | Open | 0
holds p | key
spot pantry chest | The chest | 0.1 0.1 0.2 0.2
use pantry chest | key | say Click. | consume | grant coin 1
spot pantry door | The door | 0.4 0.1 0.2 0.2
use pantry door | key | say Unlocked. | consume | set open 1
spot pantry gate | The gate | 0.7 0.1 0.2 0.2
use pantry gate |  | when open >= 1 | say Through. | goto cellar
*start
bg pantry
n: Look.
explore
n: SKIPPED
end Fell | .
*cellar
end Cellar | .
"));
        // levers set just so: A on, B off, C on (never all flipped together)
        assert!(leads("title Toggle
character p | Pip | #c8b4ff | p
player p
item rod | Rod
var a | A | 0
var b | B | 0
var c | C | 0
spot pantry la | Lever A | 0.1 0.1 0.1 0.1
use pantry la |  | when a == 0 | say a on | set a 1
use pantry la |  | when a == 1 | say a off | set a 0
spot pantry lb | Lever B | 0.3 0.1 0.1 0.1
use pantry lb |  | when b == 0 | say b on | set b 1
use pantry lb |  | when b == 1 | say b off | set b 0
spot pantry lc | Lever C | 0.5 0.1 0.1 0.1
use pantry lc |  | when c == 0 | say c on | set c 1 | grant rod 1
use pantry lc |  | when c == 1 | say c off | set c 0 | grant rod -1
spot pantry gate | Gate | 0.7 0.1 0.1 0.1 | show b == 0
use pantry gate | rod | when a == 1 | say ok | goto cellar
*start
bg pantry
n: Look.
explore
n: SKIPPED
end Fell | .
*cellar
end Cellar | .
"));
        // the second of two recipes that both use the wood
        let wood = "title Wood\ncharacter p | Pip | #c8b4ff | p\nplayer p\nitem wood | Wood\nitem nail | Nail\nitem flint | Flint\nitem plank | Plank\nitem torch | Torch\n\
            holds p | wood 1\nholds p | nail 1\nholds p | flint 1\nrecipe plank | Plank | needs wood 1, nail 1 | makes plank 1\nrecipe torch | Torch | needs wood 1, flint 1 | makes torch 1\n\
            spot pantry dark | The dark | 0.1 0.1 0.2 0.2\nuse pantry dark | torch | say Lit. | goto cellar\n*start\nbg pantry\nexplore\nend Fell | .\n*cellar\nend Cellar | .\n";
        assert!(leads(wood));
        // ... and with no torch to be had, no way on
        assert!(!leads(&wood.replace("holds p | flint 1\n", "")));
    }

    #[test]
    fn the_loop_check_counts_plays_and_stops_at_a_return() {
        let found = |scene: &str| {
            let (doc, errors) = Doc::parse(&format!("var heat | Heat\n*start\nn: One.\nend X\n{}", scene));
            assert!(errors.is_empty(), "{:?}", errors);
            problems(&doc).into_iter().map(|p| format!("{} {}", p.level, p.msg)).collect::<Vec<_>>()
        };
        let looping = |p: &[String]| p.iter().any(|m| m.contains("keeps its own condition") || m.contains("nothing in the cutscene changes"));
        // its own play count goes up each time it plays
        assert!(!looping(&found("*ring\ncutscene seen.ring < 3 | every\nn: Ring.\n")), "{:#?}", found("*ring\ncutscene seen.ring < 3 | every\nn: Ring.\n"));
        let p = found("*ring\ncutscene seen.ring >= 1 | every\nn: Ring.\n");
        assert!(p.iter().any(|m| m.starts_with("error") && m.contains("keeps its own condition ('seen.ring')")), "{:#?}", p);
        // what comes after a return is not done
        let p = found("*ring\ncutscene heat >= 1 | every\nset heat 0\nn: Ring.\nreturn\nset heat 5\n");
        assert!(!looping(&p), "{:#?}", p);
        let p = found("*ring\ncutscene heat >= 1 | every\nn: Ring.\nreturn\nset heat 0\n");
        assert!(p.iter().any(|m| m.contains("nothing in the cutscene changes what it tests ('heat')")), "{:#?}", p);
    }

    #[test]
    fn explore_and_cutscene_lines_written_badly_are_reported() {
        for (line, want) in [
            ("spot pantry | K | 0.1 0.1 0.1 0.1", "spot needs"),
            ("spot pantry k | K | 0.1 0.1 0.1", "spot needs"),
            ("spot pantry k | K | 0.1 0.1 0.1 x", "bad position 'x'"),
            ("spot pantry k | K | 0.1 0.1 0.1 0.1 | take key 1, coat 1", "one thing and an amount"),
            ("spot pantry k | K | 0.1 0.1 0.1 0.1 | look A | look B", "a spot has one 'look' part"),
            ("spot pantry k | K | 0.1 0.1 0.1 0.1 | smell A", "should start with look, take, show or go"),
            ("use pantry nothing | key", "spot 'pantry nothing', which is not"),
            ("talk c d | pantry | s", "talk needs"),
            ("camera 0.5 0.5", "camera needs"),
            ("shake 0.5", "shake needs"),
            ("fade grey | 1", "fade is to black, white or in"),
            ("walk c | 1", "walk needs"),
            ("wait soon", "bad number 'soon'"),
        ] {
            let (_, errors) = Doc::parse(&format!("character c | C\nitem key | Key\nspot pantry k | K | 0.1 0.1 0.1 0.1\n{}\n*start\nend X\n", line));
            assert!(errors.iter().any(|e| e.contains(want)), "'{}': wanted '{}' in {:?}", line, want, errors);
        }
        // a use whose second part is not one item
        let (_, errors) = Doc::parse("spot pantry k | K | 0.1 0.1 0.1 0.1\nuse pantry k | say Hello\n*start\nend X\n");
        assert!(errors.iter().any(|e| e.contains("the second part of a use is the item")), "{:?}", errors);
        // a cutscene line comes straight under its scene's label, once
        for src in ["*start\nn: Hi.\ncutscene heat >= 1\nend X\n", "*start\ncutscene heat >= 1\ncutscene heat >= 2\nend X\n", "cutscene heat >= 1\n*start\nend X\n"] {
            let (doc, errors) = Doc::parse(src);
            assert!(errors.iter().any(|e| e.contains("a cutscene line goes straight under a scene's label")), "{}: {:?}", src, errors);
            assert!(doc.scenes.iter().flat_map(|s| &s.items).chain(doc.header.iter().map(|_| &Item::Return {})).count() > 0);
        }
        let (doc, errors) = Doc::parse("*start\n# @chapter One\n# @pos 10 20\ncutscene heat >= 1 | priority -1\nend X\n");
        assert!(errors.is_empty(), "{:?}", errors);
        assert_eq!((doc.scenes[0].chapter.as_str(), doc.scenes[0].pos, doc.scenes[0].cutscene.as_ref().map(|c| c.priority)), ("One", Some((10.0, 20.0)), Some(-1)));
    }

    #[test]
    fn explore_and_cutscene_problems_are_found() {
        let src = "character p | P | #ffffff | p\ncharacter spot | S\ncharacter seen | Z\ncharacter g | Ghost\nitem key | Key\nvar heat | Heat\n\
                   spot pantry k | | 0.9 0.5 0.3 0.1 | take key 0 | go nowhere | show nope >= 1\nspot pantry k | K | 0.1 0.1 0.1 0.1\nspot attic a | A | 0.1 0.1 0.1 0.1 | look Dusty.\n\
                   use pantry k | crown | goto gone | go pantry\nuse pantry k | | consume\nuse pantry k |\n\
                   spot pantry bare | Bare | 0.5 0.5 0.1 0.1\ntalk nobody | attic | nowhere\ntalk g | pantry | start\ntalk p | pantry | start\n\
                   *start\nbg pantry\nn: Look.\nexplore cellar_z\nexplore axis\nif seen.start == 1 goto start\nif spot.pantry.zz == 1 goto start\nexplore\nend X\n\
                   *loop\ncutscene heat >= 1 | every\nadd heat 1\nn: Hotter.\n\
                   *still\ncutscene event.x == 1 | every\nn: Again.\n\
                   *fine\ncutscene heat == 2 | every\nset heat 0\nn: Cooled.\n\
                   *shots\ncamera 1.5 0.5 0.5 | -1\nshake 0 | 0\nwait 0\nfade grey\nwalk g middle\nwalk nobody left\n";
        let (mut doc, errors) = Doc::parse(src);
        assert!(errors.iter().all(|e| e.contains("fade is to")), "{:?}", errors);
        doc.scenes[4].items[3] = Item::Fade { to: "grey".into(), secs: 0.0 };
        let found: Vec<String> = problems(&doc).into_iter().map(|p| p.msg).collect();
        for want in [
            "a character cannot have the id 'spot' here",
            "a character cannot have the id 'seen' here",
            "spot 'pantry k' must be a box with some width and height inside the picture",
            "spot 'pantry k': what is taken needs an amount of at least 1",
            "spot 'pantry k' is taken into the inventory, and the story has no player character",
            "spot 'pantry k' goes to 'nowhere', which does not exist",
            "spot 'pantry k', when it is there: unknown property 'nope'",
            "spot 'pantry k' has no label",
            "'pantry' has two spots called 'k'",
            "spot 'attic a' is in a place that does not exist: 'attic'",
            "use 1: unknown attribute, item or information 'crown'",
            "use 1 is of something from the inventory, and the story has no player character",
            "use 1 goes to 'gone', which does not exist",
            "use 1, effect 1: 'go' cannot be done here",
            "use 2 uses nothing up",
            "use 3 does nothing",
            "use 3 is never used: one before it, with no condition, is for the same click",
            "spot 'pantry bare' does nothing when it is clicked",
            "talking to nobody names someone who is not a character",
            "talking to nobody names a place that does not exist: 'attic'",
            "talking to nobody goes to 'nowhere', which does not exist",
            "talking to g: they have no portrait to click",
            "explores a place that does not exist: 'cellar_z'",
            "there is nothing to click in 'axis'",
            "'seen.start' counts the plays of a cutscene, and 'start' is not one",
            "'spot.pantry.zz' names a spot that the story does not have",
            "the cutscene keeps its own condition ('heat') true",
            "nothing in the cutscene changes what it tests ('event.x')",
            "the camera's point must be from 0 to 1",
            "the camera's zoom must be from 1",
            "the camera's move must take from 0 to 600 seconds",
            "a shake needs to last a while",
            "a shake needs a strength",
            "a wait needs a number of seconds",
            "a fade is to black, white or in, not 'grey'",
            "unknown position 'middle'",
            "'g' has no portrait to walk across the stage",
            "unknown character 'nobody'",
        ] {
            assert!(found.iter().any(|f| f.contains(want)), "missing '{}' in {:#?}", want, found);
        }
        // a cutscene that cools down its own condition is fine, and plays by itself: it is reached, and does not run off the end
        let p = problems(&doc);
        assert!(!p.iter().any(|p| p.scene == "fine"), "{:#?}", p);
        assert!(!p.iter().any(|p| p.scene == "still" && p.msg.contains("nothing leads")), "{:#?}", p);
        // with the player, exploring a place whose ways on all have conditions may be passed straight by
        let (doc, _) = Doc::parse("character p | P | #ffffff | p\nplayer p\nvar heat | Heat\nspot pantry d | Door | 0.1 0.1 0.1 0.1 | go start | show heat >= 1\n*start\nbg pantry\nexplore\nend X\n");
        assert!(problems(&doc).iter().any(|p| p.level == "warning" && p.msg.contains("everything that leads on from 'pantry' has a condition")), "{:#?}", problems(&doc));
        // ... and a place where nothing leads on at all is a dead end
        let (doc, _) = Doc::parse("spot pantry d | Door | 0.1 0.1 0.1 0.1 | look Shut.\n*start\nexplore pantry\nend X\n");
        assert!(problems(&doc).iter().any(|p| p.level == "error" && p.msg.contains("nothing in 'pantry' leads on")), "{:#?}", problems(&doc));
        // a return with no cutscene in the story does nothing
        let (doc, _) = Doc::parse("*start\nreturn\nend X\n");
        assert!(problems(&doc).iter().any(|p| p.msg.contains("a return ends a cutscene, and the story has none")), "{:#?}", problems(&doc));
        // scenes reached only from a hotspot or a talk are reached
        let (doc, _) = Doc::parse("character p | P | #ffffff | p\ncharacter c | C | #ffffff | c\nschedule c | 05:00 pantry\nclock 08:00 | 0\nplayer p\nspot pantry d | Door | 0.1 0.1 0.1 0.1 | go far\ntalk c | pantry | chat\n*start\nexplore pantry\n*far\nend Y\n*chat\nend Z\n");
        let p = problems(&doc);
        assert!(p.iter().all(|p| p.level != "error" && !p.msg.contains("nothing leads")), "{:#?}", p);
    }

    /// The pantry to explore: a jar to take a key from, a chest the key
    /// opens, a door out, and Cook to talk to.
    fn pantry() -> (Doc, Script) {
        manor(
            "item gem | Gem\nvar opened | Opened\n\
             spot pantry jar | The jar | 0.1 0.1 0.1 0.1 | look A jar. | take key 1\n\
             spot pantry chest | The chest | 0.3 0.3 0.2 0.2 | look Locked.\n\
             use pantry chest | key | when opened == 0 | say It opens. | set opened 1 | grant gem 1 | note Shiny. | consume\n\
             use pantry chest | | when opened == 1 | say Empty now.\n\
             spot pantry door | The door | 0.8 0 0.2 1 | go out | show opened == 1\n\
             spot pantry rug | The rug | 0.5 0.8 0.3 0.1\n\
             talk c | pantry | chat | when opened == 1\ntalk c | study | start",
            "*look\nexplore pantry\nend Nowhere\n*out\nend Out\n*chat\nc: Well done.\nend Chat\n",
        )
    }

    #[test]
    fn clicking_hotspots_looks_takes_uses_and_leads_on() {
        let (_, s) = pantry();
        let mut vm = begun(&s);
        let ids = |vm: &Vm| vm.spots_here(&s, "pantry").iter().map(|sp| sp.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&vm), ["jar", "chest", "rug"]);
        assert!(vm.spots_here(&s, "study").is_empty());
        // looking with nothing in hand; a spot with nothing to say; one not there
        let looked = vm.click_spot(&s, "pantry", "chest", None);
        assert_eq!(looked, SpotOutcome { say: "Locked.".into(), ..SpotOutcome::default() });
        let nothing = SpotOutcome { say: "Nothing happens.".into(), nothing: true, ..SpotOutcome::default() };
        assert_eq!(vm.click_spot(&s, "pantry", "rug", None), nothing);
        assert_eq!(vm.click_spot(&s, "pantry", "door", None), nothing, "not there yet");
        // something not held cannot be used
        assert_eq!(vm.click_spot(&s, "pantry", "chest", Some("key")), nothing);
        // taking: into the inventory, and the spot is gone
        let took = vm.click_spot(&s, "pantry", "jar", None);
        assert_eq!((took.say.as_str(), took.took.clone(), vm.has(&s, "p", "key"), vm.value(&s, "spot.pantry.jar")), ("A jar.", Some(Amount { thing: "key".into(), n: 1 }), 1, 1));
        assert_eq!(vm.changes, [("p".to_string(), "key".to_string(), 1)]);
        assert_eq!(ids(&vm), ["chest", "rug"]);
        // using the key on the chest: its effects, and the key is used up
        let used = vm.click_spot(&s, "pantry", "chest", Some("key"));
        assert_eq!((used.say.as_str(), used.goto.clone(), used.nothing), ("It opens.", None, false));
        assert_eq!((vm.var("opened"), vm.has(&s, "p", "gem"), vm.has(&s, "p", "key")), (1, 1, 0));
        assert_eq!(vm.take_goal_news().iter().map(|n| (n.kind, n.text.clone())).collect::<Vec<_>>(), [("note", "Shiny.".to_string())]);
        // clicking it now uses the click's own use; the door is there
        assert_eq!(vm.click_spot(&s, "pantry", "chest", None).say, "Empty now.");
        assert_eq!(ids(&vm), ["chest", "door", "rug"]);
        // the door leads on: the story goes there at once
        let out = vm.click_spot(&s, "pantry", "door", None);
        assert_eq!(out.goto.as_deref(), Some("out"));
        assert_eq!(s.label_at(vm.pc).map(|(l, _)| l), Some("out"));
    }

    #[test]
    fn people_found_while_exploring_can_be_talked_to() {
        let (_, s) = pantry();
        let mut vm = begun(&s);
        // Cook is in the pantry, but has nothing to say until the chest is opened
        assert!(vm.talkers_here(&s, "pantry").is_empty());
        assert_eq!(vm.talk_to(&s, "pantry", "c"), None);
        vm.vars.insert("opened".into(), 1);
        assert_eq!(vm.talkers_here(&s, "pantry"), [("c".to_string(), "chat".to_string())]);
        // a talk for another place does not count where she is not
        assert!(vm.talkers_here(&s, "study").is_empty());
        assert_eq!(vm.talk_to(&s, "pantry", "c").as_deref(), Some("chat"));
        assert!(matches!(vm.next(&s), Some((_, Cmd::Say { text, .. })) if text == "Well done."));
    }

    #[test]
    fn a_headless_run_explores_until_something_leads_on() {
        let (_, s) = pantry();
        let mut vm = begun(&s);
        vm.jump(&s, "look");
        let Some((_, Cmd::Explore(place))) = vm.next(&s) else { panic!("an explore") };
        assert_eq!((place.as_str(), vm.place.as_str()), ("pantry", "pantry"));
        // nothing leads on at first: the key is taken, tried on the chest, and then the door is open
        assert_eq!(vm.auto_explore(&s, "pantry").as_deref(), Some("out"));
        assert_eq!((vm.var("opened"), vm.has(&s, "p", "gem")), (1, 1));
        assert!(matches!(vm.next(&s), Some((_, Cmd::End(t, _))) if t == "Out"));
        // a place with nothing at all: nowhere to go, and the story goes straight on
        let mut vm = begun(&s);
        assert_eq!(vm.auto_explore(&s, "study"), None);
        // an explore with no place named explores where the story is
        let (_, s) = manor("spot pantry d | D | 0.1 0.1 0.1 0.1 | go out", "*out\nend Out\n*here\nexplore\n");
        let mut vm = begun(&s);
        vm.place = "pantry".into();
        vm.jump(&s, "here");
        assert!(matches!(vm.next(&s), Some((_, Cmd::Explore(p))) if p == "pantry"));
    }

    /// A house with cutscenes: `alarm` plays once when the heat is up, `knock`
    /// every time the knocker is on (and turns it off), `chat` has a choice.
    fn staged() -> Script {
        let (_, s) = manor(
            "var heat | Heat",
            "*alarm\ncutscene heat >= 1 | priority 1\nn: Alarm!\nset heat 5\n\
             *knock\ncutscene event.knock == 1 | every | priority 3\nn: Knock knock.\nevent knock off\nreturn\nn: Never said.\n\
             *chat\ncutscene heat >= 5 | priority 2\nn: Shall we?\nchoice\n- Yes => yes\n- No => no\n\
             *yes\nn: Yes then.\n*no\nn: No then.\ngoto away\n*away\nend Away\n",
        );
        s
    }

    /// The lines a run shows from where it is until it stops at a choice or ending (at most `n`).
    fn lines(s: &Script, vm: &mut Vm, n: usize) -> Vec<String> {
        let mut out = Vec::new();
        while out.len() < n {
            if let Some(label) = vm.due_cutscene(s) {
                vm.call_scene(s, &label);
            }
            match vm.next(s) {
                Some((_, Cmd::Say { text, .. })) => out.push(text),
                Some((_, Cmd::Choice(_))) => {
                    out.push("?".into());
                    break;
                }
                Some((_, Cmd::End(t, _))) => {
                    out.push(format!("end {}", t));
                    break;
                }
                None => break,
                _ => {}
            }
        }
        out
    }

    #[test]
    fn cutscenes_play_when_due_and_come_back() {
        let s = staged();
        assert_eq!(s.cutscenes.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), ["alarm", "knock", "chat"]);
        let mut vm = begun(&s);
        vm.jump(&s, "start");
        assert_eq!(vm.due_cutscene(&s), None);
        assert_eq!(lines(&s, &mut vm, 1), ["One."]);
        // the heat rises: the alarm plays, and the story comes back to the next line (not on into 'knock')
        vm.vars.insert("heat".into(), 1);
        assert_eq!(vm.due_cutscene(&s).as_deref(), Some("alarm"));
        assert_eq!(lines(&s, &mut vm, 1), ["Alarm!"]);
        assert!(vm.in_cutscene());
        assert_eq!(vm.calls[0], Call { label: "alarm".into(), scene: "alarm".into(), back: s.pc_of("start", 2).unwrap() });
        // it runs out and the story comes back (not on into 'knock'); its own change brings 'chat' due after that line
        assert_eq!(lines(&s, &mut vm, 1), ["Two."]);
        assert!(!vm.in_cutscene());
        assert_eq!(lines(&s, &mut vm, 3), ["Shall we?", "?"]);
        assert_eq!(vm.calls.len(), 1);
        // a choice inside a cutscene plays the option's scene as part of it, and comes back when that runs out
        vm.choose(&s, "yes");
        assert_eq!(lines(&s, &mut vm, 2), ["Yes then.", "Three."]);
        assert!(!vm.in_cutscene());
        assert_eq!((vm.value(&s, "seen.alarm"), vm.value(&s, "seen.chat")), (1, 1));
        // played once: not again, though their conditions hold
        assert_eq!(vm.due_cutscene(&s), None);
        // 'every': each time the knocker goes on, highest priority first, ending at its return
        vm.events.insert("knock".into());
        vm.vars.insert("seen.alarm".into(), 0);
        assert_eq!(vm.due_cutscene(&s).as_deref(), Some("knock"));
        assert_eq!(lines(&s, &mut vm, 3), ["Knock knock.", "Alarm!", "end Done"], "after its return, the alarm (due again) plays, then the story");
        vm.jump(&s, "start");
        assert_eq!(lines(&s, &mut vm, 1), ["One."]);
        vm.events.insert("knock".into());
        assert_eq!(lines(&s, &mut vm, 2), ["Knock knock.", "Two."]);
        assert_eq!(vm.value(&s, "seen.knock"), 2);
    }

    #[test]
    fn a_jump_leaves_a_cutscene_for_good_and_an_ended_one_waits_for_a_line() {
        let s = staged();
        let mut vm = begun(&s);
        vm.jump(&s, "start");
        lines(&s, &mut vm, 1);
        vm.call_scene(&s, "chat");
        assert_eq!(lines(&s, &mut vm, 3), ["Shall we?", "?"]);
        vm.choose(&s, "no");
        assert_eq!(lines(&s, &mut vm, 3), ["No then.", "end Away"], "the goto left the cutscene");
        assert!(vm.calls.is_empty());
        // a cutscene whose condition still holds when it ends is not played again until a line has been shown
        // (the checks call this one an error; the run copes all the same)
        let (doc, _) = Doc::parse("var heat | Heat | 1\n*start\nbg pantry\nn: One.\nend X\n*hot\ncutscene heat >= 1 | every\nset heat 1\n");
        assert!(problems(&doc).iter().any(|p| p.scene == "hot" && p.level == "error"));
        let s = Script::compile(&doc);
        let mut vm = begun(&s);
        vm.jump(&s, "start");
        assert_eq!(vm.due_cutscene(&s).as_deref(), Some("hot"));
        vm.call_scene(&s, "hot");
        assert!(matches!(vm.next(&s), Some((_, Cmd::Bg(_)))), "it ran out and came back");
        assert_eq!(vm.due_cutscene(&s), None);
        assert!(matches!(vm.next(&s), Some((_, Cmd::Say { .. }))));
        assert_eq!(vm.due_cutscene(&s).as_deref(), Some("hot"));
        // no such scene
        assert!(!vm.call_scene(&s, "nowhere"));
        // a return outside a cutscene does nothing
        let (_, s) = manor("", "*r\nreturn\nn: After.\n");
        let mut vm = begun(&s);
        vm.jump(&s, "r");
        assert!(matches!(vm.next(&s), Some((_, Cmd::Say { text, .. })) if text == "After."));
    }

    /// A small story with one of everything `Script::settable` can name.
    const SETTABLE: &str = "clock 08:00 | 1\ncharacter q | Quince\ncharacter p | Pip\nplayer p\nitem key | Key\nvar trust | Trust\n\
        goal q fetch | Fetch | done q.key >= 1\nquest find | Find the key | by 10:00\nobjective find get_key | Get the key\non quest find done | add trust 5 | event found\n\
        recipe disguise | A disguise | needs key 1 | makes key 1\nmap Town\nmap_place yard | The yard | 0.5 0.5 | scene start\n\
        spot yard key | The key | 0.1 0.1 0.2 0.2 | take key 1\n\
        *start\nevent alarm on\nn: Hello.\nend The End | Done.\n*seen_it\ncutscene trust >= 9\nn: A cutscene.\nreturn\n";

    fn settable_story() -> Script {
        let (doc, errors) = Doc::parse(SETTABLE);
        assert!(errors.is_empty(), "{:#?}", errors);
        Script::compile(&doc)
    }

    #[test]
    fn settable_names_only_what_the_story_has() {
        let s = settable_story();
        let own = |t: &str| t.to_string();
        let good = [
            ("trust", Settable::Var(own("trust"))),
            ("event.alarm", Settable::Event(own("alarm"))),
            ("alarm", Settable::Event(own("alarm"))),
            // (an event only a quest's outcome turns on counts too)
            ("event.found", Settable::Event(own("found"))),
            ("goal.q.fetch", Settable::Goal { who: own("q"), id: own("fetch") }),
            ("q.key", Settable::Has { who: own("q"), thing: own("key") }),
            ("quest.find", Settable::Quest(own("find"))),
            ("quest.find.get_key", Settable::Objective { quest: own("find"), id: own("get_key") }),
            ("visited.yard", Settable::Visited(own("yard"))),
            ("crafted.disguise", Settable::Crafted(own("disguise"))),
            ("seen.seen_it", Settable::Seen(own("seen_it"))),
            ("spot.yard.key", Settable::Spot { place: own("yard"), id: own("key") }),
        ];
        for (id, want) in good {
            assert_eq!(s.settable(id), Ok(want), "{}", id);
        }
        let bad = ["trsut", "event.alram", "goal.q.fecth", "q.kye", "quest.fnd", "quest.find.nosuch", "quest.q.nosuch", "visited.hall", "crafted.dsguise", "seen.start", "spot.yard.door", "spot.yard"];
        for id in bad {
            let e = s.settable(id).unwrap_err();
            assert_eq!(e, format!("the story has no property, event, goal, quest, objective, place, recipe, cutscene or hotspot called '{}'", id));
        }
    }

    #[test]
    fn apply_set_moves_quests_on_with_what_follows() {
        let s = settable_story();
        let mut vm = Vm::new(&s);
        vm.apply_set(&s, &Settable::Quest("find".into()), 1);
        assert_eq!((vm.quest_status("find"), vm.quest_due.get("find").copied()), (1, Some(10 * 60)));
        vm.apply_set(&s, &Settable::Quest("find".into()), 0);
        assert_eq!((vm.quest_status("find"), vm.quest_due.get("find")), (0, None));
        vm.apply_set(&s, &Settable::Quest("find".into()), 2);
        assert_eq!((vm.quest_status("find"), vm.var("trust"), vm.events.contains("found")), (2, 5, true));
        let mut vm = Vm::new(&s);
        vm.apply_set(&s, &Settable::Quest("find".into()), -1);
        assert_eq!((vm.quest_status("find"), vm.var("trust")), (-1, 0));
        // an objective, and the counts and hotspots
        let mut vm = Vm::new(&s);
        vm.apply_set(&s, &Settable::Objective { quest: "find".into(), id: "get_key".into() }, 1);
        assert!(vm.objective_met("find", "get_key"));
        vm.apply_set(&s, &Settable::Visited("yard".into()), 2);
        vm.apply_set(&s, &Settable::Crafted("disguise".into()), 3);
        vm.apply_set(&s, &Settable::Seen("seen_it".into()), 1);
        vm.apply_set(&s, &Settable::Spot { place: "yard".into(), id: "key".into() }, 1);
        let read = |n: &str| vm.value(&s, n);
        assert_eq!((read("visited.yard"), read("crafted.disguise"), read("seen.seen_it"), read("spot.yard.key")), (2, 3, 1, 1));
        assert!(vm.spots_here(&s, "yard").is_empty());
        // ... and what a starting state always could set
        vm.apply_set(&s, &Settable::Var("trust".into()), 4);
        vm.apply_set(&s, &Settable::Event("alarm".into()), 1);
        vm.apply_set(&s, &Settable::Goal { who: "q".into(), id: "fetch".into() }, -3);
        vm.apply_set(&s, &Settable::Has { who: "q".into(), thing: "key".into() }, 2);
        assert_eq!((vm.var("trust"), vm.events.contains("alarm"), vm.goal_status(&s, "q", "fetch"), vm.has(&s, "q", "key")), (4, true, -1, 2));
        vm.apply_set(&s, &Settable::Event("alarm".into()), 0);
        assert!(!vm.events.contains("alarm"));
        // an objective ticked for a quest already over stays ticked (a starting state sets the
        // quest first); one the quest does not have is not made up
        for end in [2, -1] {
            let mut vm = Vm::new(&s);
            vm.apply_set(&s, &Settable::Quest("find".into()), end);
            vm.apply_set(&s, &Settable::Objective { quest: "find".into(), id: "get_key".into() }, 1);
            vm.apply_set(&s, &Settable::Objective { quest: "find".into(), id: "nosuch".into() }, 1);
            assert_eq!((vm.quest_status("find"), vm.objective_met("find", "get_key"), vm.var("quest.find.nosuch")), (end, true, 0));
        }
    }

    fn warnings(src: &str) -> Vec<String> {
        let (doc, errors) = Doc::parse(src);
        assert!(errors.is_empty(), "{:#?}", errors);
        problems(&doc).into_iter().filter(|p| p.level == "warning").map(|p| p.msg).collect()
    }

    #[test]
    fn meters_past_the_fourth_are_pointed_out() {
        let four = "var a | A | 0 | meter=3\nvar b | B | 0 | meter=3\nvar c | C | 0 | meter=3\nvar d | D | 0 | meter=3\n";
        let ending = "*start\nn: Hello.\nend The End | Done.\n";
        let says = |w: &[String]| w.iter().filter(|m| m.contains("meters are shown")).cloned().collect::<Vec<_>>();
        assert!(says(&warnings(&format!("{}{}", four, ending))).is_empty());
        let six = format!("{}var e | E | 0 | meter=3\nvar f | F | 0\nvar g | G | 0 | meter=2\n{}", four, ending);
        assert_eq!(says(&warnings(&six)), ["only the first four meters are shown on screen (e, g are not)"]);
    }

    #[test]
    fn exploring_a_3d_place_is_pointed_out() {
        let story = |render: &str| {
            format!(
                "{}spot study key | The key | 0.1 0.1 0.2 0.2 | go done\nspot ballroom vase | A vase | 0.1 0.1 0.2 0.2 | go done\n*start\nbg study\nexplore\n*done\nn: Hello.\nend The End | Done.\n",
                render
            )
        };
        let says = |w: Vec<String>| w.into_iter().filter(|m| m.contains("is 3D")).collect::<Vec<_>>();
        assert!(says(warnings(&story(""))).is_empty());
        assert_eq!(says(warnings(&story("render study 3d\n"))), ["place study is 3D, but exploring it shows its painting"]);
        // (a place with hotspots that no explore names is still told of, once)
        assert_eq!(says(warnings(&story("render 3d\n"))), ["place study is 3D, but exploring it shows its painting", "place ballroom is 3D, but exploring it shows its painting"]);
    }

    #[test]
    fn staging_over_a_3d_place_is_pointed_out() {
        let story = |render: &str| format!("character q | Quince | #c8b4ff | {}\n{}*start\nbg study\nshow q neutral left\ncamera 0.5 0.5 2 | 1\nshake 0.5 | 6\nwalk q right | 1\nfade black | 1\nn: Hello.\nend The End | Done.\n", crate::art::SPRITES[0], render);
        let says = |w: Vec<String>| w.into_iter().filter(|m| m.contains("no effect")).collect::<Vec<_>>();
        assert!(says(warnings(&story(""))).is_empty());
        assert_eq!(says(warnings(&story("render study 3d\n"))), ["camera/shake/walk have no effect in the 3D place study"; 3]);
    }

    #[test]
    fn every_line_keyword_example_is_understood() {
        let before = "character q | Quince\ngoal q fetch | Fetch\nquest find | Find\nspot yard key | Key | 0.1 0.1 0.1 0.1\n*start\n";
        for (keyword, example) in LINE_KEYWORDS {
            assert!(*keyword == "<who>:" || example.starts_with(keyword), "{} / {}", keyword, example);
            // (an option goes under a choice)
            let lead = if example.starts_with("- ") { "choice\n" } else { "" };
            let (doc, errors) = Doc::parse(&format!("{}{}{}\n", before, lead, example));
            assert!(errors.is_empty(), "{}: {:#?}", example, errors);
            let p = problems(&doc);
            assert!(!p.iter().any(|p| p.msg.contains("could not be understood")), "{}: {:#?}", example, p);
        }
        // every pattern SPECIAL_VARS lists is a name special_var takes
        for (pattern, _) in SPECIAL_VARS {
            let name = pattern.replace("<who>", "q").replace("<thing>", "key").replace(['<', '>'], "");
            assert!(special_var(&name).is_some(), "{}", pattern);
        }
    }
}
