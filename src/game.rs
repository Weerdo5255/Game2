//! Presentation layer: title screen, dialogue box, choices, HUD, save/load,
//! history, settings.

use crate::art;
use crate::audio::Audio;
use crate::gfx::*;
use crate::script::{fnv, parse_color, Cmd, Script, Settable, Vm, NARRATOR};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// Where saves went before each story had its own: still read if it is there.
pub const LEGACY_SAVE: &str = "below_stairs.sav";
const COLS: usize = 64;
const LINES: usize = 4;
const FADE_HALF: f32 = 0.3;
const NARRATION: u32 = rgb(214, 222, 255);
/// How many lines the history keeps.
const BACKLOG: usize = 200;
/// How many of them a save keeps, so that the history outlives a load.
const SAVED_HISTORY: usize = 50;
/// How many lines back Backspace (the quick menu's Back) can go.
const ROLLBACK: usize = 50;
/// The speaker id a choice taken is kept under in the history.
const CHOSE: &str = ">";
/// Save slots: file stem and the name shown. The game writes "auto" by itself.
const SAVE_SLOTS: [(&str, &str); 5] = [("auto", "Auto"), ("quick", "Quick"), ("slot1", "Slot 1"), ("slot2", "Slot 2"), ("slot3", "Slot 3")];
/// The file (in the save folder) of lines already read, for skipping.
const READ_FILE: &str = "read.txt";

/// One frame of player input, independent of the windowing backend.
#[derive(Default, Clone)]
pub struct Input {
    pub advance: bool,
    pub up: bool,
    pub down: bool,
    /// Left and right change a value on the settings screen.
    pub left: bool,
    pub right: bool,
    pub skip: bool,
    /// Turn skipping on or off without holding a key.
    pub skip_toggle: bool,
    /// Turn auto-advance on or off.
    pub auto_toggle: bool,
    /// Quick save and load.
    pub save: bool,
    pub load: bool,
    /// Open the save or load screen.
    pub save_menu: bool,
    pub load_menu: bool,
    pub settings: bool,
    pub fullscreen: bool,
    pub mute: bool,
    /// Show or hide who has what.
    pub ledger: bool,
    /// Open the history of what was said.
    pub history: bool,
    /// Mouse wheel: positive is up (back through the history).
    pub scroll: i32,
    /// The text box and HUD are hidden while this is set (the presenter decides: held or toggled).
    pub hide: bool,
    /// Open (or close) the cheat console.
    pub console: bool,
    /// What was typed this frame, for the console (letters, digits, spaces and the like).
    pub text: String,
    /// Enter: run what is typed in the console.
    pub submit: bool,
    /// Backspace: rub out the last letter typed in the console.
    pub erase: bool,
    /// Open the Stats screen, and the Journal.
    pub stats: bool,
    pub journal: bool,
    /// Open the page of the decisions made this run (at an ending, and from the journal).
    pub decisions: bool,
    /// Page Up and Page Down, Home and End: a page, or to the top or bottom, on a long page.
    /// (Page Up also sets `scroll`, and Page Down `down`, for the screens that only step.)
    pub page_up: bool,
    pub page_down: bool,
    pub home: bool,
    pub end: bool,
    /// Open the crafting screen; open the map (in a story that has one, where the
    /// same key otherwise turns the sound off and on).
    pub craft: bool,
    pub map: bool,
    /// Answers to "are you sure?".
    pub yes: bool,
    pub no: bool,
    pub back: bool,
    /// Esc held down (held for a second, it skips the rest of a cutscene).
    pub back_held: bool,
    /// Tab pressed: in a place being explored, the next hotspot.
    pub tab: bool,
    /// Shift+Tab: in a place being explored, the hotspot before.
    pub tab_back: bool,
    /// The right mouse button pressed: hides the text box until the next one (see
    /// `Game::update`); in a place being explored, puts away the item in hand.
    pub right_click: bool,
    /// Open (or close) the page of controls (F1, or ?).
    pub help: bool,
    /// Back one line (Backspace, or the quick menu's Back): the story as it was then.
    pub back_line: bool,
    /// Delete (or X): on the save and load screen, delete the save in the slot picked.
    pub delete: bool,
    pub click: bool,
    pub mouse: (i32, i32),
    pub mouse_moved: bool,
}

/// Text speeds the player can choose, in characters per second.
const SPEEDS: [(&str, f32); 4] = [("Slow", 24.0), ("Normal", 48.0), ("Fast", 96.0), ("Instant", f32::INFINITY)];

/// The player's own preferences, kept between runs in a small key=value file.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// An index into SPEEDS.
    pub speed: usize,
    pub auto: bool,
    /// Seconds a finished page waits before auto-advance moves on (plus a little per character).
    pub auto_delay: f32,
    /// Volumes, 0 to 10.
    pub music: u32,
    pub voice: u32,
    pub muted: bool,
    pub fullscreen: bool,
    /// Skipping goes through lines not read yet as well.
    pub skip_all: bool,
    /// How solid the text box is, 0 (not there) to 10.
    pub box_alpha: u32,
    /// The page of controls has been shown (it is shown by itself at the first New Game).
    pub seen_help: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { speed: 1, auto: false, auto_delay: 1.5, music: 10, voice: 10, muted: false, fullscreen: false, skip_all: false, box_alpha: 9, seen_help: false }
    }
}

impl Settings {
    pub fn cps(&self) -> f32 {
        SPEEDS[self.speed.min(SPEEDS.len() - 1)].1
    }

    /// Read settings; anything missing or not understood keeps its default.
    pub fn from_text(text: &str) -> Settings {
        let mut s = Settings::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            let on = v == "on" || v == "true" || v == "1";
            match k {
                "speed" => s.speed = SPEEDS.iter().position(|(n, _)| n.eq_ignore_ascii_case(v)).unwrap_or(s.speed),
                "auto" => s.auto = on,
                "auto_delay" => s.auto_delay = v.parse::<f32>().ok().filter(|d| d.is_finite()).map_or(s.auto_delay, |d| d.clamp(0.5, 5.0)),
                "music" => s.music = v.parse::<u32>().map_or(s.music, |n| n.min(10)),
                "voice" => s.voice = v.parse::<u32>().map_or(s.voice, |n| n.min(10)),
                "muted" => s.muted = on,
                "fullscreen" => s.fullscreen = on,
                "skip" => s.skip_all = v == "all",
                "box_alpha" => s.box_alpha = v.parse::<u32>().map_or(s.box_alpha, |n| n.min(10)),
                "seen_help" => s.seen_help = on,
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        let on = |b: bool| if b { "on" } else { "off" };
        format!(
            "speed={}\nauto={}\nauto_delay={}\nmusic={}\nvoice={}\nmuted={}\nfullscreen={}\nskip={}\nbox_alpha={}\nseen_help={}\n",
            SPEEDS[self.speed.min(SPEEDS.len() - 1)].0.to_lowercase(),
            on(self.auto),
            self.auto_delay,
            self.music,
            self.voice,
            on(self.muted),
            on(self.fullscreen),
            if self.skip_all { "all" } else { "read" },
            self.box_alpha,
            on(self.seen_help)
        )
    }
}

/// The file (in the save folder) of what every playthrough of the story has added up to.
const STATS_FILE: &str = "stats.txt";

/// What a playthrough added up to, or (with `runs` counted) all of them together.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Stats {
    /// Seconds spent playing (not on the title screen).
    pub secs: f64,
    pub lines: u64,
    pub words: u64,
    pub choices: u64,
    /// Scenes a line or a choice was shown in, by name.
    pub scenes: BTreeSet<String>,
    /// Endings reached, by title (for one run, the one it came to).
    pub endings: BTreeSet<String>,
    /// Characters' goals that came to an end, hidden ones too.
    pub goals_done: u64,
    pub goals_failed: u64,
    /// News of goals and rumours that went into the player's journal.
    pub journal: u64,
    /// The player's own quests that came to an end.
    pub quests_done: u64,
    pub quests_failed: u64,
    /// Things the player made (each time a recipe was made).
    pub crafted: u64,
    /// Places arrived at by the map, and cutscenes played, by name.
    pub places: BTreeSet<String>,
    pub cutscenes: BTreeSet<String>,
    /// Cheat codes and console commands used.
    pub cheats: u64,
    /// One run: whether it was cheated at all.
    pub cheated: bool,
    /// Saves the player made (not the game's own auto-saves), and loads.
    pub saves: u64,
    pub loads: u64,
    /// All runs: how many were begun, and how many of those were cheated.
    pub runs: u64,
    pub cheated_runs: u64,
}

impl Stats {
    /// As `key=value` lines, each key after `prefix` (a save file keeps a run's under "stat.").
    pub fn to_text(&self, prefix: &str) -> String {
        let mut s = format!("{}time={:.1}\n", prefix, self.secs);
        let counts = [
            ("lines", self.lines),
            ("words", self.words),
            ("choices", self.choices),
            ("goals_done", self.goals_done),
            ("goals_failed", self.goals_failed),
            ("journal", self.journal),
            ("quests_done", self.quests_done),
            ("quests_failed", self.quests_failed),
            ("crafted", self.crafted),
            ("cheats", self.cheats),
            ("cheated", self.cheated as u64),
            ("saves", self.saves),
            ("loads", self.loads),
            ("runs", self.runs),
            ("cheated_runs", self.cheated_runs),
        ];
        for (k, v) in counts.iter().filter(|(_, v)| *v > 0) {
            s += &format!("{}{}={}\n", prefix, k, v);
        }
        for scene in &self.scenes {
            s += &format!("{}scene={}\n", prefix, scene);
        }
        for ending in &self.endings {
            s += &format!("{}ending={}\n", prefix, ending);
        }
        for place in &self.places {
            s += &format!("{}place={}\n", prefix, place);
        }
        for cutscene in &self.cutscenes {
            s += &format!("{}cutscene={}\n", prefix, cutscene);
        }
        s
    }

    /// Read what `to_text` wrote; other keys (the rest of a save) are passed over.
    pub fn from_pairs(pairs: &[(&str, &str)], prefix: &str) -> Stats {
        let mut st = Stats::default();
        for (k, v) in pairs {
            let Some(k) = k.strip_prefix(prefix) else { continue };
            let n = v.trim().parse::<u64>().unwrap_or(0);
            match k {
                "time" => st.secs = v.trim().parse::<f64>().ok().filter(|t| t.is_finite() && *t >= 0.0).unwrap_or(0.0),
                "lines" => st.lines = n,
                "words" => st.words = n,
                "choices" => st.choices = n,
                "goals_done" => st.goals_done = n,
                "goals_failed" => st.goals_failed = n,
                "journal" => st.journal = n,
                "quests_done" => st.quests_done = n,
                "quests_failed" => st.quests_failed = n,
                "crafted" => st.crafted = n,
                "place" => {
                    st.places.insert(v.to_string());
                }
                "cutscene" => {
                    st.cutscenes.insert(v.to_string());
                }
                "cheats" => st.cheats = n,
                "cheated" => st.cheated = n != 0,
                "saves" => st.saves = n,
                "loads" => st.loads = n,
                "runs" => st.runs = n,
                "cheated_runs" => st.cheated_runs = n,
                "scene" => {
                    st.scenes.insert(v.to_string());
                }
                "ending" => {
                    st.endings.insert(v.to_string());
                }
                _ => {}
            }
        }
        st
    }
}

/// Time played, said briefly: "45s", "12m 05s", "3h 05m".
fn played(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    match s {
        0..=59 => format!("{}s", s),
        60..=3599 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {:02}m", s / 3600, s / 60 % 60),
    }
}

/// What the console's help says (each line fits the console panel).
const CONSOLE_HELP: [&str; 7] = [
    "help | set <id> <n> | add <id> <n> | give <who> <thing> <n>",
    "time <HH:MM> | goto <scene> | travel <place> | cutscene <scene>",
    "quest <id> start|done|fail | meet <quest> <objective>",
    "craft <recipe> | finish (or done) <who> <goal> | fail <who> <goal>",
    "goals (the journal, hidden goals too) | reveal (all in the ledger)",
    "set and add take a property, event, quest, visited.<place> ...",
    "... or one of the story's cheat codes.",
];
/// How many of the console's replies stay on screen above the line being typed.
const CONSOLE_KEPT: usize = 8;
/// How many lines of the journal fit on its page.
const JOURNAL_ROWS: usize = 20;

/// The rows of the settings screen.
const SETTING_ROWS: [&str; 10] = ["Text speed", "Auto-advance", "Auto delay", "Music volume", "Voice volume", "Sound", "Fullscreen", "Skip", "Text box", "Back"];

/// A starting state for a test run (the editor's "play from here with..."):
/// property values, events, the time of day, who has what, how the
/// player's quests stand, where they have been, and the place they are in.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Preset {
    pub vars: Vec<(String, i32)>,
    pub events: Vec<(String, bool)>,
    pub clock: Option<i32>,
    pub holdings: Vec<(String, String, i32)>,
    /// Goals already ended: (who, goal, 1 succeeded or -1 failed).
    pub goals: Vec<(String, String, i32)>,
    /// The rest of what `--set` can name (quests and their objectives, places
    /// visited, things made, cutscenes seen, hotspots used), in the order given.
    pub others: Vec<(Settable, i32)>,
    /// The place the run is in from the start (`--place`).
    pub place: Option<String>,
}

/// What sort of thing an entry of the decision log records: a choice, or
/// one of the player's lesser decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DecisionKind {
    Choice,
    /// A place gone to on the map (at a travel block, or roaming).
    Travel,
    /// Something made at the workbench, or by putting two items together.
    Made,
    QuestTaken,
    QuestDone,
    QuestFailed,
    /// Someone talked to while exploring a place.
    Talk,
    /// A cheat code or a console command.
    Cheat,
}

impl DecisionKind {
    const ALL: [DecisionKind; 8] = [DecisionKind::Choice, DecisionKind::Travel, DecisionKind::Made, DecisionKind::QuestTaken, DecisionKind::QuestDone, DecisionKind::QuestFailed, DecisionKind::Talk, DecisionKind::Cheat];

    /// Its name in a save file and in a headless run's log.
    fn tag(self) -> &'static str {
        match self {
            DecisionKind::Choice => "choice",
            DecisionKind::Travel => "travel",
            DecisionKind::Made => "made",
            DecisionKind::QuestTaken => "quest_taken",
            DecisionKind::QuestDone => "quest_done",
            DecisionKind::QuestFailed => "quest_failed",
            DecisionKind::Talk => "talk",
            DecisionKind::Cheat => "cheat",
        }
    }

    fn from_tag(tag: &str) -> Option<DecisionKind> {
        DecisionKind::ALL.into_iter().find(|k| k.tag() == tag)
    }

    /// How the page names it, before what it was ("Went to: The study").
    fn words(self) -> &'static str {
        match self {
            DecisionKind::Choice => "Chose",
            DecisionKind::Travel => "Went to",
            DecisionKind::Made => "Made",
            DecisionKind::QuestTaken => "Took up the quest",
            DecisionKind::QuestDone => "Completed the quest",
            DecisionKind::QuestFailed => "Failed the quest",
            DecisionKind::Talk => "Talked to",
            DecisionKind::Cheat => "Cheat",
        }
    }
}

/// One decision the player made, kept in order for the log shown at the end.
#[derive(Clone, Debug, PartialEq)]
struct Decision {
    kind: DecisionKind,
    /// The chapter card last shown ("" before any) and the scene it was made in.
    /// (Only words: a scene an edited story no longer has is still shown as it was.)
    chapter: String,
    scene: String,
    /// The story's clock then, in a story that keeps one.
    clock: Option<i32>,
    /// For a choice: who said the last line before it (a speaker id) and what was said.
    who: String,
    asked: String,
    /// What was picked, gone to, made, taken up, talked to or typed.
    text: String,
    /// For a choice: the options not picked.
    others: Vec<String>,
}

/// A field of a save line, with the bar that parts the fields (and the backslash) escaped.
fn save_field(text: &str) -> String {
    text.replace('\\', "\\\\").replace('|', "\\/").replace('\n', " ")
}

/// A field of a save line, read back.
fn read_field(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('/') => out.push('|'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

impl Decision {
    /// As a save file keeps it (after "decision="): its fields parted by bars.
    fn save_text(&self) -> String {
        let clock = self.clock.map_or(String::new(), |c| c.to_string());
        let mut fields = vec![self.kind.tag().to_string(), save_field(&self.chapter), save_field(&self.scene), clock, save_field(&self.who), save_field(&self.asked), save_field(&self.text)];
        fields.extend(self.others.iter().map(|o| save_field(o)));
        fields.join("|")
    }

    /// Read back from a save; none for a line that is not one (from a newer game, or damaged).
    fn from_save_text(text: &str) -> Option<Decision> {
        let parts: Vec<String> = text.split('|').map(read_field).collect();
        let [kind, chapter, scene, clock, who, asked, said] = parts.get(..7)? else { return None };
        Some(Decision {
            kind: DecisionKind::from_tag(kind)?,
            chapter: chapter.clone(),
            scene: scene.clone(),
            clock: clock.parse().ok(),
            who: who.clone(),
            asked: asked.clone(),
            text: said.clone(),
            others: parts[7..].to_vec(),
        })
    }
}

/// A line of the decisions page: where it starts, a chapter's name or not, its words and colour, a
/// speaker's name in their colour before the words, a band behind it (the
/// option picked), and the time it was, at the right.
struct DecisionRow {
    x: i32,
    /// The name of a chapter, over its decisions.
    head: bool,
    name: Option<(String, u32)>,
    text: String,
    col: u32,
    band: bool,
    stamp: String,
}

/// A screen over the game that has the keys while it is open.
enum Menu {
    Settings { sel: usize },
    /// The save or load screen, with what each slot holds.
    Slots { sel: usize, saving: bool, info: Vec<Option<SlotInfo>> },
    /// This run's numbers beside every run's, and the endings found.
    Stats,
    /// What the player knows of their own quests (tab 0) and of the characters'
    /// goals (tab 1), scrolled this many lines down.
    Journal { scroll: usize, tab: usize },
    /// The recipes the player knows, this one picked, and what came of the last try.
    Craft { sel: usize, said: Option<(String, bool)> },
    /// The map opened to roam (M), this place picked: it can be closed again.
    Map { sel: usize },
    /// The decisions made this run, scrolled this many lines down; opened from
    /// the journal (on this tab), it goes back there when it closes.
    Decisions { scroll: usize, journal: Option<usize> },
    /// The keys and buttons there are, for this story (F1).
    Help,
}

/// What a save slot holds, as its row on the save and load screen says it:
/// where it is (the chapter, else the scene), the day and time and how long
/// ago, and the start of the last line said.
#[derive(Clone, Debug, PartialEq)]
struct SlotInfo {
    head: String,
    line: String,
}

/// What a "yes" to the question being asked goes on to do.
#[derive(Clone, Debug, PartialEq)]
enum ConfirmAction {
    /// Back to the title, leaving what was played since the last save.
    ToTitle,
    /// Save into this slot over the save that is there.
    Overwrite(&'static str),
    /// Delete the save in this slot.
    Delete(&'static str),
    /// Load this save, leaving what was played since the last one.
    Load(PathBuf),
}

/// "Are you sure?": the question, a line under it, what yes does, and
/// whether Yes (rather than No) is the button lit for Enter.
#[derive(Clone, Debug)]
struct Confirm {
    text: String,
    detail: String,
    yes: ConfirmAction,
    on_yes: bool,
}

impl Confirm {
    fn new(text: impl Into<String>, detail: impl Into<String>, yes: ConfirmAction) -> Confirm {
        Confirm { text: text.into(), detail: detail.into(), yes, on_yes: true }
    }
}

/// Where the question is drawn: (x, y, w, h) of its panel.
const CONFIRM_BOX: (i32, i32, i32, i32) = (W / 2 - 420, H / 2 - 95, 840, 190);
/// Its Yes and No buttons.
const CONFIRM_YES: (i32, i32, i32, i32) = (W / 2 - 190, H / 2 + 22, 170, 44);
const CONFIRM_NO: (i32, i32, i32, i32) = (W / 2 + 20, H / 2 + 22, 170, 44);

/// Which of the question's buttons the mouse is over: Some(true) for Yes.
fn confirm_hit(x: i32, y: i32) -> Option<bool> {
    if in_box((x, y), CONFIRM_YES) {
        Some(true)
    } else if in_box((x, y), CONFIRM_NO) {
        Some(false)
    } else {
        None
    }
}

/// The question over everything else: its words, and Yes and No, the one Enter takes lit.
fn render_confirm(c: &mut Canvas, cf: &Confirm) {
    c.fade(120);
    let (x, y, w, h) = CONFIRM_BOX;
    c.panel(x, y, w, h);
    c.text_c(W / 2, y + 22, &fit_text(&cf.text, 32), GOLD, 3);
    c.text_c(W / 2, y + 64, &fit_text(&cf.detail, 50), WHITE, 2);
    for (yes, (bx, by, bw, bh)) in [(true, CONFIRM_YES), (false, CONFIRM_NO)] {
        let lit = cf.on_yes == yes;
        c.rect_blend(bx, by, bw, bh, rgba(70, 92, 200, if lit { 200 } else { 70 }));
        c.frame(bx, by, bw, bh, if lit { GOLD } else { rgb(104, 122, 204) });
        c.text_c(bx + bw / 2, by + 14, if yes { "Yes" } else { "No" }, if lit { GOLD } else { WHITE }, 2);
    }
    c.text_c(W / 2, y + h - 26, "Y / N   Left / Right   Enter / click", rgb(150, 160, 220), 2);
}

/// What a save file holds, read but not yet put in place.
struct Loaded {
    pc: usize,
    vm: Vm,
    bg: String,
    music: String,
    slots: [Option<Slot>; 3],
    dismissed: HashSet<String>,
    /// Said once the game is back: how the save was fitted to an edited story.
    note: Option<String>,
    /// The run's numbers, rumours heard, and what the console revealed.
    stats: Stats,
    rumours: Vec<(String, String, String)>,
    reveal_goals: bool,
    reveal: bool,
    /// How the picture was left: the camera (across, down, zoom), the bars, the veil and its colour.
    stage: Option<([f32; 3], f32, f32, u32)>,
    /// The decisions made so far, and the chapter it was in.
    decisions: Vec<Decision>,
    chapter: String,
    /// The line standing as the question for the next choice, and who said it.
    question: (String, String),
    /// The last of the history, oldest first: (speaker id, text).
    backlog: Vec<(String, String)>,
}

struct Slot {
    who: String,
    expr: String,
    appear: f32,
    /// Here because their schedule has them here, not because the scene showed them.
    auto: bool,
}

enum Mode {
    Title { sel: usize },
    /// Waiting for a fade to finish before running more script.
    Run,
    Card { title: String, sub: String, t: f32 },
    Say { who: String, pages: Vec<Vec<String>>, page: usize, shown: f32 },
    Choice { opts: Vec<(Vec<String>, String)>, sel: usize },
    /// A `travel` block: the player picks a place on the map (an index into
    /// `Vm::map_places`), as they would a choice.
    Map { sel: usize },
    Ending { title: String, lines: Vec<String>, t: f32 },
    /// The player looks round a place, clicking its hotspots and the people in it.
    Explore { place: String },
    /// A pause in the story (a `wait`, or a `fade` taking its time), this many seconds more.
    Wait { left: f32 },
}

pub struct Game {
    script: Script,
    vm: Vm,
    mode: Mode,
    bg: String,
    slots: [Option<Slot>; 3],
    fade: Option<(f32, Option<String>)>,
    time: f32,
    skip_timer: f32,
    toasts: Vec<(String, u32, f32)>,
    note: Option<(String, f32)>,
    sprites: HashMap<(String, String), Canvas>,
    /// Cached static painting of the current background: (name, canvas, animated).
    bg_cache: Option<(String, Canvas, bool)>,
    /// Directory of enhanced art that overrides the procedural paintings.
    art_dir: Option<PathBuf>,
    /// The story file, for the places it paints for itself (`paintings` beside it).
    pub story_file: Option<PathBuf>,
    pub audio: Audio,
    cur_pc: usize,
    pub quit: bool,
    /// Set by a 3D presenter: where the place is a 3D world, `render` leaves
    /// out the painting and the portraits and fills with this colour
    /// instead, so that only what lies over the world is drawn.
    pub overlay: Option<u32>,
    /// How many lines of dialogue have been begun since the game started.
    pub lines_begun: usize,
    /// The "who has what" panel is open.
    ledger: bool,
    /// The map's backdrop as last drawn (parchment or the faded painting), by image name.
    map_cache: Option<(String, Canvas)>,
    /// People the scene sent off although their schedule has them here.
    dismissed: std::collections::HashSet<String>,
    /// People who are here by their schedule but have no room on stage.
    unseated: std::collections::HashSet<String>,
    /// The place the cast was last brought into line with the schedules for.
    presence_place: String,
    /// A record of scheduled comings and goings ("09:30 q arrives in study").
    pub moves: Vec<String>,
    /// A record of what changed hands ("m key +1").
    pub exchanges: Vec<String>,
    /// A record of what came of characters' goals ("09:30 q find_key done").
    pub goal_log: Vec<String>,
    pub settings: Settings,
    /// Where the settings are kept; none for a headless run, which keeps nothing.
    settings_file: Option<PathBuf>,
    /// This story's save folder; none means saving is off.
    save_dir: Option<PathBuf>,
    /// A save from before saves were kept per story, offered if nothing newer is.
    legacy_save: Option<PathBuf>,
    /// The save "Continue" loads: the newest one there is.
    newest: Option<PathBuf>,
    /// Fingerprint of the story as compiled, written into saves.
    fingerprint: u64,
    /// Something has happened since the last save (or auto-save).
    pub dirty: bool,
    /// "Are you sure?" is being asked (going back to the title, saving over a
    /// save, deleting one, loading one): it has the keys until it is answered.
    confirm: Option<Confirm>,
    menu: Option<Menu>,
    /// What was said and chosen, oldest first: (speaker id, text).
    backlog: VecDeque<(String, String)>,
    /// How many entries have ever been put in the history (the oldest drop off its
    /// front once it is full): the number of the next entry, counted from the first.
    remembered: usize,
    /// The story as it stood at each of the last lines and choices shown, newest
    /// last, as a save; how many entries the history had taken by then (counted as
    /// `remembered` is), and the command shown: what Backspace goes back to.
    rollback: VecDeque<(String, usize, usize)>,
    /// Whether points to go back to are kept: a headless run never goes back, and a story
    /// that loops would otherwise write its whole (growing) save at every line.
    pub keep_rollback: bool,
    /// Going back a line is putting an earlier point in place (nothing is saved meanwhile).
    restoring: bool,
    /// Where the mouse was last, for what a screen lights under it.
    mouse: (i32, i32),
    /// The history is open, at this entry counted back from the newest.
    history: Option<usize>,
    /// The text box and HUD are hidden for a look at the picture.
    hide_ui: bool,
    /// Hidden by a right click, until the next one (or a click, or Enter).
    hidden: bool,
    /// Lines read before (by speaker and words), so skipping can stop at new ones.
    read: HashSet<u64>,
    read_changed: bool,
    /// The line on screen had been read before it was shown.
    say_read: bool,
    /// "Skip stopped" has been said for the line on screen.
    skip_noted: bool,
    /// Skipping by toggle rather than a held key.
    skip_on: bool,
    /// How long the page on screen has been fully shown, for auto-advance.
    auto_t: f32,
    /// A starting state applied to every fresh run.
    preset: Option<Preset>,
    /// The cheat console is open, with this typed so far.
    console: Option<String>,
    /// What the console said back, oldest first (the last few are shown).
    console_said: Vec<String>,
    /// This playthrough's numbers (kept in its saves), and every playthrough's (kept in the save folder).
    pub stats: Stats,
    pub lifetime: Stats,
    /// Rumours heard of the characters' goals, in order: (who, goal, what was heard).
    /// A cheat code's note has no who or goal.
    rumours: Vec<(String, String, String)>,
    /// The console's "goals": the journal shows hidden goals too, for this run.
    reveal_goals: bool,
    /// The console's "reveal": the ledger shows hidden things and properties, for this run.
    reveal: bool,
    /// This session has already counted the run being played as a cheated one.
    cheat_counted: bool,
    /// What camera, letterbox, shake, fade and walk blocks are doing to the picture, and cutscene skipping.
    staging: Staging,
    /// The item in hand and what is lit while a place is explored.
    exploring: Exploring,
    /// Every decision the player has made this run, in order (kept in its saves).
    decisions: Vec<Decision>,
    /// The title of the chapter card last shown this run, which the decisions are grouped under.
    chapter: String,
    /// The line said last since the last chapter card, choice, journey or click that moved the
    /// story on, and who said it: what a choice made now answers (kept in saves, so a choice
    /// is logged the same way whether or not a save was loaded before it).
    question: (String, String),
}

impl Game {
    /// Open or close the "who has what" panel.
    pub fn show_ledger(&mut self, open: bool) {
        self.ledger = open && self.ledger_has_rows();
    }

    /// The ledger has something to list: things, or (revealed) properties.
    fn ledger_has_rows(&self) -> bool {
        !self.script.things.is_empty() || (self.reveal && !self.script.vars.is_empty())
    }
}

/// What a 3D presenter shows at this moment of the story.
#[cfg_attr(not(feature = "world3d"), allow(dead_code))]
pub struct WorldView {
    pub place: String,
    /// Left, centre, right: who stands there, their expression, how far
    /// they have faded in (0..1) and whether someone else is speaking.
    pub cast: [Option<(String, String, f32, bool)>; 3],
}

// ------------------------------------------------- staging: what cutscene blocks do to the picture

/// How long Esc must be held to skip the rest of a cutscene, in seconds.
const SKIP_HOLD: f32 = 1.0;
/// How tall each letterbox bar is when it is all the way in.
const BAR_H: i32 = 72;
/// How long the bars take to slide in or out.
const BARS_SECS: f32 = 0.5;
/// How long the camera takes to come back to the whole picture once a cutscene is over.
const CAMERA_BACK_SECS: f32 = 0.8;
/// The camera on the whole picture: its point (0..1 across and down) and zoom.
const WHOLE: [f32; 3] = [0.5, 0.5, 1.0];

/// How long a finished line in a cutscene stays before it moves on by itself.
fn read_time(chars: usize) -> f32 {
    1.2 + chars as f32 * 0.045
}

/// A number going smoothly from one value to another over some seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ease {
    from: f32,
    to: f32,
    t: f32,
    secs: f32,
}

impl Ease {
    /// Standing still at a value.
    fn at(v: f32) -> Ease {
        Ease { from: v, to: v, t: 0.0, secs: 0.0 }
    }

    fn now(&self) -> f32 {
        if self.secs <= 0.0 || self.t >= self.secs {
            return self.to;
        }
        // (starts and stops gently, as a hand on a camera would)
        let k = self.t / self.secs;
        self.from + (self.to - self.from) * k * k * (3.0 - 2.0 * k)
    }

    /// Head for `to` from wherever it is now; no time at all is a cut.
    fn go(&mut self, to: f32, secs: f32) {
        *self = Ease { from: self.now(), to, t: 0.0, secs: secs.max(0.0) };
    }

    fn done(&self) -> bool {
        self.secs <= 0.0 || self.t >= self.secs
    }
}

/// The picture as the presentation blocks have left it.
struct Staging {
    /// The camera's point across, down, and its zoom (1 = the whole frame).
    camera: [Ease; 3],
    /// The letterbox bars: 0 out, 1 all the way in.
    bars: Ease,
    /// A shake: seconds left, of how many, and how far (pixels).
    shake: (f32, f32, f32),
    /// A veil over the picture (fades): how much it covers (0..1), and its colour.
    veil: Ease,
    veil_col: u32,
    /// People crossing the stage: how far (pixels) they are drawn from where they now stand.
    walks: HashMap<String, Ease>,
    /// A cutscene was playing when last looked, to notice one ending.
    in_cutscene: bool,
    /// How long Esc has been held in a cutscene.
    hold: f32,
    /// Skipping a cutscene: how many cutscenes deep the skip began.
    skip_depth: Option<usize>,
    /// How long the finished line in a cutscene has been read.
    read: f32,
}

impl Default for Staging {
    fn default() -> Staging {
        Staging {
            camera: WHOLE.map(Ease::at),
            bars: Ease::at(0.0),
            shake: (0.0, 0.0, 0.0),
            veil: Ease::at(0.0),
            veil_col: BLACK,
            walks: HashMap::new(),
            in_cutscene: false,
            hold: 0.0,
            skip_depth: None,
            read: 0.0,
        }
    }
}

impl Staging {
    /// Everything that was on its way gets there at once (a skipped cutscene).
    fn settle(&mut self) {
        for e in self.camera.iter_mut().chain([&mut self.bars, &mut self.veil]) {
            *e = Ease::at(e.to);
        }
        self.walks.clear();
        self.shake = (0.0, 0.0, 0.0);
    }
}

/// Crop the picture to the camera's view (its top left corner, in pixels, and
/// its zoom) and scale that up to fill the frame again.
fn look_at(c: &mut Canvas, left: f32, top: f32, zoom: f32) {
    if zoom <= 1.0001 {
        return;
    }
    let src = c.px.clone();
    let (w, h) = (c.w, c.h);
    let at = |x: i32, y: i32| src[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    for dy in 0..h {
        let sy = top + (dy as f32 + 0.5) / zoom - 0.5;
        let (y0, fy) = (sy.floor() as i32, ((sy - sy.floor()) * 256.0) as u32);
        for dx in 0..w {
            let sx = left + (dx as f32 + 0.5) / zoom - 0.5;
            let (x0, fx) = (sx.floor() as i32, ((sx - sx.floor()) * 256.0) as u32);
            // (blended between the four nearest pixels, so a slow pan does not shimmer)
            let upper = mix(at(x0, y0), at(x0 + 1, y0), fx);
            let lower = mix(at(x0, y0 + 1), at(x0 + 1, y0 + 1), fx);
            c.px[(dy * w + dx) as usize] = mix(upper, lower, fy);
        }
    }
}

/// Move everything drawn by (dx, dy) pixels, the edges stretched to fill (a shake).
fn shift(c: &mut Canvas, dx: i32, dy: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    let src = c.px.clone();
    let (w, h) = (c.w, c.h);
    for y in 0..h {
        let sy = (y - dy).clamp(0, h - 1);
        for x in 0..w {
            c.px[(y * w + x) as usize] = src[(sy * w + (x - dx).clamp(0, w - 1)) as usize];
        }
    }
}

// ------------------------------------------------- exploring a place

/// The inventory strip along the bottom: its top and height, and each item's box.
const STRIP_Y: i32 = H - 64;
/// How tall the panel of a short message is; at the foot of a page, slimmer, to fit
/// between what the page lists and its hint line.
const NOTE_H: i32 = 40;
const PAGE_NOTE_H: i32 = 28;
const STRIP_H: i32 = 56;
const ITEM_W: i32 = 168;
/// How many items the strip has room for.
const ITEMS_FIT: usize = 6;

/// Where an item of the inventory is drawn: x, y, width, height.
fn item_rect(k: usize) -> [i32; 4] {
    [40 + k as i32 * (ITEM_W + 8), STRIP_Y + 8, ITEM_W, STRIP_H - 16]
}

/// How many items a page of the strip shows, of this many held: all of them
/// if they fit, else one fewer, the last box turning the page.
fn strip_page_size(items: usize) -> usize {
    if items <= ITEMS_FIT {
        ITEMS_FIT
    } else {
        ITEMS_FIT - 1
    }
}

/// Something in a place being explored that can be clicked.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    /// A hotspot, by id.
    Spot(String),
    /// Someone to talk to, by character id.
    Talker(String),
    /// An item of the player's, in the strip.
    Item(String),
    /// The last box of a strip with more items than fit: the next page of them.
    More,
}

/// What exploring a place keeps from one frame to the next.
#[derive(Default)]
struct Exploring {
    /// The item in hand, to use on the next thing clicked.
    held: Option<String>,
    /// What is lit: under the mouse, or picked with Tab.
    focus: Option<Target>,
    /// The mouse lit it (the label follows the pointer), and where the pointer is.
    by_mouse: bool,
    mouse: (i32, i32),
    /// What the last click said, and for how many seconds more.
    said: Option<(String, f32)>,
    /// The page of the inventory strip shown, when there are more items than fit.
    page: usize,
    /// The story's state (Vm::state_key) when it was last asked whether anything
    /// here can lead on, so that it is asked again only once something changed.
    checked: Option<u64>,
}

/// Corner marks around a box: faint for every hotspot, bold for the one lit.
fn corners(c: &mut Canvas, r: [i32; 4], col: u32, thick: i32) {
    let [x, y, w, h] = r;
    let len = (w.min(h) / 3).clamp(6, 22);
    for (cx, cy, right, down) in [(x, y, true, true), (x + w, y, false, true), (x, y + h, true, false), (x + w, y + h, false, false)] {
        let hx = if right { cx } else { cx - len };
        let vy = if down { cy } else { cy - len };
        c.rect_blend(hx, if down { cy } else { cy - thick }, len, thick, col);
        c.rect_blend(if right { cx } else { cx - thick }, vy, thick, len, col);
    }
}

fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > cols {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Text cut to at most `cols` characters, with a "~" where it was cut.
fn fit_text(text: &str, cols: usize) -> String {
    if text.chars().count() <= cols {
        return text.to_string();
    }
    text.chars().take(cols.saturating_sub(1)).collect::<String>() + "~"
}

/// Vertical layout of the choice menu: (top of box, [(y, height) per option]).
fn choice_layout(opts: &[(Vec<String>, String)]) -> (i32, i32, Vec<(i32, i32)>) {
    let total: i32 = opts.iter().map(|o| o.0.len() as i32 * 24 + 22).sum::<i32>() + 24;
    let top = (H - total) / 2;
    let mut y = top + 14;
    let rows = opts
        .iter()
        .map(|o| {
            let h = o.0.len() as i32 * 24 + 22;
            y += h;
            (y - h, h)
        })
        .collect();
    (top, total, rows)
}

const TITLE_ITEMS: [&str; 6] = ["New Game", "Continue", "Load", "Stats", "Settings", "Quit"];

fn title_item_y(i: usize) -> i32 {
    330 + i as i32 * 34
}

/// Rows of a centred menu panel: (top of panel, height, y of each row).
fn menu_layout(rows: usize) -> (i32, i32, Vec<i32>) {
    let h = 96 + rows as i32 * 34;
    let top = (H - h) / 2;
    (top, h, (0..rows).map(|i| top + 70 + i as i32 * 34).collect())
}

/// Which row of a menu the mouse is over.
fn menu_hit(inp: &Input, rows: usize) -> Option<usize> {
    let (_, _, ys) = menu_layout(rows);
    ys.iter().position(|y| inp.mouse.1 >= y - 8 && inp.mouse.1 < y + 26 && (inp.mouse.0 - W / 2).abs() < 400)
}

/// A panel like `Canvas::panel`, as solid as the settings' "Text box" says (0..10; 9 is the panel's own).
fn text_box(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, solid: u32) {
    let alpha = (solid.min(10) * 226 / 9).min(255);
    for yy in 0..h {
        let col = lerp(rgb(30, 42, 104), rgb(8, 10, 36), yy as f32 / h.max(1) as f32);
        c.rect_blend(x, y + yy, w, 1, with_alpha(col, alpha));
    }
    // (the frame fades with it, but stays a little to show where the box is)
    let frame = |col: u32| with_alpha(col, alpha.max(60));
    for i in 0..2 {
        c.rect_blend(x + i, y + i, w - 2 * i, 1, frame(rgb(232, 236, 255)));
        c.rect_blend(x + i, y + h - 1 - i, w - 2 * i, 1, frame(rgb(232, 236, 255)));
        c.rect_blend(x + i, y + i, 1, h - 2 * i, frame(rgb(232, 236, 255)));
        c.rect_blend(x + w - 1 - i, y + i, 1, h - 2 * i, frame(rgb(232, 236, 255)));
    }
}

/// A button of the quick menu along the bottom of the text box.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Quick {
    Back,
    History,
    Skip,
    Auto,
    Save,
    Load,
    Settings,
    Journal,
    Map,
    Craft,
    Help,
}

/// The quick menu's row: its top and height.
const QUICK_Y: i32 = 605;
const QUICK_H: i32 = 19;

/// What a story must have for a row of `CONTROLS` to be listed (see `Game::needs_met`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Needs {
    Always,
    /// The story has a map (M opens it), or has none (M is the sound).
    Map,
    NoMap,
    Recipes,
    /// Attributes, items or information (I shows who has what).
    Things,
    /// Quests of the player's own, or characters with goals.
    Journal,
    Cutscenes,
    /// A place to explore.
    Explore,
}

/// One row of the page of controls (F1): the keys in the 2D window, those in a
/// 3D place where they differ ("" keys: only there), what they do, and what
/// the story must have for the row to be listed.
pub struct Control {
    pub keys: &'static str,
    pub keys_3d: Option<&'static str>,
    pub action: &'static str,
    pub when: Needs,
}

const fn control(keys: &'static str, keys_3d: Option<&'static str>, action: &'static str, when: Needs) -> Control {
    Control { keys, keys_3d, action, when }
}

/// Every key and button the player has, for the page of controls (and the README).
pub const CONTROLS: &[Control] = &[
    control("Enter, Space, Z, click", None, "go on; take the choice lit", Needs::Always),
    control("Up / Down / mouse", None, "light a choice or a row", Needs::Always),
    control("Ctrl (held)", None, "skip lines read before", Needs::Always),
    control("K", None, "skip on and off", Needs::Always),
    control("A / F2", Some("F2 (A over a painting)"), "auto-advance on and off", Needs::Always),
    control("Backspace", None, "back one line, as it was then", Needs::Always),
    control("H / wheel up / Page Up", None, "history (PgUp/PgDn, Home/End)", Needs::Always),
    control("Tab held / right click", None, "hide the text box", Needs::Always),
    control("F5 / F9", None, "quick save / quick load", Needs::Always),
    control("Shift+F5 / Shift+F9", None, "save / load screen (Del: delete)", Needs::Always),
    control("O", None, "settings", Needs::Always),
    control("J", None, "journal: quests and goals", Needs::Journal),
    control("L", None, "your decisions so far", Needs::Always),
    control("I", None, "who has what", Needs::Things),
    control("C", None, "crafting", Needs::Recipes),
    control("M", None, "the map", Needs::Map),
    control("M", None, "sound on and off", Needs::NoMap),
    control("T", None, "stats", Needs::Always),
    control("` / F8", None, "console: cheats and commands", Needs::Always),
    control("Esc (held)", None, "skip the rest of a cutscene", Needs::Cutscenes),
    control("Tab, Shift+Tab, arrows", None, "exploring: next, last, nearest", Needs::Explore),
    control("I / right click / Esc", None, "exploring: take an item, put away", Needs::Explore),
    control("", Some("WASD, QE, right drag"), "walk, turn, look round (Shift: run)", Needs::Always),
    control("Esc", None, "back; the title (asked first)", Needs::Always),
    control("F1 / ?", None, "these controls", Needs::Always),
    control("F11 / F12", None, "fullscreen / screenshot", Needs::Always),
];

/// Where a setting's value is drawn (its middle), between its < and >.
const SETTING_VALUE_X: i32 = W / 2 + 400 - 200;

/// The < (dir -1) or > (dir 1) beside a setting's value.
fn setting_arrow(row: usize, dir: i32) -> (i32, i32, i32, i32) {
    let y = menu_layout(SETTING_ROWS.len()).2[row];
    (if dir < 0 { W / 2 + 400 - 366 } else { W / 2 + 400 - 66 }, y - 5, 32, 28)
}

/// Which setting's < or > the mouse is over: the row, and -1 or 1.
fn setting_arrow_hit(mouse: (i32, i32)) -> Option<(usize, i32)> {
    (0..SETTING_ROWS.len() - 1).flat_map(|row| [(row, -1), (row, 1)]).find(|(row, dir)| in_box(mouse, setting_arrow(*row, *dir)))
}

/// How tall each slot's row of the save and load screen is (two lines).
const SLOT_ROW: i32 = 58;

/// The save and load screen: (top of panel, height, (y, height) of each slot's row, then Back's).
fn slots_layout() -> (i32, i32, Vec<(i32, i32)>) {
    let n = SAVE_SLOTS.len() as i32;
    let h = 96 + n * SLOT_ROW + 34;
    let top = (H - h) / 2;
    let mut rows: Vec<(i32, i32)> = (0..n).map(|i| (top + 64 + i * SLOT_ROW, SLOT_ROW)).collect();
    rows.push((top + 66 + n * SLOT_ROW, 34));
    (top, h, rows)
}

/// Which row of the save and load screen the mouse is over (the last is Back).
fn slot_hit(mouse: (i32, i32)) -> Option<usize> {
    let (_, _, rows) = slots_layout();
    rows.iter().position(|(y, h)| mouse.1 >= y - 2 && mouse.1 < y + h - 6 && (mouse.0 - W / 2).abs() < 400)
}

/// The [x] at the right end of a slot's row, which deletes its save.
fn slot_delete_box(i: usize) -> (i32, i32, i32, i32) {
    let y = slots_layout().2[i].0;
    (W / 2 + 400 - 60, y + 4, 40, 34)
}

/// How long ago something was, said briefly.
fn ago(secs: u64) -> String {
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        _ => format!("{} days ago", secs / 86_400),
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A line as remembered for skipping: who said it and the words.
fn line_print(who: &str, text: &str) -> u64 {
    fnv(format!("{}\n{}", who, text.trim()).as_bytes())
}

/// Read a save file's keys, in order.
fn save_pairs(text: &str) -> Vec<(&str, &str)> {
    text.lines().filter_map(|l| l.split_once('=')).collect()
}

impl Game {
    pub fn new(script: Script, art_dir: Option<PathBuf>, audio: Audio) -> Game {
        let script_print = script.fingerprint();
        Game {
            vm: Vm::new(&script),
            script,
            mode: Mode::Title { sel: 0 },
            bg: String::new(),
            slots: [None, None, None],
            fade: None,
            time: 0.0,
            skip_timer: 0.0,
            toasts: Vec::new(),
            note: None,
            sprites: HashMap::new(),
            bg_cache: None,
            art_dir,
            story_file: None,
            audio,
            overlay: None,
            lines_begun: 0,
            ledger: false,
            map_cache: None,
            dismissed: Default::default(),
            unseated: Default::default(),
            presence_place: String::new(),
            moves: Vec::new(),
            exchanges: Vec::new(),
            goal_log: Vec::new(),
            cur_pc: 0,
            quit: false,
            fingerprint: script_print,
            settings: Settings::default(),
            settings_file: None,
            save_dir: None,
            legacy_save: None,
            newest: None,
            dirty: false,
            confirm: None,
            menu: None,
            backlog: VecDeque::new(),
            remembered: 0,
            rollback: VecDeque::new(),
            keep_rollback: true,
            restoring: false,
            mouse: (0, 0),
            history: None,
            hide_ui: false,
            hidden: false,
            read: HashSet::new(),
            read_changed: false,
            say_read: false,
            skip_noted: false,
            skip_on: false,
            auto_t: 0.0,
            preset: None,
            console: None,
            console_said: Vec::new(),
            stats: Stats::default(),
            lifetime: Stats::default(),
            rumours: Vec::new(),
            reveal_goals: false,
            reveal: false,
            cheat_counted: false,
            staging: Staging::default(),
            exploring: Exploring::default(),
            decisions: Vec::new(),
            chapter: String::new(),
            question: Default::default(),
        }
    }

    /// Keep settings in this file: read them now, write them when they change.
    pub fn set_settings_file(&mut self, path: PathBuf) {
        self.settings = std::fs::read_to_string(&path).map(|t| Settings::from_text(&t)).unwrap_or_default();
        self.settings_file = Some(path);
        self.apply_settings();
    }

    /// Put the settings into effect where something other than the game reads them.
    fn apply_settings(&mut self) {
        self.audio.set_levels(self.settings.music as f32 / 10.0, self.settings.voice as f32 / 10.0);
        self.audio.set_muted(self.settings.muted);
    }

    fn store_settings(&mut self) {
        self.apply_settings();
        if let Some(path) = &self.settings_file {
            let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, self.settings.to_text()));
            if let Err(e) = written {
                self.note = Some((format!("Settings not saved: {}", e), 3.0));
            }
        }
    }

    /// Keep this story's saves (and the lines already read) in `dir`; `legacy`
    /// is a save file from before, loaded by Continue while there is nothing newer.
    pub fn set_save_dir(&mut self, dir: PathBuf, legacy: Option<PathBuf>) {
        self.read = std::fs::read_to_string(dir.join(READ_FILE))
            .map(|t| t.lines().filter_map(|l| u64::from_str_radix(l.trim(), 16).ok()).collect())
            .unwrap_or_default();
        self.lifetime = std::fs::read_to_string(dir.join(STATS_FILE)).map(|t| Stats::from_pairs(&save_pairs(&t), "")).unwrap_or_default();
        self.save_dir = Some(dir);
        self.legacy_save = legacy;
        self.refresh_saves();
    }

    /// Start every fresh run from this state. Returns what could not be used
    /// (names the story does not have), which is otherwise left out.
    /// `place`: the place the run is in to begin with, a place on the story's
    /// map or one its scenes go to.
    pub fn set_preset(&mut self, sets: &[(String, i32)], time: Option<&str>, has: &[(String, String, i32)], place: Option<&str>) -> Vec<String> {
        let mut p = Preset::default();
        let mut unused = Vec::new();
        for (id, n) in sets {
            match self.script.settable(id) {
                Ok(Settable::Var(id)) => p.vars.push((id, *n)),
                Ok(Settable::Event(e)) => p.events.push((e, *n != 0)),
                // `goal.q.find_key`: a goal already ended (1 succeeded, -1 failed) or not (0)
                Ok(Settable::Goal { who, id }) => p.goals.push((who, id, n.signum())),
                // `q.key` is how conditions name what someone has
                Ok(Settable::Has { who, thing }) => p.holdings.push((who, thing, *n)),
                // a quest (0, 1 under way, 2 done, -1 failed), an objective met, a place visited, ...
                Ok(other) => p.others.push((other, *n)),
                Err(e) => unused.push(format!("--set {}: {}", id, e)),
            }
        }
        if let Some(place) = place {
            if self.known_places().contains(place) {
                p.place = Some(place.to_string());
            } else {
                unused.push(format!("--place {}: the story has no place called '{}' on its map or in its scenes", place, place));
            }
        }
        if let Some(t) = time {
            match (crate::script::parse_time(t), self.script.clock.is_some()) {
                (Some(m), true) => p.clock = Some(m),
                (None, _) => unused.push(format!("--time {}: not a time of day (HH:MM)", t)),
                (_, false) => unused.push(format!("--time {}: the story keeps no clock", t)),
            }
        }
        for (who, thing, n) in has {
            if self.script.character(who).is_none() {
                unused.push(format!("--has {}:{}: no character called '{}'", who, thing, who));
            } else if !self.script.things.iter().any(|d| d.id == *thing) {
                unused.push(format!("--has {}:{}: the story has no attribute, item or information called '{}'", who, thing, thing));
            } else {
                p.holdings.push((who.clone(), thing.clone(), *n));
            }
        }
        self.preset = Some(p).filter(|p| *p != Preset::default());
        unused
    }

    /// Put the preset state onto a fresh run.
    fn apply_preset(&mut self) {
        let Some(p) = &self.preset else { return };
        if let Some(m) = p.clock {
            // the time of day on the first day (first: a quest set going below takes its deadline from it)
            self.vm.clock = m;
        }
        // quests and their objectives, places visited, things made, cutscenes seen, hotspots used
        // (first: the news of quests set going is not told, the run simply begins with them as
        // they are; and a property given its own value keeps it, whatever a quest's end did to it)
        for (what, n) in &p.others {
            self.vm.apply_set(&self.script, what, *n);
        }
        let _ = self.vm.take_goal_news();
        for (id, n) in &p.vars {
            self.vm.apply_set(&self.script, &Settable::Var(id.clone()), *n);
        }
        for (e, on) in &p.events {
            self.vm.apply_set(&self.script, &Settable::Event(e.clone()), *on as i32);
        }
        for (who, thing, n) in &p.holdings {
            self.vm.apply_set(&self.script, &Settable::Has { who: who.clone(), thing: thing.clone() }, *n);
        }
        for (who, goal, status) in &p.goals {
            self.vm.apply_set(&self.script, &Settable::Goal { who: who.clone(), id: goal.clone() }, *status);
        }
        if let Some(place) = &p.place {
            // there from the start, with whoever is due there (a scene that names a place still goes there)
            self.vm.place = place.clone();
            self.bg = place.clone();
        }
    }

    /// Every place the story has: on its map, and where its scenes go and explore.
    fn known_places(&self) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = self.script.map.iter().flat_map(|m| m.places.iter().map(|p| p.place.clone())).collect();
        for cmd in &self.script.cmds {
            if let Cmd::Bg(name) | Cmd::Explore(name) = cmd {
                if !name.is_empty() {
                    out.insert(name.clone());
                }
            }
        }
        // the places with hotspots, and the backgrounds the game paints itself or the story
        // painted (as the editor's Play with... offers them)
        out.extend(self.script.spots.iter().map(|sp| sp.place.clone()));
        out.extend(crate::art::BACKGROUNDS.iter().map(|b| b.to_string()));
        if let Some(story) = &self.story_file {
            if let Ok(dir) = std::fs::read_dir(crate::painting::dir(story)) {
                for e in dir.flatten() {
                    let path = e.path();
                    if let (Some("json"), Some(stem)) = (path.extension().and_then(|x| x.to_str()), path.file_stem().and_then(|x| x.to_str())) {
                        if crate::painting::usable_name(stem) {
                            out.insert(stem.to_string());
                        }
                    }
                }
            }
        }
        out
    }

    /// A short message at the top of the screen (the presenter's "screenshot saved").
    pub fn notify(&mut self, msg: &str) {
        self.note = Some((msg.to_string(), 2.5));
    }

    /// Something over the game has the keys: a menu, the history, a question.
    #[cfg_attr(not(feature = "world3d"), allow(dead_code))]
    pub fn menu_open(&self) -> bool {
        self.confirm.is_some() || self.menu.is_some() || self.history.is_some() || self.console.is_some()
    }

    fn slot_path(&self, slot: &str) -> Option<PathBuf> {
        self.save_dir.as_ref().map(|d| d.join(format!("{}.sav", slot)))
    }

    /// When a save was made: its own stamp, else the file's time.
    fn saved_at(path: &Path) -> Option<u64> {
        let text = std::fs::read_to_string(path).ok()?;
        let stamp = save_pairs(&text).iter().find(|(k, _)| *k == "saved").and_then(|(_, v)| v.parse().ok());
        stamp.or_else(|| path.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()))
    }

    /// Find the newest save again (after saving, and on the way to the title).
    fn refresh_saves(&mut self) {
        let mine = SAVE_SLOTS.iter().filter_map(|(slot, _)| self.slot_path(slot)).filter_map(|p| Some((Game::saved_at(&p)?, p))).max_by_key(|(t, _)| *t).map(|(_, p)| p);
        self.newest = mine.or_else(|| self.legacy_save.clone().filter(|p| p.is_file()));
    }

    fn has_save(&self) -> bool {
        self.newest.is_some()
    }

    /// Write the lines read so far, if there are new ones.
    fn persist_read(&mut self) {
        let Some(dir) = &self.save_dir else { return };
        if !std::mem::take(&mut self.read_changed) {
            return;
        }
        let mut lines: Vec<String> = self.read.iter().map(|h| format!("{:016x}", h)).collect();
        lines.sort();
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join(READ_FILE), lines.join("\n") + "\n"));
    }

    /// Write what every playthrough has added up to (only where saves are kept:
    /// a headless run keeps no stats, as it keeps no saves).
    fn persist_stats(&self) {
        let Some(dir) = &self.save_dir else { return };
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join(STATS_FILE), self.lifetime.to_text("")));
    }

    /// The window is closing: keep what was played since the last save in the auto slot.
    pub fn on_close(&mut self) {
        if self.dirty && self.save_dir.is_some() {
            self.save_to("auto", true);
        }
        self.persist_read();
        self.persist_stats();
        // settings changed on a screen that was still open are kept too
        self.store_settings();
    }

    /// Bring the cast on stage into line with the characters' schedules:
    /// whoever is due in this place walks in (to a free spot), whoever is
    /// due elsewhere walks out. People the scene itself shows are left to it.
    fn sync_presence(&mut self) {
        if !self.script.characters.iter().any(|c| !c.schedule.is_empty() || !c.interrupts.is_empty() || !c.goals.is_empty()) {
            return;
        }
        let place = self.bg.clone();
        // on arriving somewhere, whoever is there is simply there: no announcements
        let quiet = self.presence_place != place;
        self.presence_place = place.clone();
        let stamp = crate::script::time_text(self.vm.clock);
        let here: Vec<String> = self.vm.present(&self.script, &place).into_iter().filter(|who| self.script.character(who).map_or(false, |c| !c.sprite.is_empty())).map(str::to_string).collect();
        for i in 0..3 {
            let leaving = self.slots[i].as_ref().map_or(false, |s| s.auto && !here.contains(&s.who));
            if leaving {
                let who = self.slots[i].take().unwrap().who;
                let (name, col) = self.speaker(&who);
                self.moves.push(format!("{} {} leaves {}", stamp, who, place));
                if !quiet {
                    self.toasts.push((format!("{} leaves", name), col, 3.0));
                }
            }
        }
        self.dismissed.retain(|who| here.contains(who));
        self.unseated.retain(|who| here.contains(who));
        for who in here {
            if self.dismissed.contains(&who) || self.slots.iter().flatten().any(|s| s.who == who) {
                continue;
            }
            // the sides first, the middle last; with no room they are here all the same, out of view
            let Some(free) = [0, 2, 1].into_iter().find(|i| self.slots[*i].is_none()) else {
                self.unseated.insert(who);
                continue;
            };
            // stepping into view is not arriving
            let quiet = quiet || self.unseated.remove(&who);
            self.slots[free] = Some(Slot { who: who.clone(), expr: "neutral".into(), appear: if quiet { 1.0 } else { 0.0 }, auto: true });
            let (name, col) = self.speaker(&who);
            self.moves.push(format!("{} {} {} {}", stamp, who, if quiet { "is in" } else { "arrives in" }, place));
            if !quiet {
                self.toasts.push((format!("{} arrives", name), col, 3.0));
            }
        }
    }

    fn reset_scene(&mut self) {
        self.bg.clear();
        // nowhere in particular: nobody is "here" until the story names a place again
        self.vm.place.clear();
        self.unseated.clear();
        self.dismissed.clear();
        self.presence_place.clear();
        self.slots = [None, None, None];
        self.fade = None;
        // (a new start: the whole picture, no bars, no veil, nothing in hand)
        self.staging = Staging::default();
        self.exploring = Exploring::default();
        self.toasts.clear();
        self.audio.stop_voice();
        // (going back a line keeps the track playing: put back as it was, it goes on, not over)
        if !self.restoring {
            self.audio.play_music("");
        }
    }

    pub fn new_game(&mut self) {
        self.reset_scene();
        self.start_at("start");
    }

    /// Begin a fresh run at any scene (the editor's "play from here").
    pub fn start_at(&mut self, label: &str) {
        self.reset_scene();
        self.backlog.clear();
        self.rollback.clear();
        self.skip_on = false;
        self.vm = Vm::new(&self.script);
        // a new playthrough: its own numbers, journal and cheats
        self.stats = Stats::default();
        self.lifetime.runs += 1;
        self.rumours.clear();
        self.decisions.clear();
        self.chapter.clear();
        self.question = Default::default();
        self.reveal_goals = false;
        self.reveal = false;
        self.cheat_counted = false;
        // (a ledger opened only because of reveal has nothing to show now: it closes)
        if self.ledger && !self.ledger_has_rows() {
            self.ledger = false;
        }
        self.console = None;
        self.apply_preset();
        self.vm.jump(&self.script, label);
        self.run();
        self.dirty = false;
    }

    /// Display name and name-tag colour of a speaker.
    fn speaker(&self, id: &str) -> (String, u32) {
        match self.script.character(id) {
            Some(c) if id != NARRATOR => (c.name.clone(), parse_color(&c.color).unwrap_or(WHITE)),
            _ => (String::new(), NARRATION),
        }
    }

    fn to_title(&mut self) {
        self.reset_scene();
        self.persist_read();
        self.persist_stats();
        self.refresh_saves();
        self.console = None;
        self.backlog.clear();
        self.rollback.clear();
        self.history = None;
        self.confirm = None;
        self.skip_on = false;
        self.dirty = false;
        self.mode = Mode::Title { sel: 0 };
    }

    /// Remember a line (or a choice taken) for the history.
    fn remember(&mut self, who: &str, text: String) {
        if self.backlog.len() >= BACKLOG {
            self.backlog.pop_front();
        }
        self.backlog.push_back((who.to_string(), text));
        self.remembered += 1;
    }

    /// Cut the history back to the first `n` entries it ever took (counted as
    /// `remembered` is): those dropped off its front since stay dropped.
    fn cut_history(&mut self, n: usize) {
        let first = self.remembered.saturating_sub(self.backlog.len());
        self.backlog.truncate(n.saturating_sub(first));
        self.remembered = first + self.backlog.len();
    }

    /// What the game is currently showing; used by the headless driver.
    /// Does the story show any of its places as a 3D world?
    pub fn has_world(&self) -> bool {
        !self.script.world.is_empty()
    }

    /// The place and cast to show in 3D now, if this place is a 3D world
    /// (and the story is not on its title screen or a chapter card).
    #[cfg_attr(not(feature = "world3d"), allow(dead_code))]
    pub fn world_view(&self) -> Option<WorldView> {
        // (a place being explored is shown as its painting, where the hotspots are drawn)
        if matches!(self.mode, Mode::Title { .. } | Mode::Card { .. } | Mode::Explore { .. }) || !self.script.world.contains(&self.bg) {
            return None;
        }
        let speaking = self.speaking();
        let cast = [0, 1, 2].map(|i| self.slots[i].as_ref().map(|s| (s.who.clone(), s.expr.clone(), s.appear, speaking.as_ref().map_or(false, |w| w != &s.who))));
        Some(WorldView { place: self.bg.clone(), cast })
    }

    /// Whoever of the cast on stage is speaking.
    fn speaking(&self) -> Option<String> {
        match &self.mode {
            Mode::Say { who, .. } if self.slots.iter().flatten().any(|s| &s.who == who) => Some(who.clone()),
            _ => None,
        }
    }

    /// What the story says about a character.
    #[cfg_attr(not(feature = "world3d"), allow(dead_code))]
    pub fn character(&self, who: &str) -> Option<&crate::script::CharDef> {
        self.script.character(who)
    }

    /// A character's portrait, painted (or loaded) once.
    #[cfg_attr(not(feature = "world3d"), allow(dead_code))]
    pub fn portrait(&mut self, who: &str, expr: &str) -> Option<&Canvas> {
        let def = self.script.character(who)?;
        let dir = self.art_dir.as_deref();
        Some(self.sprites.entry((who.to_string(), expr.to_string())).or_insert_with(|| art::sprite(def, expr, dir)))
    }

    pub fn kind(&self) -> &'static str {
        match self.mode {
            Mode::Title { .. } => "title",
            Mode::Run => "run",
            Mode::Card { .. } => "card",
            Mode::Say { .. } => "say",
            Mode::Choice { .. } => "choice",
            Mode::Map { .. } => "map",
            Mode::Ending { .. } => "ending",
            Mode::Explore { .. } => "explore",
            Mode::Wait { .. } => "wait",
        }
    }

    pub fn ending_title(&self) -> Option<&str> {
        match &self.mode {
            Mode::Ending { title, .. } => Some(title),
            _ => None,
        }
    }

    pub fn var(&self, name: &str) -> i32 {
        self.vm.var(name)
    }

    /// The scene of what is on screen (or was last), by its label.
    pub fn scene(&self) -> String {
        self.script.label_at(self.cur_pc).map_or(String::new(), |(label, _)| label.to_string())
    }

    /// How many options the choice on screen has (0 when there is none).
    pub fn options(&self) -> usize {
        match &self.mode {
            Mode::Choice { opts, .. } => opts.len(),
            _ => 0,
        }
    }

    /// Where the story is, for a headless run to see whether it is moving:
    /// the next command and how many lines have been shown.
    pub fn progress(&self) -> (usize, usize) {
        (self.vm.pc, self.lines_begun)
    }

    /// How the run stands, as a headless run prints it at the end: the
    /// properties the player may see (those with meters first), the player's
    /// quests, what everyone holds and the time.
    pub fn summary(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut vars: Vec<&crate::script::VarDef> = self.script.vars.iter().filter(|v| !v.hidden).collect();
        vars.sort_by_key(|v| v.meter <= 0);
        if !vars.is_empty() {
            out.push(format!("vars: {}", vars.iter().map(|v| format!("{} {}", v.id, self.var(&v.id))).collect::<Vec<_>>().join(", ")));
        }
        if !self.script.quests.is_empty() {
            let word = |n: i32| match n {
                1 => "taken",
                2 => "done",
                -1 => "failed",
                _ => "not taken",
            };
            out.push(format!("quests: {}", self.script.quests.iter().map(|q| format!("{} {}", q.id, word(self.vm.quest_status(&q.id)))).collect::<Vec<_>>().join(", ")));
        }
        let mut held = Vec::new();
        for c in &self.script.characters {
            for t in &self.script.things {
                let n = self.vm.has(&self.script, &c.id, &t.id);
                if n != 0 {
                    held.push(format!("{}.{} {}", c.id, t.id, n));
                }
            }
        }
        if !held.is_empty() {
            out.push(format!("holdings: {}", held.join(", ")));
        }
        if self.script.clock.is_some() {
            out.push(format!("clock: day {} {}", self.vm.clock.div_euclid(crate::script::DAY) + 1, crate::script::time_text(self.vm.clock)));
        }
        out
    }

    /// Choose option `i` of the current choice (clamped).
    pub fn pick(&mut self, i: usize) {
        if let Mode::Choice { opts, .. } = &self.mode {
            let at = i.min(opts.len() - 1);
            let (lines, target) = opts[at].clone();
            let others = opts.iter().enumerate().filter(|(k, _)| *k != at).map(|(_, (l, _))| l.join(" ")).collect();
            let (who, asked) = std::mem::take(&mut self.question);
            self.decide(Decision { who, asked, others, ..self.decision(DecisionKind::Choice, &lines.join(" ")) });
            self.remember(CHOSE, format!("chose: {}", lines.join(" ")));
            self.count(|s| s.choices += 1);
            self.dirty = true;
            // (inside a cutscene, the option's scene is played as part of it)
            self.vm.choose(&self.script, &target);
            self.run_on();
        }
    }

    /// Play a cutscene if one is due now (a safe point: between commands).
    fn play_due_cutscene(&mut self) {
        if let Some(label) = self.vm.due_cutscene(&self.script) {
            self.vm.call_scene(&self.script, &label);
            self.count(|s| {
                s.cutscenes.insert(label.clone());
            });
        }
    }

    /// Move the story on from where the player is done (a line read, a card
    /// passed, a choice made): a cutscene that has become due plays first.
    fn run_on(&mut self) {
        self.play_due_cutscene();
        self.run();
    }

    /// Take what the story's time did to characters' goals from the VM.
    /// Everything goes into the log; what the player may know goes into the
    /// journal and is said in a toast; hidden goals stay quiet.
    fn collect_goal_news(&mut self) {
        let stamp = crate::script::time_text(self.vm.clock);
        for n in self.vm.take_goal_news() {
            let when = if self.script.clock.is_some() { format!("{} ", stamp) } else { String::new() };
            // (a cheat code's note belongs to nobody's goal; the player's quests are nobody's either)
            if n.kind.starts_with("quest_") || n.kind == "objective" || n.kind == "crafted" {
                self.goal_log.push(format!("{}{} {}", when, n.kind, n.goal));
            } else if n.who.is_empty() {
                self.goal_log.push(format!("{}note {}", when, n.text));
            } else {
                self.goal_log.push(format!("{}{} {} {}", when, n.who, n.goal, n.kind));
            }
            // the player's quests taken up and ended go into the decision log
            let quest = match n.kind {
                "quest_taken" => Some(DecisionKind::QuestTaken),
                "quest_done" => Some(DecisionKind::QuestDone),
                "quest_failed" => Some(DecisionKind::QuestFailed),
                _ => None,
            };
            if let Some(kind) = quest {
                let title = self.script.quests.iter().find(|q| q.id == n.goal && !q.title.is_empty()).map_or(n.goal.clone(), |q| q.title.clone());
                self.decide(self.decision(kind, &title));
            }
            match n.kind {
                "done" => self.count(|s| s.goals_done += 1),
                "failed" => self.count(|s| s.goals_failed += 1),
                "quest_done" => self.count(|s| s.quests_done += 1),
                "quest_failed" => self.count(|s| s.quests_failed += 1),
                "crafted" if n.who == self.script.player => self.count(|s| s.crafted += 1),
                _ => {}
            }
            if n.kind == "note" {
                // kept even for a hidden goal: the console's "goals" shows those too
                self.rumours.push((n.who.clone(), n.goal.clone(), n.text.clone()));
            }
            let hidden = !n.who.is_empty() && n.kind != "crafted" && self.script.goal(&n.who, &n.goal).map_or(true, |g| g.hidden);
            if hidden {
                continue;
            }
            if n.kind != "crafted" {
                self.count(|s| s.journal += 1);
            }
            let name = self.script.character(&n.who).map_or(String::new(), |c| c.name.clone());
            let label = if n.text.is_empty() { n.goal.clone() } else { n.text.clone() };
            let (text, col) = match n.kind {
                "taken" => (format!("{} sets out: {}", name, label), rgb(170, 200, 255)),
                "done" => (format!("{} succeeded: {}", name, label), rgb(150, 240, 160)),
                "failed" => (format!("{} failed: {}", name, label), rgb(255, 170, 120)),
                "quest_taken" => (format!("New quest: {}", label), rgb(170, 200, 255)),
                "objective" => (format!("Done: {}", label), rgb(150, 240, 160)),
                "quest_done" => (format!("Quest complete: {}", label), rgb(150, 240, 160)),
                "quest_failed" => (format!("Quest failed: {}", label), rgb(255, 170, 120)),
                "crafted" => (format!("{} made: {}", name, label), rgb(150, 240, 160)),
                _ => (format!("Heard: {}", n.text), rgb(230, 220, 190)),
            };
            self.toasts.push((fit_text(&text, 68), col, 4.0));
        }
    }

    /// Say what changed hands (a gift, a trade, a cheat code), leaving out
    /// what the player is not to see; all of it goes into the exchanges record.
    fn tell_changes(&mut self, changes: &[(String, String, i32)]) {
        for (who, thing, by) in changes {
            self.exchanges.push(format!("{} {} {}{}", who, thing, if *by > 0 { "+" } else { "" }, by));
            let Some(def) = self.script.things.iter().find(|t| t.id == *thing).filter(|t| !t.hidden) else { continue };
            let name = self.script.character(who).map_or(who.to_string(), |c| c.name.clone());
            let label = if def.label.is_empty() { &def.id } else { &def.label };
            let text = match (def.kind == "info", *by > 0) {
                (true, true) => format!("{} learns: {}", name, label),
                (true, false) => format!("{} forgets: {}", name, label),
                (false, _) => format!("{}: {} {}{}", name, label, if *by > 0 { "+" } else { "" }, by),
            };
            self.toasts.push((text, if *by > 0 { rgb(150, 240, 160) } else { rgb(255, 190, 120) }, 3.5));
        }
    }

    /// The scene of the command at `pc` has been seen.
    fn visited(&mut self, pc: usize) {
        if let Some((label, _)) = self.script.label_at(pc) {
            let label = label.to_string();
            self.stats.scenes.insert(label.clone());
            self.lifetime.scenes.insert(label);
        }
    }

    /// Count something in this run's stats and in every run's.
    fn count(&mut self, f: impl Fn(&mut Stats)) {
        f(&mut self.stats);
        f(&mut self.lifetime);
    }

    /// Execute script commands until something needs to be shown.
    fn run(&mut self) {
        self.mode = Mode::Run;
        // bounded, so a story that only shuffles the cast in a loop cannot freeze the game
        for _ in 0..100_000 {
            let next = self.vm.next(&self.script);
            self.collect_goal_news();
            let Some((i, cmd)) = next else {
                break;
            };
            // (a cutscene being skipped goes through its lines and pauses at once)
            if self.skipped(&cmd) {
                continue;
            }
            match cmd {
                Cmd::Bg(name) => {
                    if name != self.bg {
                        self.fade = Some((0.0, Some(name)));
                        // (where a save made during the fade resumes)
                        self.cur_pc = i;
                        return;
                    }
                }
                Cmd::Show { who, expr, slot } => {
                    let same = self.slots[slot].as_ref().map_or(false, |s| s.who == who);
                    // someone here by their schedule makes room: to a free place if there is one
                    if let Some(moved) = self.slots[slot].take().filter(|s| s.auto && s.who != who) {
                        match (0..3).find(|i| *i != slot && self.slots[*i].is_none()) {
                            Some(free) => self.slots[free] = Some(moved),
                            None => {
                                self.unseated.insert(moved.who);
                            }
                        }
                    }
                    self.slots[slot] = Some(Slot { who: who.clone(), expr, appear: if same { 1.0 } else { 0.0 }, auto: false });
                    // one of each person: if their schedule had already brought them in elsewhere, they step over
                    for other in 0..3 {
                        if other != slot && self.slots[other].as_ref().map_or(false, |s| s.who == who) {
                            self.slots[other] = None;
                        }
                    }
                    self.dismissed.remove(&who);
                }
                Cmd::Hide(which) => {
                    // someone the scene sends off stays off, whatever their schedule says, until the place changes
                    for i in (0..3).filter(|i| which.map_or(true, |w| w == *i)) {
                        if let Some(gone) = self.slots[i].take() {
                            self.dismissed.insert(gone.who);
                        }
                    }
                }
                Cmd::Music(track) => self.audio.play_music(&track),
                Cmd::Say { who, text } => {
                    self.sync_presence();
                    self.cur_pc = i;
                    self.lines_begun += 1;
                    let words = text.split_whitespace().count() as u64;
                    self.count(|s| {
                        s.lines += 1;
                        s.words += words;
                    });
                    self.visited(i);
                    self.audio.say(&who, &text);
                    // whether it was read before is decided now, before it counts as read
                    let print = line_print(&who, &text);
                    self.say_read = !self.read.insert(print);
                    self.read_changed |= !self.say_read;
                    self.skip_noted = false;
                    self.auto_t = 0.0;
                    self.dirty = true;
                    let said = self.remembered;
                    self.remember(&who, text.clone());
                    self.question = (who.clone(), text.clone());
                    let lines = wrap(&text, COLS);
                    let pages = lines.chunks(LINES).map(|c| c.to_vec()).collect();
                    self.mode = Mode::Say { who, pages, page: 0, shown: 0.0 };
                    self.remember_point(said);
                    return;
                }
                Cmd::Choice(opts) => {
                    // with every option closed by its condition there is nothing to choose: the story goes straight on
                    if !opts.iter().any(|o| o.cond.as_ref().map_or(true, |c| self.vm.test(&self.script, c))) {
                        continue;
                    }
                    self.sync_presence();
                    self.cur_pc = i;
                    self.visited(i);
                    let opts = opts
                        .iter()
                        .filter(|o| o.cond.as_ref().map_or(true, |c| self.vm.test(&self.script, c)))
                        .map(|o| (wrap(&o.text, 54), o.target.clone()))
                        .collect();
                    self.mode = Mode::Choice { opts, sel: 0 };
                    // skipping never runs past a choice, and a choice is a good place to come back to
                    self.skip_on = false;
                    self.save_to("auto", true);
                    self.remember_point(self.remembered);
                    return;
                }
                Cmd::Add(var, n) => {
                    // announce the consequence, unless the property is a hidden one
                    let Some(def) = self.script.var_def(&var).filter(|d| !d.hidden && !d.label.is_empty()) else { continue };
                    let col = if (n > 0) == def.good { rgb(150, 240, 160) } else { rgb(255, 130, 120) };
                    self.toasts.push((format!("{} {}{}", def.label, if n > 0 { "+" } else { "" }, n), col, 3.0));
                }
                cmd @ (Cmd::Give { .. } | Cmd::Copy { .. } | Cmd::Grant { .. } | Cmd::Trade { .. }) => {
                    // say what changed hands, leaving out what the player is not to see
                    let changes = std::mem::take(&mut self.vm.changes);
                    if !self.vm.done {
                        // (a refused trade in things kept from the player is kept from them too)
                        let open = |g: &Game, t: &str| g.script.things.iter().any(|d| d.id == t && !d.hidden);
                        if let Cmd::Trade { a, b, thing, thing2, .. } = &cmd {
                            if !(open(self, thing) && open(self, thing2)) {
                                continue;
                            }
                            let names = [a, b].map(|w| self.script.character(w).map_or(w.clone(), |c| c.name.clone()));
                            self.toasts.push((format!("{} and {}: no trade", names[0], names[1]), rgb(200, 200, 215), 3.0));
                        }
                    }
                    self.tell_changes(&changes);
                }
                Cmd::Travel => {
                    // with nowhere open there is nothing to pick: the story goes straight on
                    let Some(first) = self.vm.map_places(&self.script).iter().position(|p| p.open) else { continue };
                    self.sync_presence();
                    self.cur_pc = i;
                    self.visited(i);
                    self.mode = Mode::Map { sel: first };
                    // as at a choice: skipping stops, and it is a good place to come back to
                    self.skip_on = false;
                    self.save_to("auto", true);
                    return;
                }
                Cmd::Explore(place) => {
                    if self.begin_explore(i, place) {
                        return;
                    }
                }
                cmd @ (Cmd::Camera { .. } | Cmd::Shake { .. } | Cmd::Letterbox(_) | Cmd::Walk { .. }) => self.stage(cmd),
                // a pause, and a fade that takes its time, hold the story until they are over
                Cmd::Wait(secs) => {
                    self.cur_pc = i;
                    self.mode = Mode::Wait { left: secs };
                    return;
                }
                Cmd::Fade { to, secs } => {
                    if self.veil(&to, secs) {
                        self.cur_pc = i;
                        self.mode = Mode::Wait { left: secs };
                        return;
                    }
                }
                Cmd::Card(title, sub) => {
                    self.reset_scene();
                    self.cur_pc = i;
                    // (the decisions from here on are this chapter's, and nothing said before it is asked in it)
                    self.chapter = title.clone();
                    self.question = Default::default();
                    self.mode = Mode::Card { title, sub, t: 0.0 };
                    // a new chapter: saved, so that it can be played from again
                    self.save_to("auto", true);
                    return;
                }
                Cmd::End(title, text) => {
                    self.toasts.clear();
                    // (so that the ending's scene can be named)
                    self.cur_pc = i;
                    // this run came to this ending; every run has now found it
                    self.stats.endings = BTreeSet::from([title.clone()]);
                    self.lifetime.endings.insert(title.clone());
                    self.persist_stats();
                    self.mode = Mode::Ending { title, lines: wrap(&text, COLS), t: 0.0 };
                    return;
                }
                _ => {}
            }
        }
        self.to_title();
    }

    /// The game as a save file, if it is at a point that can be saved:
    /// a line, a choice or a chapter card.
    fn save_text(&self) -> Option<String> {
        // (also mid-fade into a new place: the save resumes at that change of place, which is
        // safe to do twice, so closing the window then does not lose what was just read)
        let fading = matches!(self.mode, Mode::Run) && self.fade.is_some() && matches!(self.script.cmds.get(self.cur_pc), Some(Cmd::Bg(_)));
        // (a place being explored resumes at its Explore block, which shows it again)
        if !matches!(self.mode, Mode::Say { .. } | Mode::Choice { .. } | Mode::Map { .. } | Mode::Card { .. } | Mode::Explore { .. }) && !fading {
            return None;
        }
        let mut s = format!("story={}\nhash={:016x}\nsaved={}\n", self.script.title, self.fingerprint, now_secs());
        // where it is by scene, too, so that a save outlives edits to the story
        if let Some((label, offset)) = self.script.label_at(self.cur_pc) {
            s += &format!("label={}\noffset={}\n", label, offset);
        }
        if let Some(print) = self.script.cmd_print(self.cur_pc) {
            s += &format!("cmd={:016x}\n", print);
        }
        s += &format!("pc={}\nbg={}\nmusic={}\n", self.cur_pc, self.bg, self.audio.current_music());
        // how the presentation blocks left the picture (where each was heading: a save does not
        // catch a pan or a fade halfway), since the blocks that did it are not run again
        let st = &self.staging;
        let [cx, cy, zoom] = st.camera.each_ref().map(|e| e.to);
        s += &format!("stage={}|{}|{}|{}|{}|{:06x}\n", cx, cy, zoom, st.bars.to, st.veil.to, st.veil_col);
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(sl) = slot {
                s += &format!("slot{}={},{}{}\n", i, sl.who, sl.expr, if sl.auto { ",auto" } else { "" });
            }
        }
        let mut vars: Vec<_> = self.vm.vars.iter().collect();
        vars.sort();
        for (k, v) in vars {
            s += &format!("var.{}={}\n", k, v);
        }
        s += &format!("clock={}\n", self.vm.clock);
        for e in &self.vm.events {
            s += &format!("event={}\n", e);
        }
        for who in &self.dismissed {
            s += &format!("dismissed={}\n", who);
        }
        for ((who, thing), n) in &self.vm.holdings {
            s += &format!("has.{}.{}={}\n", who, thing, n);
        }
        // how far everyone has got with what they set out to do
        if self.vm.goals_begun {
            s += "goals_begun=1\n";
        }
        for c in &self.script.characters {
            for g in &c.goals {
                s += &format!("goal.{}.{}={}\n", c.id, g.id, self.vm.goal_state(&self.script, &c.id, &g.id).save_text());
            }
        }
        // (how the player's quests stand is among the properties: only their deadlines are kept apart)
        for (quest, due) in &self.vm.quest_due {
            s += &format!("quest_due.{}={}\n", quest, due);
        }
        // the cutscenes being played, and where each goes back to (by scene, to outlive edits)
        for call in &self.vm.calls {
            if let Some((label, offset)) = self.script.label_at(call.back).or(Some(("", call.back))) {
                s += &format!("call={}|{}|{}|{}\n", call.label, call.scene, label, offset);
            }
        }
        // the cutscenes that have just ended, not due again until a line of the story has been shown
        for label in &self.vm.quiet {
            s += &format!("quiet={}\n", label);
        }
        // what was heard of them, and what the console showed for this run
        for (who, goal, text) in &self.rumours {
            s += &format!("rumour={}|{}|{}\n", who, goal, text.replace('\n', " "));
        }
        if self.reveal_goals {
            s += "reveal_goals=1\n";
        }
        if self.reveal {
            s += "reveal=1\n";
        }
        // the decisions made so far, for the log at the end, and the chapter they are in
        if !self.chapter.is_empty() {
            s += &format!("chapter={}\n", self.chapter.replace('\n', " "));
        }
        for d in &self.decisions {
            s += &format!("decision={}\n", d.save_text());
        }
        // (and the line a choice made now would answer)
        if !self.question.1.is_empty() {
            s += &format!("asked={}|{}\n", self.question.0.replace(['|', '\n'], " "), self.question.1.replace('\n', " "));
        }
        // the last line said (for the slot's row), and the end of the history, which a load brings back
        if let Some((who, text)) = self.backlog.iter().rev().find(|(w, _)| w != CHOSE) {
            let name = self.speaker(who).0;
            let line = if name.is_empty() { text.clone() } else { format!("{}: {}", name, text) };
            s += &format!("line={}\n", fit_text(&line.replace('\n', " "), 80));
        }
        for (who, text) in self.backlog.iter().skip(self.backlog.len().saturating_sub(SAVED_HISTORY)) {
            s += &format!("said={}|{}\n", save_field(who), save_field(text));
        }
        // this run's numbers, cheated or not, go where it goes
        s += &self.stats.to_text("stat.");
        Some(s)
    }

    /// Save into a slot ("auto", "quick", "slot1"...). `quiet` says nothing
    /// unless it fails (auto-saves).
    fn save_to(&mut self, slot: &str, quiet: bool) {
        // (going back a line saves nothing: the auto save stays where the player had got to)
        if self.restoring {
            return;
        }
        let Some(path) = self.slot_path(slot) else {
            if !quiet {
                self.note = Some(("Saving is off".into(), 2.5));
            }
            return;
        };
        if self.save_text().is_none() {
            if !quiet {
                self.note = Some(("Cannot save here".into(), 2.0));
            }
            return;
        }
        // (the player's own saves are counted, in the save itself too; the game's auto-saves are not)
        if !quiet {
            self.count(|s| s.saves += 1);
        }
        let text = self.save_text().unwrap_or_default();
        let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, text));
        match written {
            Ok(()) => {
                self.dirty = false;
                self.newest = Some(path);
                self.persist_read();
                self.persist_stats();
                if !quiet {
                    let name = SAVE_SLOTS.iter().find(|(s, _)| *s == slot).map_or(slot, |(_, n)| n);
                    self.note = Some((format!("Saved ({})", name), 2.5));
                }
            }
            Err(e) => self.note = Some((format!("Save failed: {}", e), 3.0)),
        }
    }

    /// Where in this story a save resumes, and what to say about it: the
    /// very command if the story is unchanged, else the same line in the
    /// same scene, else as far into that scene as before.
    fn resume_point(&self, keys: &[(&str, &str)]) -> Result<(usize, Option<String>), String> {
        let get = |name: &str| keys.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
        if let Some(story) = get("story").filter(|s| *s != self.script.title) {
            return Err(format!("That save is from another story ({})", if story.is_empty() { "untitled" } else { story }));
        }
        let pc = get("pc").and_then(|v| v.parse::<usize>().ok());
        let same = get("hash").and_then(|h| u64::from_str_radix(h, 16).ok()) == Some(self.fingerprint);
        let label = get("label");
        match (pc, label) {
            (Some(pc), _) if same && pc < self.script.cmds.len() => Ok((pc, None)),
            (_, Some(label)) => {
                let Some(range) = self.script.scene_range(label) else {
                    return Err(format!("The story has changed: scene '{}' is gone", label));
                };
                let offset = get("offset").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                let wanted = get("cmd").and_then(|h| u64::from_str_radix(h, 16).ok());
                // the same line, nearest to where it was
                let found = range.clone().filter(|i| wanted.is_some() && self.script.cmd_print(*i) == wanted).min_by_key(|i| i.abs_diff(range.start + offset));
                // failing that, as far into the scene, but at a line, choice, map, place to explore or card:
                // never on a command (a change, a gift) whose effect the save already holds, which would apply it twice
                let pc = found.or_else(|| {
                    let at = self.script.pc_of(label, offset)?;
                    (at..range.end).find(|i| matches!(self.script.cmds[*i], Cmd::Say { .. } | Cmd::Choice(_) | Cmd::Travel | Cmd::Explore(_) | Cmd::Card(..)))
                }).unwrap_or(range.start);
                if pc >= self.script.cmds.len() {
                    return Err(format!("The story has changed: scene '{}' is empty now", label));
                }
                Ok((pc, Some(format!("Story changed since this save: resuming in '{}'", label))))
            }
            // a save from before saves knew their scene
            (Some(pc), None) if pc < self.script.cmds.len() => Ok((pc, None)),
            _ => Err("Save file is damaged".into()),
        }
    }

    fn read_save(&self, text: &str) -> Result<Loaded, String> {
        let keys = save_pairs(text);
        let (pc, note) = self.resume_point(&keys)?;
        let stats = Stats::from_pairs(&keys, "stat.");
        let mut l = Loaded { pc, vm: Vm::new(&self.script), bg: String::new(), music: String::new(), slots: [None, None, None], dismissed: HashSet::new(), note, stats, rumours: Vec::new(), reveal_goals: false, reveal: false, stage: None, decisions: Vec::new(), chapter: String::new(), question: Default::default(), backlog: Vec::new() };
        let vm = &mut l.vm;
        for (k, v) in keys {
            if k.starts_with("stat.") {
                // (read above)
            } else if k == "rumour" {
                let mut parts = v.splitn(3, '|');
                if let (Some(who), Some(goal), Some(text)) = (parts.next(), parts.next(), parts.next()) {
                    l.rumours.push((who.to_string(), goal.to_string(), text.to_string()));
                }
            } else if k == "decision" {
                // (one from a newer game, or damaged, is let go)
                l.decisions.extend(Decision::from_save_text(v));
            } else if k == "chapter" {
                l.chapter = v.to_string();
            } else if k == "said" {
                let (who, text) = v.split_once('|').unwrap_or(("", v));
                l.backlog.push((read_field(who), read_field(text)));
            } else if k == "asked" {
                let (who, text) = v.split_once('|').unwrap_or(("", v));
                l.question = (who.to_string(), text.to_string());
            } else if k == "reveal_goals" {
                l.reveal_goals = v == "1";
            } else if k == "reveal" {
                l.reveal = v == "1";
            } else if k == "stage" {
                let parts: Vec<&str> = v.split('|').collect();
                if let [cx, cy, zoom, bars, veil, col] = parts[..] {
                    let num = |t: &str| t.parse::<f32>().ok().filter(|n| n.is_finite());
                    if let (Some(cx), Some(cy), Some(zoom), Some(bars), Some(veil), Ok(col)) = (num(cx), num(cy), num(zoom), num(bars), num(veil), u32::from_str_radix(col, 16)) {
                        l.stage = Some(([cx.clamp(0.0, 1.0), cy.clamp(0.0, 1.0), zoom.clamp(1.0, 20.0)], bars.clamp(0.0, 1.0), veil.clamp(0.0, 1.0), col));
                    }
                }
            } else if k == "bg" {
                l.bg = v.to_string();
            } else if k == "music" {
                l.music = v.to_string();
            } else if k == "clock" {
                vm.clock = v.parse().unwrap_or(vm.clock);
            } else if k == "event" {
                vm.events.insert(v.to_string());
            } else if let Some((who, thing)) = k.strip_prefix("has.").and_then(|r| r.split_once('.')) {
                vm.holdings.insert((who.to_string(), thing.to_string()), v.parse().unwrap_or(0));
            } else if k == "dismissed" {
                l.dismissed.insert(v.to_string());
            } else if k == "goals_begun" {
                vm.goals_begun = v == "1";
            } else if let Some((who, goal)) = k.strip_prefix("goal.").and_then(|r| r.split_once('.')) {
                // (a goal the story no longer has is let go)
                if let Some(st) = crate::script::GoalState::from_save_text(v) {
                    vm.set_goal_state(&self.script, who, goal, st);
                }
            } else if k == "call" {
                // (a cutscene the story no longer has is let go: the story goes on where it is)
                let parts: Vec<&str> = v.split('|').collect();
                if let [label, scene, back, offset] = parts[..] {
                    let offset = offset.parse::<usize>().unwrap_or(0);
                    let back = if back.is_empty() { Some(offset.min(self.script.cmds.len())) } else { self.script.pc_of(back, offset).or(self.script.scene_range(back).map(|r| r.start)) };
                    if let (Some(back), true) = (back, self.script.labels.contains_key(label) && self.script.labels.contains_key(scene)) {
                        vm.calls.push(crate::script::Call { label: label.to_string(), scene: scene.to_string(), back });
                    }
                }
            } else if k == "quiet" {
                if self.script.labels.contains_key(v) {
                    vm.quiet.insert(v.to_string());
                }
            } else if let Some(quest) = k.strip_prefix("quest_due.") {
                if let Ok(due) = v.parse() {
                    vm.quest_due.insert(quest.to_string(), due);
                }
            } else if let Some(name) = k.strip_prefix("var.") {
                vm.vars.insert(name.to_string(), v.parse().unwrap_or(0));
            } else if let Some(i) = k.strip_prefix("slot").and_then(|i| i.parse::<usize>().ok()) {
                if let (Some((who, expr)), true) = (v.split_once(','), i < 3) {
                    let (expr, auto) = expr.split_once(',').map_or((expr, false), |(e, a)| (e, a == "auto"));
                    l.slots[i] = Some(Slot { who: who.into(), expr: expr.into(), appear: 1.0, auto });
                }
            }
        }
        // someone the story no longer has is not brought back on stage
        for s in l.slots.iter_mut() {
            if s.as_ref().map_or(false, |sl| self.script.character(&sl.who).is_none()) {
                *s = None;
            }
        }
        Ok(l)
    }

    fn load_from(&mut self, path: &Path) {
        let Ok(text) = std::fs::read_to_string(path) else {
            self.note = Some(("No saved game".into(), 2.5));
            return;
        };
        let l = match self.read_save(&text) {
            Ok(l) => l,
            Err(e) => {
                self.note = Some((e, 4.0));
                return;
            }
        };
        // (the lines a load leaves behind cannot be gone back to)
        self.rollback.clear();
        let note = l.note.clone();
        self.put_loaded(l, None);
        self.count(|s| s.loads += 1);
        let secs = if note.is_some() { 4.0 } else { 2.5 };
        self.note = Some((note.unwrap_or_else(|| "Game loaded".into()), secs));
    }

    /// Put what a save holds in place and go on from there. `keep_backlog`: the
    /// history as it is, cut back to so many entries (going back a line), rather
    /// than the save's own.
    fn put_loaded(&mut self, l: Loaded, keep_backlog: Option<usize>) {
        let mut vm = l.vm;
        vm.pc = l.pc;
        vm.place = l.bg.clone();
        self.reset_scene();
        match keep_backlog {
            Some(n) => self.cut_history(n),
            None => {
                self.backlog = l.backlog.into_iter().collect();
                self.remembered = self.remembered.max(self.backlog.len());
                // (the line it resumes at is in the history already: it is not put there twice)
                if let Some(Cmd::Say { who, text }) = self.script.cmds.get(l.pc) {
                    if self.backlog.back().map_or(false, |(w, t)| w == who && t == text) {
                        self.backlog.pop_back();
                        self.remembered -= 1;
                    }
                }
            }
        }
        self.history = None;
        self.menu = None;
        self.skip_on = false;
        self.vm = vm;
        self.presence_place = l.bg.clone();
        self.dismissed = l.dismissed;
        self.bg = l.bg;
        self.slots = l.slots;
        self.rumours = l.rumours;
        self.reveal_goals = l.reveal_goals;
        self.reveal = l.reveal;
        // the picture as it was: the camera, the bars, and a veil that a fade left down
        // (a save from before saves kept these comes back to the whole picture, as ever)
        if let Some((camera, bars, veil, col)) = l.stage {
            self.staging.camera = camera.map(Ease::at);
            self.staging.bars = Ease::at(bars);
            self.staging.veil = Ease::at(veil);
            self.staging.veil_col = col;
        }
        if self.ledger && !self.ledger_has_rows() {
            self.ledger = false;
        }
        self.console = None;
        self.audio.play_music(&l.music);
        // (the line it resumes at was counted when it was first read: it is not counted again)
        let lifetime = self.lifetime.clone();
        // (its stats first: running on to a choice or a card auto-saves, and that save must hold
        // this run's numbers and cheated flag, not those of the run that was playing before)
        self.stats = l.stats.clone();
        // (and its decisions, which replace those of the run that was playing: never added to them)
        self.decisions = l.decisions;
        self.chapter = l.chapter;
        self.question = l.question;
        self.run();
        self.stats = l.stats;
        self.lifetime = lifetime;
        self.dirty = false;
    }

    /// The story as it stood when the next line or choice was shown: kept so
    /// that Backspace can go back to it. `said` is how many entries the history had taken then.
    fn remember_point(&mut self, said: usize) {
        if self.restoring || !self.keep_rollback {
            return;
        }
        if let Some(text) = self.save_text() {
            if self.rollback.len() >= ROLLBACK {
                self.rollback.pop_front();
            }
            self.rollback.push_back((text, said, self.cur_pc));
        }
    }

    /// Backspace, or the quick menu's Back: the line (or choice) before the one
    /// on screen, with everything as it was then. Nothing is saved, loaded or
    /// counted, and skipping and auto-advance stop.
    fn back_line(&mut self) {
        // (the point on screen now is not gone back to: the one before it is, which showing
        // it again keeps once more; at an ending, a map or a place explored, the last line is)
        let on_screen = matches!(self.mode, Mode::Say { .. } | Mode::Choice { .. }) && self.rollback.back().map_or(false, |r| r.2 == self.cur_pc);
        if self.rollback.len() < 1 + on_screen as usize {
            self.note = Some(("Nothing to go back to".into(), 1.5));
            return;
        }
        if on_screen {
            self.rollback.pop_back();
        }
        let Some((text, said, _)) = self.rollback.pop_back() else { return };
        let Ok(l) = self.read_save(&text) else { return };
        self.restoring = true;
        self.put_loaded(l, Some(said));
        self.restoring = false;
        self.remember_point(said);
        self.skip_on = false;
        self.settings.auto = false;
        // (the line gone back to is heard again: showing it again started its voice)
        self.dirty = true;
    }

    /// Continue: the newest save there is.
    fn load_newest(&mut self) {
        self.refresh_saves();
        match self.newest.clone() {
            Some(path) => self.load_from(&path),
            None => self.note = Some(("No saved game".into(), 2.5)),
        }
    }

    /// Open the save or load screen, reading what each slot holds.
    fn open_slots(&mut self, saving: bool) {
        if saving && self.save_text().is_none() {
            self.note = Some(("Cannot save here".into(), 2.0));
            return;
        }
        let info = SAVE_SLOTS.iter().map(|(slot, _)| self.slot_info(slot)).collect();
        // saving starts on the first slot the player owns; loading on the newest
        let sel = if saving { 1 } else { SAVE_SLOTS.iter().position(|(slot, _)| self.slot_path(slot) == self.newest).unwrap_or(0) };
        self.menu = Some(Menu::Slots { sel, saving, info });
    }

    /// What the save in a slot holds, for its row: none for an empty slot.
    fn slot_info(&self, slot: &str) -> Option<SlotInfo> {
        let path = self.slot_path(slot)?;
        let text = std::fs::read_to_string(&path).ok()?;
        let keys = save_pairs(&text);
        let get = |name: &str| keys.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
        // (where it is: the chapter it is in, else its scene)
        let mut parts = vec![get("chapter").filter(|c| !c.trim().is_empty()).or(get("label")).unwrap_or("?").to_string()];
        if self.script.clock.is_some() {
            if let Some(c) = get("clock").and_then(|c| c.parse::<i32>().ok()) {
                parts.push(format!("day {} {}", c.div_euclid(crate::script::DAY) + 1, crate::script::time_text(c)));
            }
        }
        let now = now_secs();
        parts.push(ago(now.saturating_sub(Game::saved_at(&path).unwrap_or(now))));
        Some(SlotInfo { head: parts.join(", "), line: get("line").map_or(String::new(), |l| fit_text(l.trim(), 30)) })
    }

    /// Delete the save in a slot (the question has been asked), and show the screen again.
    fn delete_save(&mut self, slot: &str) {
        let Some(path) = self.slot_path(slot) else { return };
        let (saving, sel) = match &self.menu {
            Some(Menu::Slots { saving, sel, .. }) => (*saving, *sel),
            _ => (false, 0),
        };
        let name = SAVE_SLOTS.iter().find(|(s, _)| *s == slot).map_or(slot, |(_, n)| n);
        let said = match std::fs::remove_file(&path) {
            Ok(()) => (format!("Deleted ({})", name), 2.5),
            Err(e) => (format!("Could not delete it: {}", e), 3.0),
        };
        self.refresh_saves();
        self.open_slots(saving);
        if let Some(Menu::Slots { sel: now, .. }) = &mut self.menu {
            *now = sel;
        }
        self.note = Some(said);
    }

    /// Load a save; while there is play since the last save that it would lose
    /// (and not at the title or an ending), ask first.
    fn load_asking(&mut self, path: PathBuf) {
        if self.dirty && !matches!(self.mode, Mode::Title { .. } | Mode::Ending { .. }) {
            self.confirm = Some(Confirm::new("Load?", "What you played since the last save will be lost.", ConfirmAction::Load(path)));
        } else {
            self.load_from(&path);
        }
    }

    pub fn update(&mut self, inp: &Input, dt: f32) {
        self.time += dt;
        self.mouse = inp.mouse;
        for t in self.toasts.iter_mut() {
            t.2 -= dt;
        }
        self.toasts.retain(|t| t.2 > 0.0);
        if let Some(n) = &mut self.note {
            n.1 -= dt;
            if n.1 <= 0.0 {
                self.note = None;
            }
        }
        for s in self.slots.iter_mut().flatten() {
            s.appear = (s.appear + dt * 4.0).min(1.0);
        }
        self.stage_time(dt);
        let title = matches!(self.mode, Mode::Title { .. });
        if !title {
            let secs = dt as f64;
            self.count(|s| s.secs += secs);
        }
        // (a place being explored never stays hidden: its hotspots are what the player needs to see;
        // nor a map the story stops at, nor the title)
        if !self.can_hide() {
            self.hidden = false;
        }

        // the console has every key while it is open
        if self.console.is_some() {
            self.update_console(inp);
            return;
        }
        if inp.fullscreen {
            self.settings.fullscreen = !self.settings.fullscreen;
            self.store_settings();
        }
        // whatever is open over the game has the keys
        if self.confirm.is_some() {
            self.update_confirm(inp);
            return;
        }
        if self.menu.is_some() {
            self.update_menu(inp);
            return;
        }
        if self.history.is_some() {
            self.update_history(inp);
            return;
        }

        // Esc held in a cutscene, or putting away the item in hand, is not a way back to the title
        let esc_taken = self.take_keys(inp, dt);
        // (I always closes the ledger, even when there is nothing left in it to show; exploring, I picks an item instead)
        let exploring = matches!(self.mode, Mode::Explore { .. });
        if inp.ledger && !exploring && (self.ledger || self.ledger_has_rows()) {
            self.ledger = !self.ledger;
        }
        if inp.console {
            if title {
                self.note = Some(("Start a story first, then open the console".into(), 2.0));
            } else {
                self.console = Some(String::new());
                self.audio.stop_voice();
            }
            return;
        }
        if inp.help {
            self.open_help();
            return;
        }
        if inp.stats {
            self.menu = Some(Menu::Stats);
            return;
        }
        if inp.journal && !title {
            self.open_journal(0);
            return;
        }
        // (the page of decisions: at an ending above all, but at any time in a run)
        if inp.decisions && !title {
            self.open_decisions(None);
            return;
        }
        if inp.craft && !title && !self.script.recipes.is_empty() {
            self.open_crafting();
            return;
        }
        // in a story with a map, M is the map's key (the sound is still in the settings)
        let map_key = inp.map && self.script.map.is_some();
        if map_key && !title {
            self.open_map();
            return;
        }
        if inp.mute && self.audio.available() && !map_key {
            self.settings.muted = !self.settings.muted;
            self.store_settings();
            self.note = Some((if self.audio.muted { "Sound off".into() } else { "Sound on".into() }, 1.5));
        }
        if inp.settings {
            self.menu = Some(Menu::Settings { sel: 0 });
            return;
        }
        if inp.load_menu && self.save_dir.is_some() {
            self.open_slots(false);
            return;
        }
        if inp.save_menu && !title {
            self.open_slots(true);
            return;
        }
        if inp.load {
            // the quick save, else whatever is newest
            let path = self.slot_path("quick").filter(|p| p.is_file()).or_else(|| {
                self.refresh_saves();
                self.newest.clone()
            });
            match path {
                Some(path) => self.load_asking(path),
                None => self.note = Some(("No saved game".into(), 2.5)),
            }
            return;
        }
        if inp.save && !title {
            self.save_to("quick", false);
        }
        if inp.back && !esc_taken {
            if title {
                self.quit = true;
            } else if self.dirty && !matches!(self.mode, Mode::Ending { .. }) {
                // (at an ending there is nothing left to lose)
                self.confirm = Some(Confirm::new("Return to the title?", "What you played since the last save will be lost.", ConfirmAction::ToTitle));
            } else {
                self.to_title();
            }
            return;
        }
        if !title {
            if (inp.history || inp.scroll > 0) && !self.backlog.is_empty() {
                self.history = Some(0);
                self.audio.stop_voice();
                return;
            }
            if inp.back_line && !self.hidden && !inp.hide {
                self.back_line();
                return;
            }
            if inp.skip_toggle {
                self.toggle_skip();
            }
            if inp.auto_toggle {
                self.toggle_auto();
            }
        }
        // a right click hides the text box until the next right click (a click or Enter shows it again)
        if inp.right_click && self.can_hide() {
            self.hidden = !self.hidden;
            if !self.hidden {
                return;
            }
        } else if self.hidden && (inp.click || inp.advance) {
            self.hidden = false;
            self.hide_ui = inp.hide;
            return;
        }
        self.hide_ui = (inp.hide || self.hidden) && !title;

        // skipping goes through lines read before, and stops at the first new one (unless told to skip all)
        let mut skipping = inp.skip || self.skip_on;
        if skipping && matches!(self.mode, Mode::Say { .. }) && !self.say_read && !self.settings.skip_all {
            skipping = false;
            self.skip_on = false;
            if !self.skip_noted {
                self.skip_noted = true;
                self.note = Some(("Unread text: skip stopped".into(), 2.0));
            }
        }

        if let Some((mut t, mut pending)) = self.fade.take() {
            t += dt * if skipping { 3.0 } else { 1.0 };
            if t >= FADE_HALF {
                if let Some(b) = pending.take() {
                    self.arrive(b);
                }
            }
            if t >= FADE_HALF * 2.0 {
                // (arriving somewhere is a safe point for a cutscene)
                self.run_on();
            } else {
                self.fade = Some((t, pending));
            }
            return;
        }
        // while the picture is being looked at, nothing moves on
        if self.hide_ui {
            return;
        }

        // a click on the quick menu is that button, not a click to go on
        if let Some(q) = self.quick_hit(inp.mouse.0, inp.mouse.1).filter(|_| inp.click) {
            self.quick(q);
            return;
        }
        // holding the skip key advances rapidly
        let mut go = inp.advance || inp.click;
        if skipping {
            self.skip_timer += dt;
            if self.skip_timer > 0.07 {
                self.skip_timer = 0.0;
                go = true;
            }
        }

        let cps = self.settings.cps();
        let (auto, auto_delay, speaking) = (self.settings.auto, self.settings.auto_delay, self.audio.speaking());
        let in_cutscene = self.vm.in_cutscene();
        match &mut self.mode {
            Mode::Title { sel } => {
                let has_save = self.newest.is_some();
                let avail = |i: usize| !(i == 1 || i == 2) || has_save;
                let n = TITLE_ITEMS.len();
                if inp.down {
                    *sel = (*sel + 1) % n;
                    while !avail(*sel) {
                        *sel = (*sel + 1) % n;
                    }
                }
                if inp.up {
                    *sel = (*sel + n - 1) % n;
                    while !avail(*sel) {
                        *sel = (*sel + n - 1) % n;
                    }
                }
                let mut hit = None;
                for i in 0..n {
                    let y = title_item_y(i);
                    if (inp.mouse.1 >= y - 6 && inp.mouse.1 < y + 30) && (inp.mouse.0 - W / 2).abs() < 170 && avail(i) {
                        hit = Some(i);
                    }
                }
                if let (Some(i), true) = (hit, inp.mouse_moved || inp.click) {
                    *sel = i;
                }
                if inp.advance || (inp.click && hit.is_some()) {
                    match *sel {
                        0 => {
                            self.new_game();
                            self.first_help();
                        }
                        1 => self.load_newest(),
                        2 => self.open_slots(false),
                        3 => self.menu = Some(Menu::Stats),
                        4 => self.menu = Some(Menu::Settings { sel: 0 }),
                        _ => self.quit = true,
                    }
                }
            }
            Mode::Run => {}
            Mode::Card { t, .. } => {
                *t += dt;
                if go && *t > 0.3 {
                    self.run_on();
                }
            }
            Mode::Say { pages, page, shown, .. } => {
                let total: usize = pages[*page].iter().map(|l| l.chars().count()).sum();
                *shown += dt * if skipping { 2000.0 } else { cps };
                // in a cutscene a finished page moves on by itself after a reading time (a click moves it sooner)
                if in_cutscene && (*shown as usize) >= total && !speaking {
                    // (a long, stalled frame counts as a short one: a line is never passed unread)
                    self.staging.read += dt.min(0.1);
                    if self.staging.read >= read_time(total) {
                        go = true;
                    }
                }
                if auto && (*shown as usize) >= total {
                    // a finished page waits a while (longer for more words, and for the voice to finish), then moves on by itself
                    self.auto_t += dt;
                    if !speaking && self.auto_t >= auto_delay + total as f32 * 0.02 {
                        go = true;
                    }
                }
                if go {
                    self.auto_t = 0.0;
                    self.staging.read = 0.0;
                    if (*shown as usize) < total {
                        *shown = total as f32;
                    } else if *page + 1 < pages.len() {
                        *page += 1;
                        *shown = 0.0;
                    } else {
                        self.run_on();
                    }
                }
            }
            Mode::Choice { opts, sel } => {
                let n = opts.len();
                if inp.down {
                    *sel = (*sel + 1) % n;
                }
                if inp.up {
                    *sel = (*sel + n - 1) % n;
                }
                let (_, _, rows) = choice_layout(opts);
                let hit = rows
                    .iter()
                    .position(|(y, h)| inp.mouse.1 >= *y && inp.mouse.1 < y + h && inp.mouse.0 >= 96 && inp.mouse.0 < W - 96);
                if let (Some(i), true) = (hit, inp.mouse_moved || inp.click) {
                    *sel = i;
                }
                // choices are never auto-skipped
                if inp.advance || (inp.click && hit.is_some()) {
                    let i = *sel;
                    self.pick(i);
                }
            }
            Mode::Map { sel } => {
                let at = *sel;
                // with no place open any more (the workbench, the console) there is nothing to pick: the story goes straight on
                if !self.vm.map_places(&self.script).iter().any(|p| p.open) {
                    self.run_on();
                    return;
                }
                let (now, go) = self.map_input(inp, at);
                if let Mode::Map { sel } = &mut self.mode {
                    *sel = now;
                }
                if go {
                    self.go_by_map(now);
                }
            }
            Mode::Ending { t, lines, .. } => {
                *t += dt;
                // (the button opens the page of decisions; anywhere else, a click goes on to the title as ever)
                let on_button = in_box(inp.mouse, ending_layout(lines.len()).1);
                if inp.click && on_button && *t > 1.0 {
                    self.open_decisions(None);
                } else if (inp.advance || inp.click) && *t > 1.0 {
                    self.to_title();
                }
            }
            Mode::Explore { .. } => self.update_explore(inp, dt),
            // (a pause is timed: a click does not cut it short)
            Mode::Wait { left } => {
                *left -= dt;
                *left -= if skipping { dt * 7.0 } else { 0.0 };
                if *left <= 0.0 {
                    self.run();
                }
            }
        }
    }

    /// Whether a right click may hide the text box now: while a scene is
    /// playing (not on the title, a map, a place explored or a screen over the game).
    fn can_hide(&self) -> bool {
        !matches!(self.mode, Mode::Title { .. } | Mode::Map { .. } | Mode::Explore { .. }) && !self.menu_open()
    }

    fn toggle_skip(&mut self) {
        self.skip_on = !self.skip_on;
        self.note = Some((if self.skip_on { "Skip on" } else { "Skip off" }.into(), 1.5));
    }

    fn toggle_auto(&mut self) {
        self.settings.auto = !self.settings.auto;
        self.auto_t = 0.0;
        self.store_settings();
        self.note = Some((if self.settings.auto { "Auto-advance on" } else { "Auto-advance off" }.into(), 1.5));
    }

    /// Whether a page that fills the screen is open (the short message goes to its foot).
    fn note_on_page(&self) -> bool {
        self.history.is_some() || matches!(self.menu, Some(Menu::Stats | Menu::Journal { .. } | Menu::Decisions { .. } | Menu::Craft { .. } | Menu::Slots { .. } | Menu::Settings { .. } | Menu::Help))
    }

    /// Where the short message goes: under the clock, for a story that keeps one; at
    /// the foot of a page that fills the screen, just above its hint line (which
    /// starts at H - 30, or H - 24 on the slots page), clear of its title at the top.
    fn note_y(&self) -> i32 {
        if self.note_on_page() {
            H - 30 - PAGE_NOTE_H - 2
        } else if self.script.clock.is_some() && !matches!(self.mode, Mode::Title { .. }) {
            46
        } else {
            12
        }
    }

    // ---- the quick menu and the page of controls

    /// The quick menu's buttons as they are laid out now (none where it is not shown):
    /// what each is, its word, and where it is (x, y, w, h).
    fn quick_buttons(&self) -> Vec<(Quick, &'static str, (i32, i32, i32, i32))> {
        // (over a line or a choice; not while the text box is hidden or a screen is over the game)
        if !matches!(self.mode, Mode::Say { .. } | Mode::Choice { .. }) || self.hide_ui || self.menu_open() {
            return Vec::new();
        }
        let mut list = vec![(Quick::Back, "Back"), (Quick::History, "History"), (Quick::Skip, "Skip"), (Quick::Auto, "Auto"), (Quick::Save, "Save"), (Quick::Load, "Load"), (Quick::Settings, "Settings"), (Quick::Journal, "Journal")];
        if self.script.map.is_some() {
            list.push((Quick::Map, "Map"));
        }
        if !self.script.recipes.is_empty() {
            list.push((Quick::Craft, "Craft"));
        }
        list.push((Quick::Help, "Help"));
        let width = |w: &str| w.len() as i32 * 8 + 16;
        let total = list.iter().map(|(_, w)| width(w)).sum::<i32>() + (list.len() as i32 - 1) * 6;
        let mut x = W / 2 - total / 2;
        list.into_iter()
            .map(|(q, word)| {
                let w = width(word);
                x += w + 6;
                (q, word, (x - w - 6, QUICK_Y, w, QUICK_H))
            })
            .collect()
    }

    /// Which button of the quick menu is at this point of the screen.
    fn quick_hit(&self, x: i32, y: i32) -> Option<Quick> {
        self.quick_buttons().into_iter().find(|(_, _, r)| in_box((x, y), *r)).map(|(q, _, _)| q)
    }

    /// A button of the quick menu pressed.
    fn quick(&mut self, q: Quick) {
        match q {
            Quick::Back => self.back_line(),
            Quick::History if !self.backlog.is_empty() => {
                self.history = Some(0);
                self.audio.stop_voice();
            }
            Quick::History => {}
            Quick::Skip => self.toggle_skip(),
            Quick::Auto => self.toggle_auto(),
            Quick::Save => self.open_slots(true),
            Quick::Load if self.save_dir.is_some() => self.open_slots(false),
            Quick::Load => self.note = Some(("Saving is off".into(), 2.0)),
            Quick::Settings => self.menu = Some(Menu::Settings { sel: 0 }),
            Quick::Journal => self.open_journal(0),
            Quick::Map => self.open_map(),
            Quick::Craft => self.open_crafting(),
            Quick::Help => self.open_help(),
        }
    }

    /// The quick menu: small buttons along the foot of the text box, the one under
    /// the pointer lit, and Skip and Auto lit while they are on.
    fn render_quick(&self, c: &mut Canvas) {
        let buttons = self.quick_buttons();
        if let (Some(first), Some(last)) = (buttons.first(), buttons.last()) {
            if matches!(self.mode, Mode::Choice { .. }) {
                // (over a choice there is no text box under it)
                let (x0, x1) = (first.2 .0 - 8, last.2 .0 + last.2 .2 + 8);
                c.rect_blend(x0, QUICK_Y - 4, x1 - x0, QUICK_H + 8, rgba(8, 8, 28, 170));
            }
        }
        for (q, word, r) in buttons {
            let on = (q == Quick::Skip && self.skip_on) || (q == Quick::Auto && self.settings.auto);
            let over = in_box(self.mouse, r);
            let (x, y, w, h) = r;
            c.rect_blend(x, y, w, h, rgba(70, 92, 200, if on { 200 } else if over { 150 } else { 60 }));
            c.frame(x, y, w, h, if on || over { GOLD } else { rgb(104, 122, 204) });
            c.text_sh(x + 8, y + 6, word, if on { GOLD } else if over { WHITE } else { rgb(200, 210, 255) }, 1);
        }
    }

    fn open_help(&mut self) {
        self.audio.stop_voice();
        self.menu = Some(Menu::Help);
    }

    /// The first New Game a player starts shows the page of controls once.
    fn first_help(&mut self) {
        if self.settings_file.is_some() && !self.settings.seen_help {
            self.settings.seen_help = true;
            self.store_settings();
            self.menu = Some(Menu::Help);
        }
    }

    /// Whether the story has what a row of the page of controls is about.
    fn needs_met(&self, n: Needs) -> bool {
        let s = &self.script;
        match n {
            Needs::Always => true,
            Needs::Map => s.map.is_some(),
            Needs::NoMap => s.map.is_none(),
            Needs::Recipes => !s.recipes.is_empty(),
            Needs::Things => !s.things.is_empty(),
            Needs::Journal => !s.quests.is_empty() || s.characters.iter().any(|c| !c.goals.is_empty()),
            Needs::Cutscenes => !s.cutscenes.is_empty(),
            Needs::Explore => s.cmds.iter().any(|c| matches!(c, Cmd::Explore(_))),
        }
    }

    /// The rows of the page of controls for this story: (keys, what they do).
    /// In a 3D place (`in_world`) the keys are the 3D presenter's.
    fn controls_shown(&self, in_world: bool) -> Vec<(&'static str, &'static str)> {
        CONTROLS
            .iter()
            .filter(|c| self.needs_met(c.when))
            .map(|c| (if in_world { c.keys_3d.unwrap_or(c.keys) } else { c.keys }, c.action))
            .filter(|(keys, _)| !keys.is_empty())
            .collect()
    }

    /// The page of controls: every key there is, for this story.
    fn render_help(&self, c: &mut Canvas) {
        c.clear(rgb(8, 8, 24));
        c.text_c(W / 2, 18, "CONTROLS", GOLD, 3);
        c.rect(W / 2 - 300, 52, 600, 2, rgb(112, 128, 208));
        // (a 3D presenter draws over its world: then its own keys are the ones to say)
        let rows = self.controls_shown(self.overlay.is_some());
        let row = ((H - 64 - 48) / rows.len().max(1) as i32).min(24);
        for (i, (keys, action)) in rows.iter().enumerate() {
            let y = 64 + i as i32 * row;
            if i % 2 == 0 {
                c.rect_blend(80, y - 3, W - 160, row, rgba(70, 92, 200, 40));
            }
            c.text_sh(96, y, keys, GOLD, 2);
            c.text_sh(488, y, action, WHITE, 2);
        }
        c.text_c(W / 2, H - 30, "F1 / Esc / Enter: close", rgb(150, 160, 220), 2);
    }

    /// The question being asked: Y or a click on Yes says yes, N, Esc or a
    /// click on No says no, Left and Right move between the two, Enter takes the one lit.
    fn update_confirm(&mut self, inp: &Input) {
        let Some(cf) = &mut self.confirm else { return };
        let hit = confirm_hit(inp.mouse.0, inp.mouse.1);
        if let (Some(yes), true) = (hit, inp.mouse_moved || inp.click) {
            cf.on_yes = yes;
        }
        if inp.left || inp.right {
            cf.on_yes = !cf.on_yes;
        }
        let answer = if inp.yes {
            Some(true)
        } else if inp.no || inp.back {
            Some(false)
        } else if inp.click {
            hit
        } else if inp.advance {
            Some(cf.on_yes)
        } else {
            None
        };
        match answer {
            Some(true) => {
                let action = cf.yes.clone();
                self.confirm = None;
                self.confirmed(action);
            }
            Some(false) => self.confirm = None,
            None => {}
        }
    }

    /// Do what the question asked about, now that the answer is yes.
    fn confirmed(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::ToTitle => self.to_title(),
            ConfirmAction::Overwrite(slot) => {
                self.menu = None;
                self.save_to(slot, false);
            }
            ConfirmAction::Delete(slot) => self.delete_save(slot),
            ConfirmAction::Load(path) => self.load_from(&path),
        }
    }

    /// The settings screen, or the save and load screen.
    fn update_menu(&mut self, inp: &Input) {
        let rows = match &self.menu {
            Some(Menu::Help) => {
                if inp.back || inp.help || inp.advance || inp.click {
                    self.menu = None;
                }
                return;
            }
            Some(Menu::Settings { .. }) => SETTING_ROWS.len(),
            Some(Menu::Slots { .. }) => SAVE_SLOTS.len() + 1,
            // pages to read: closed by their own key, Esc, Enter or a click
            Some(Menu::Stats) => {
                if inp.back || inp.stats || inp.advance || inp.click {
                    self.menu = None;
                }
                return;
            }
            Some(Menu::Journal { .. }) => {
                self.update_journal(inp);
                return;
            }
            Some(Menu::Craft { .. }) => {
                self.update_crafting(inp);
                return;
            }
            Some(Menu::Decisions { .. }) => {
                self.update_decisions(inp);
                return;
            }
            Some(Menu::Map { sel }) => {
                let at = *sel;
                if inp.back || inp.map {
                    self.menu = None;
                    return;
                }
                let (now, go) = self.map_input(inp, at);
                self.menu = Some(Menu::Map { sel: now });
                if go {
                    self.go_by_map(now);
                }
                return;
            }
            None => return,
        };
        let slots = matches!(self.menu, Some(Menu::Slots { .. }));
        let hit = if slots { slot_hit(inp.mouse) } else { menu_hit(inp, rows) };
        // (a click on a slot's [x] deletes it, rather than choosing it)
        let on_x = hit.filter(|i| slots && *i < SAVE_SLOTS.len() && inp.click && in_box(inp.mouse, slot_delete_box(*i)));
        let (sel, saving) = match &mut self.menu {
            Some(Menu::Settings { sel }) => (sel, None),
            Some(Menu::Slots { sel, saving, .. }) => (sel, Some(*saving)),
            _ => return,
        };
        if inp.down {
            *sel = (*sel + 1) % rows;
        }
        if inp.up {
            *sel = (*sel + rows - 1) % rows;
        }
        if let (Some(i), true) = (hit, inp.mouse_moved || inp.click) {
            *sel = i;
        }
        let sel = *sel;
        let chosen = inp.advance || (inp.click && hit.is_some() && on_x.is_none());
        match saving {
            None => {
                let arrow = setting_arrow_hit(inp.mouse).filter(|_| inp.click);
                if inp.back || inp.settings || (chosen && sel == SETTING_ROWS.len() - 1) {
                    self.menu = None;
                    self.store_settings();
                } else if let Some((row, dir)) = arrow {
                    self.change_setting(row, dir);
                } else if let (Some(row), true) = (hit, inp.scroll != 0) {
                    // (the wheel over a row steps it: up for more)
                    self.change_setting(row, inp.scroll.signum());
                } else if inp.left {
                    self.change_setting(sel, -1);
                } else if inp.right || chosen {
                    self.change_setting(sel, 1);
                }
            }
            Some(saving) => {
                let filled = |g: &Game, i: usize| match &g.menu {
                    Some(Menu::Slots { info, .. }) => info.get(i).cloned().flatten(),
                    _ => None,
                };
                if inp.back || (chosen && sel == SAVE_SLOTS.len()) {
                    self.menu = None;
                } else if (inp.delete && sel < SAVE_SLOTS.len()) || on_x.is_some() {
                    // Delete, X or the row's [x]: asked first (the Auto slot's save too)
                    let at = on_x.unwrap_or(sel);
                    if let Some(info) = filled(self, at) {
                        let (slot, name) = SAVE_SLOTS[at];
                        self.confirm = Some(Confirm::new(format!("Delete the save in {}?", name), format!("({})", info.head), ConfirmAction::Delete(slot)));
                    }
                } else if chosen {
                    let (slot, name) = SAVE_SLOTS[sel];
                    match (saving, self.slot_path(slot)) {
                        // the auto slot is the game's own
                        (true, _) if slot == "auto" => self.note = Some(("The game keeps the Auto slot itself".into(), 2.0)),
                        // a save there already is not written over without asking
                        (true, _) => match filled(self, sel) {
                            Some(info) => self.confirm = Some(Confirm::new(format!("Overwrite {}?", name), format!("({})", info.head), ConfirmAction::Overwrite(slot))),
                            None => {
                                self.menu = None;
                                self.save_to(slot, false);
                            }
                        },
                        (false, Some(path)) if path.is_file() => self.load_asking(path),
                        _ => self.note = Some(("That slot is empty".into(), 2.0)),
                    }
                }
            }
        }
    }

    /// One step of a setting, up or down. (A choice of a few, like the text
    /// speed, goes round from the last to the first; a number stops at its ends.)
    fn change_setting(&mut self, row: usize, dir: i32) {
        let s = &mut self.settings;
        let step = |v: u32, d: i32| (v as i32 + d).clamp(0, 10) as u32;
        match row {
            0 => s.speed = (s.speed as i32 + dir).rem_euclid(SPEEDS.len() as i32) as usize,
            1 => s.auto = !s.auto,
            2 => s.auto_delay = (s.auto_delay + dir as f32 * 0.5).clamp(0.5, 5.0),
            3 => s.music = step(s.music, dir),
            4 => s.voice = step(s.voice, dir),
            5 => s.muted = !s.muted,
            6 => s.fullscreen = !s.fullscreen,
            7 => s.skip_all = !s.skip_all,
            8 => s.box_alpha = step(s.box_alpha, dir),
            _ => return,
        }
        // heard (or seen) at once; written when the screen closes
        self.apply_settings();
    }

    fn setting_value(&self, row: usize) -> String {
        let s = &self.settings;
        let on = |b: bool| if b { "On" } else { "Off" }.to_string();
        match row {
            0 => SPEEDS[s.speed.min(SPEEDS.len() - 1)].0.to_string(),
            1 => on(s.auto),
            2 => format!("{:.1} s", s.auto_delay),
            3 => format!("{}%", s.music * 10),
            4 => format!("{}%", s.voice * 10),
            5 => if s.muted { "Muted" } else { "On" }.to_string(),
            6 => on(s.fullscreen),
            7 => if s.skip_all { "All text" } else { "Read text only" }.to_string(),
            8 => format!("{}%", s.box_alpha * 10),
            _ => String::new(),
        }
    }

    /// The history: up goes back, down comes forward, and down past the newest closes it.
    fn update_history(&mut self, inp: &Input) {
        let Some(back) = self.history else { return };
        let n = self.backlog.len();
        // (Page Up also scrolls, and Page Down also steps down: they are seen first)
        let page = 5;
        if inp.back || inp.history || inp.no {
            self.history = None;
        } else if inp.home {
            self.history = Some(n.saturating_sub(1));
        } else if inp.end {
            self.history = Some(0);
        } else if inp.page_up {
            self.history = Some((back + page).min(n.saturating_sub(1)));
        } else if inp.page_down {
            self.history = Some(back.saturating_sub(page));
        } else if inp.up || inp.scroll > 0 {
            self.history = Some((back + 1).min(n.saturating_sub(1)));
        } else if inp.down || inp.scroll < 0 {
            self.history = back.checked_sub(1);
        } else if inp.advance || inp.click {
            // hear the line again
            if let Some((who, text)) = self.backlog.get(n.saturating_sub(1 + back)).filter(|(w, _)| w != CHOSE).cloned() {
                self.audio.say(&who, &text);
            }
        }
    }

    /// The console: typing, rubbing out, Enter to run it, Esc (or its own key) to close.
    fn update_console(&mut self, inp: &Input) {
        let Some(line) = &mut self.console else { return };
        if inp.back || inp.console {
            self.console = None;
            return;
        }
        if inp.erase {
            line.pop();
        }
        // (the key that opens the console is not something to type)
        for ch in inp.text.chars().filter(|c| (' '..='~').contains(c) && *c != '`') {
            if line.chars().count() < 60 {
                line.push(ch);
            }
        }
        if !inp.submit {
            return;
        }
        let typed = std::mem::take(line).trim().to_string();
        if typed.is_empty() {
            return;
        }
        let mut said = vec![format!("> {}", typed)];
        said.extend(self.run_console(&typed));
        self.console_said.extend(said);
        let extra = self.console_said.len().saturating_sub(40);
        self.console_said.drain(..extra);
    }

    /// Carry out what was typed in the console: a story's cheat code, else
    /// one of the built-in commands. Returns what to say back.
    pub fn run_console(&mut self, typed: &str) -> Vec<String> {
        // (where the story was when it was typed: a goto moves on before it is logged)
        let logged = self.decision(DecisionKind::Cheat, typed.trim());
        if let Some(label) = self.vm.apply_cheat(&self.script, typed) {
            let changes = std::mem::take(&mut self.vm.changes);
            self.tell_changes(&changes);
            self.decide(Decision { text: format!("{} ({})", typed.trim(), label), ..logged });
            self.after_cheat();
            self.toasts.push((fit_text(&format!("Cheat: {}", label), 68), GOLD, 4.0));
            return vec![format!("Cheat: {}", label)];
        }
        let words: Vec<&str> = typed.split_whitespace().collect();
        let cmd = words.first().map_or(String::new(), |w| w.to_lowercase());
        let arg = |i: usize| words.get(i).copied().unwrap_or("");
        let num = |i: usize| words.get(i).and_then(|w| w.parse::<i32>().ok());
        let usage = |text: &str| Err(format!("Usage: {}", text));
        // (a goto logs itself before it moves on: see there)
        let mut logged = Some(logged);
        let reply: Result<String, String> = match cmd.as_str() {
            "help" => return CONSOLE_HELP.iter().map(|s| s.to_string()).collect(),
            "set" | "add" => match (words.len(), num(2)) {
                (3, Some(n)) => self.console_change(arg(1), n, cmd == "add"),
                _ => usage(&format!("{} <property> <n>", cmd)),
            },
            "give" => match (words.len(), num(3)) {
                (4, Some(n)) => self.console_give(arg(1), arg(2), n),
                _ => usage("give <who> <thing> <n>"),
            },
            "time" => match (words.len(), crate::script::parse_time(arg(1))) {
                _ if self.script.clock.is_none() => Err("The story keeps no clock".into()),
                (2, Some(at)) => {
                    self.vm.time_to(&self.script, at);
                    Ok(format!("The time is now {}", crate::script::time_text(self.vm.clock)))
                }
                _ => usage("time <HH:MM>"),
            },
            "goto" => match words.len() {
                2 if self.script.scenes.iter().any(|(l, _)| l == arg(1)) => {
                    // the console closes and the story goes on from there, as it stands
                    self.console = None;
                    // a place that was fading in is the place now (the story had already gone there)
                    if let Some((_, Some(b))) = self.fade.take() {
                        self.bg = b;
                        self.slots = [None, None, None];
                        self.dismissed.clear();
                        self.presence_place.clear();
                    }
                    // (a cutscene playing is left for good, as a goto in the story leaves it)
                    self.vm.calls.clear();
                    // logged now, before what the scene gone to does (quests, a chapter card) and
                    // before the auto save it may come to, which must hold it
                    if let Some(d) = logged.take() {
                        self.decide(d);
                    }
                    // (nothing said before it is asked there)
                    self.question = Default::default();
                    self.vm.jump(&self.script, arg(1));
                    self.run();
                    Ok(format!("Gone to scene '{}'", arg(1)))
                }
                2 => Err(format!("The story has no scene called '{}'", arg(1))),
                _ => usage("goto <scene>"),
            },
            "goals" if words.len() == 1 => {
                self.reveal_goals = true;
                self.console = None;
                self.open_journal(1);
                Ok("The journal shows every goal, hidden ones too, for this run".into())
            }
            "finish" | "done" | "fail" => match words.len() {
                3 if self.script.goal(arg(1), arg(2)).is_none() => Err(format!("{} has no goal called '{}'", arg(1), arg(2))),
                3 if self.vm.finish_goal(&self.script, arg(1), arg(2), cmd != "fail") => {
                    Ok(format!("{}'s goal '{}' {}", arg(1), arg(2), if cmd != "fail" { "succeeded" } else { "failed" }))
                }
                3 => Err(format!("{}'s goal '{}' has already ended", arg(1), arg(2))),
                _ => usage(&format!("{} <who> <goal>", cmd)),
            },
            "quest" => match (words.len(), arg(2)) {
                (3, act @ ("start" | "done" | "fail")) => self.console_quest(arg(1), act),
                _ => usage("quest <id> start|done|fail"),
            },
            "meet" => match words.len() {
                3 => match self.script.settable(&format!("quest.{}.{}", arg(1), arg(2))) {
                    Ok(what @ Settable::Objective { .. }) if !self.vm.objective_met(arg(1), arg(2)) => {
                        self.vm.apply_set(&self.script, &what, 1);
                        Ok(format!("Objective '{}' of '{}' met", arg(2), arg(1)))
                    }
                    Ok(Settable::Objective { .. }) => Err(format!("Objective '{}' of '{}' was met already", arg(2), arg(1))),
                    _ => Err(format!("The quest '{}' has no objective called '{}'", arg(1), arg(2))),
                },
                _ => usage("meet <quest> <objective>"),
            },
            "travel" => match words.len() {
                2 => self.console_travel(arg(1), &mut logged),
                _ => usage("travel <place>"),
            },
            "craft" => match words.len() {
                2 => self.console_craft(arg(1)),
                _ => usage("craft <recipe>"),
            },
            "cutscene" => match words.len() {
                2 => self.console_cutscene(arg(1), &mut logged),
                _ => usage("cutscene <scene>"),
            },
            "reveal" if words.len() == 1 => {
                self.reveal = true;
                Ok("The ledger (I) shows hidden things and properties, for this run".into())
            }
            _ => Err(format!("Not a command or a code: '{}' (type help)", typed)),
        };
        match reply {
            Ok(text) => {
                if let Some(d) = logged {
                    self.decide(d);
                }
                self.after_cheat();
                vec![text]
            }
            Err(text) => vec![text],
        }
    }

    /// The console's set and add: anything a starting state can set (see
    /// `Script::settable`): a property, an event (`event.alarm 1`), a quest
    /// (`quest.find 2`), an objective, a place visited, a hotspot used, what
    /// someone has (`q.key 1`) ... `add` adds to what it is now.
    fn console_change(&mut self, id: &str, n: i32, add: bool) -> Result<String, String> {
        let what = self.script.settable(id).map_err(|e| format!("{}{}", e[..1].to_uppercase(), &e[1..]))?;
        if let Settable::Event(event) = &what {
            let on = if add { n > 0 || self.vm.events.contains(event) } else { n != 0 };
            self.vm.apply_set(&self.script, &what, on as i32);
            return Ok(format!("Event {} is {}", event, if on { "on" } else { "off" }));
        }
        let before = match &what {
            Settable::Has { who, thing } => self.vm.has(&self.script, who, thing),
            _ => self.vm.value(&self.script, id),
        };
        self.vm.apply_set(&self.script, &what, if add { before.saturating_add(n) } else { n });
        let now = match &what {
            Settable::Has { who, thing } => {
                let now = self.vm.has(&self.script, who, thing);
                if now != before {
                    self.tell_changes(&[(who.clone(), thing.clone(), now - before)]);
                }
                now
            }
            Settable::Goal { who, id: goal } => self.vm.goal_status(&self.script, who, goal),
            _ => self.vm.value(&self.script, id),
        };
        Ok(format!("{} is now {}", id, now))
    }

    /// The console's `quest <id> start|done|fail`.
    fn console_quest(&mut self, id: &str, act: &str) -> Result<String, String> {
        let what = match self.script.settable(&format!("quest.{}", id)) {
            Ok(q @ Settable::Quest(_)) => q,
            _ => return Err(format!("The story has no quest called '{}'", id)),
        };
        let (n, wanted, said) = match act {
            "start" => (1, 1, "taken up"),
            "done" => (2, 2, "completed"),
            _ => (-1, -1, "failed"),
        };
        let was = self.vm.quest_status(id);
        if (act == "start" && was != 0) || (act != "start" && matches!(was, 2 | -1)) {
            return Err(format!("The quest '{}' is {} already", id, if was == 1 { "under way" } else if was == 2 { "completed" } else { "over" }));
        }
        self.vm.apply_set(&self.script, &what, n);
        match self.vm.quest_status(id) == wanted {
            true => Ok(format!("The quest '{}' is {}", id, said)),
            false => Err(format!("The quest '{}' could not be {}", id, said)),
        }
    }

    /// The console's `travel <place>`: as if the place were picked on the map (it must be open).
    fn console_travel(&mut self, place: &str, logged: &mut Option<Decision>) -> Result<String, String> {
        if self.script.map.as_ref().map_or(true, |m| !m.places.iter().any(|p| p.place == place)) {
            return Err(format!("The map has no place called '{}'", place));
        }
        self.vm.travel(&self.script, place)?;
        // the console closes and the story goes on from there, as a goto does
        self.console = None;
        self.menu = None;
        self.fade = None;
        self.staging.veil = Ease::at(0.0);
        if let Some(d) = logged.take() {
            self.decide(d);
        }
        self.question = Default::default();
        self.count(|s| {
            s.places.insert(place.to_string());
        });
        self.collect_goal_news();
        self.run_on();
        Ok(format!("Gone to {}", place))
    }

    /// The console's `craft <recipe>`: the player makes it, if they have what it takes.
    fn console_craft(&mut self, id: &str) -> Result<String, String> {
        let Some(r) = self.script.recipe(id) else { return Err(format!("The story has no recipe called '{}'", id)) };
        let label = if r.label.is_empty() { r.id.clone() } else { r.label.clone() };
        let Some(player) = self.player().map(str::to_string) else { return Err("The story has no player to make it".into()) };
        self.vm.craft(&self.script, &player, id)?;
        let changes = std::mem::take(&mut self.vm.changes);
        self.tell_changes(&changes);
        Ok(format!("Made: {}", label))
    }

    /// The console's `cutscene <scene>`: it plays now, and the story comes back to where it was.
    fn console_cutscene(&mut self, label: &str, logged: &mut Option<Decision>) -> Result<String, String> {
        if !self.script.cutscenes.iter().any(|(c, _)| c == label) {
            return Err(format!("The story has no cutscene called '{}'", label));
        }
        if !matches!(self.mode, Mode::Say { .. } | Mode::Choice { .. } | Mode::Explore { .. }) || self.fade.is_some() {
            return Err("A cutscene can be played only at a line, a choice or a place to explore".into());
        }
        self.console = None;
        self.menu = None;
        if let Some(d) = logged.take() {
            self.decide(d);
        }
        // (a choice or a place on screen is come back to and shown again)
        if !matches!(self.mode, Mode::Say { .. }) {
            self.vm.pc = self.cur_pc;
        }
        self.exploring = Exploring::default();
        self.vm.call_scene(&self.script, label);
        self.count(|s| {
            s.cutscenes.insert(label.to_string());
        });
        self.run();
        Ok(format!("Playing the cutscene '{}'", label))
    }

    /// The console's give: something for a character (taken away, for a negative number).
    fn console_give(&mut self, who: &str, thing: &str, n: i32) -> Result<String, String> {
        if self.script.character(who).is_none() {
            return Err(format!("The story has no character called '{}'", who));
        }
        let Some(def) = self.script.things.iter().find(|t| t.id == thing) else {
            return Err(format!("The story has no attribute, item or information called '{}'", thing));
        };
        let before = self.vm.has(&self.script, who, thing);
        let after = def.fit(before.saturating_add(n));
        self.vm.holdings.insert((who.to_string(), thing.to_string()), after);
        if after != before {
            self.tell_changes(&[(who.to_string(), thing.to_string(), after - before)]);
        }
        Ok(format!("{} has {} {}", who, after, thing))
    }

    /// After a cheat or a command: the run is a cheated one, and what it set going is shown.
    fn after_cheat(&mut self) {
        self.count(|s| s.cheats += 1);
        // a run is counted as cheated once: not again each time a save of it is loaded and cheated
        // in this session, and never more runs than were begun
        if !std::mem::replace(&mut self.stats.cheated, true) && !std::mem::replace(&mut self.cheat_counted, true) {
            self.lifetime.cheated_runs = (self.lifetime.cheated_runs + 1).min(self.lifetime.runs.max(1));
        }
        self.dirty = true;
        self.collect_goal_news();
        // (a goto has already moved on, and its place may still be fading in)
        if self.fade.is_none() && !self.bg.is_empty() {
            self.sync_presence();
        }
    }

    /// What the journal lists: (indent, text, colour) per line. Each character
    /// with a goal the player knows of, its standing, and the rumours heard.
    fn journal_lines(&self) -> Vec<(i32, String, u32)> {
        let mut out = Vec::new();
        let all = self.reveal_goals;
        let rumour_col = rgb(230, 220, 190);
        for c in &self.script.characters {
            let mut mine = Vec::new();
            for g in c.goals.iter().filter(|g| all || !g.hidden) {
                let st = self.vm.goal_state(&self.script, &c.id, &g.id);
                // (a goal not yet taken up is not known of, unless the console shows them all)
                if !all && !st.taken && st.status == 0 {
                    continue;
                }
                let (status, col) = match (st.status, st.taken) {
                    (1, _) => ("succeeded", rgb(150, 240, 160)),
                    (-1, _) => ("failed", rgb(255, 170, 120)),
                    (_, true) => ("pursuing", WHITE),
                    _ => ("not taken up", rgb(150, 156, 200)),
                };
                let label = if g.label.is_empty() { g.id.clone() } else { g.label.clone() };
                let hidden = if g.hidden { " (hidden)" } else { "" };
                for (i, l) in wrap(&format!("{}{} - {}", label, hidden, status), 60).into_iter().enumerate() {
                    mine.push((if i == 0 { 24 } else { 40 }, l, col));
                }
                for (_, _, text) in self.rumours.iter().filter(|(w, gl, _)| *w == c.id && *gl == g.id) {
                    for l in wrap(&format!("\"{}\"", text), 57) {
                        mine.push((56, l, rumour_col));
                    }
                }
            }
            if !mine.is_empty() {
                out.push((0, c.name.clone(), parse_color(&c.color).unwrap_or(WHITE)));
                out.extend(mine);
            }
        }
        // what a cheat code let slip belongs to nobody's goal
        let heard: Vec<&String> = self.rumours.iter().filter(|(w, _, _)| w.is_empty()).map(|(_, _, t)| t).collect();
        if !heard.is_empty() {
            out.push((0, "Heard".into(), GOLD));
            for text in heard {
                for l in wrap(&format!("\"{}\"", text), 57) {
                    out.push((56, l, rumour_col));
                }
            }
        }
        out
    }

    /// Every ending the story has, by title, in the order the story gives them.
    fn ending_titles(&self) -> Vec<String> {
        let mut seen = Vec::new();
        for cmd in &self.script.cmds {
            if let Cmd::End(title, _) = cmd {
                if !seen.contains(title) {
                    seen.push(title.clone());
                }
            }
        }
        seen
    }

    fn render_stats(&self, c: &mut Canvas) {
        c.clear(rgb(8, 8, 24));
        c.text_c(W / 2, 18, "STATS", GOLD, 3);
        c.rect(W / 2 - 300, 52, 600, 2, rgb(112, 128, 208));
        c.text_c(W / 2, H - 30, "T / Esc / Enter: close", rgb(150, 160, 220), 2);
        let (run, all) = (&self.stats, &self.lifetime);
        let endings = self.ending_titles();
        let scenes = self.script.scenes.len();
        // (scenes since renamed or taken out of the story are not counted)
        let have = |set: &BTreeSet<String>| set.iter().filter(|l| self.script.scenes.iter().any(|(s, _)| s == *l)).count();
        let found = endings.iter().filter(|e| all.endings.contains(*e)).count();
        let yes_no = |b: bool| if b { "yes" } else { "no" }.to_string();
        let mut rows: Vec<(&str, String, String)> = vec![
            ("Time played", played(run.secs), played(all.secs)),
            ("Lines read", run.lines.to_string(), all.lines.to_string()),
            ("Words read", run.words.to_string(), all.words.to_string()),
            ("Choices made", run.choices.to_string(), all.choices.to_string()),
            ("Scenes visited", format!("{} / {}", have(&run.scenes), scenes), format!("{} / {}", have(&all.scenes), scenes)),
            ("Ending", run.endings.iter().next().map_or("none yet".to_string(), |e| fit_text(e, 22)), format!("{} / {}", found, endings.len())),
            ("Goals succeeded", run.goals_done.to_string(), all.goals_done.to_string()),
            ("Goals failed", run.goals_failed.to_string(), all.goals_failed.to_string()),
            ("Journal entries", run.journal.to_string(), all.journal.to_string()),
        ];
        // the player's quests, what they made, where they went and the cutscenes seen: for a story that has them
        if !self.script.quests.is_empty() {
            rows.push(("Quests done / failed", format!("{} / {}", run.quests_done, run.quests_failed), format!("{} / {}", all.quests_done, all.quests_failed)));
        }
        if !self.script.recipes.is_empty() {
            rows.push(("Things made", run.crafted.to_string(), all.crafted.to_string()));
        }
        if let Some(map) = &self.script.map {
            let places = map.places.len();
            let have = |set: &BTreeSet<String>| set.iter().filter(|p| map.places.iter().any(|m| m.place == **p)).count();
            rows.push(("Places visited", format!("{} / {}", have(&run.places), places), format!("{} / {}", have(&all.places), places)));
        }
        if !self.script.cutscenes.is_empty() {
            let total = self.script.cutscenes.len();
            let have = |set: &BTreeSet<String>| set.iter().filter(|l| self.script.cutscenes.iter().any(|(c, _)| c == *l)).count();
            rows.push(("Cutscenes seen", format!("{} / {}", have(&run.cutscenes), total), format!("{} / {}", have(&all.cutscenes), total)));
        }
        rows.extend([
            ("Cheats used", run.cheats.to_string(), all.cheats.to_string()),
            ("Cheated", yes_no(run.cheated), format!("{} of {} runs", all.cheated_runs.min(all.runs), all.runs)),
            ("Saves / loads", format!("{} / {}", run.saves, run.loads), format!("{} / {}", all.saves, all.loads)),
        ]);
        let (label_x, run_x, all_x) = (96, 736, W - 96);
        let right = |c: &mut Canvas, x: i32, y: i32, text: &str, col: u32| c.text_sh(x - text.chars().count() as i32 * 16, y, text, col, 2);
        right(c, run_x, 70, "THIS RUN", GOLD);
        right(c, all_x, 70, "ALL RUNS", GOLD);
        for (i, (label, a, b)) in rows.iter().enumerate() {
            let y = 100 + i as i32 * 24;
            if i % 2 == 0 {
                c.rect_blend(label_x - 16, y - 4, all_x - label_x + 32, 24, rgba(70, 92, 200, 40));
            }
            c.text_sh(label_x, y, label, rgb(200, 210, 255), 2);
            right(c, run_x, y, a, WHITE);
            right(c, all_x, y, b, WHITE);
        }
        // the endings: those found by name, the rest a mystery
        let top = 100 + rows.len() as i32 * 24 + 14;
        c.text_sh(label_x, top, &format!("ENDINGS FOUND: {} OF {}", found, endings.len()), GOLD, 2);
        let per_col = ((H - 48 - (top + 30)) / 24).max(1) as usize;
        let shown = per_col * 2;
        for (i, e) in endings.iter().take(shown).enumerate() {
            let more = endings.len() > shown && i == shown - 1;
            let (text, col) = if more {
                (format!("... and {} more", endings.len() - shown + 1), rgb(150, 160, 220))
            } else if all.endings.contains(e) {
                (fit_text(e, 26), if run.endings.contains(e) { GOLD } else { WHITE })
            } else {
                ("???".to_string(), rgb(110, 116, 160))
            };
            let (col_i, row) = (i / per_col, i % per_col);
            c.text_sh(label_x + 16 + col_i as i32 * 480, top + 30 + row as i32 * 24, &format!("- {}", text), col, 2);
        }
        if endings.is_empty() {
            c.text_sh(label_x + 16, top + 30, "This story has no endings yet.", rgb(150, 160, 220), 2);
        }
    }

    /// The console: a line to type in at the bottom, what it said back above it.
    fn render_console(&self, c: &mut Canvas, line: &str) {
        let said: Vec<&String> = self.console_said.iter().rev().take(CONSOLE_KEPT).rev().collect();
        let h = 64 + said.len() as i32 * 24;
        let top = H - 12 - h;
        c.rect_blend(16, top, W - 32, h, rgba(4, 4, 16, 245));
        c.frame(16, top, W - 32, h, rgb(112, 128, 208));
        c.text_sh(32, top + 10, "CONSOLE  (help: commands   Esc: close)", rgb(150, 160, 220), 2);
        for (i, s) in said.iter().enumerate() {
            let col = if s.starts_with("> ") { rgb(150, 160, 220) } else { WHITE };
            c.text_sh(32, top + 36 + i as i32 * 24, &fit_text(s, 68), col, 2);
        }
        let cursor = if (self.time * 2.0) as i32 % 2 == 0 { "_" } else { " " };
        c.text_sh(32, top + h - 28, &format!("> {}{}", line, cursor), GOLD, 2);
    }

    /// Draw the current background (cached static painting plus overlay).
    fn draw_bg(&mut self, c: &mut Canvas, name: &str) {
        if name.is_empty() {
            c.clear(BLACK);
            return;
        }
        if self.bg_cache.as_ref().map_or(true, |b| b.0 != name) {
            let (img, animated) = art::background_of(name, self.art_dir.as_deref(), self.story_file.as_deref());
            self.bg_cache = Some((name.to_string(), img, animated));
        }
        let (_, img, animated) = self.bg_cache.as_ref().unwrap();
        c.px.copy_from_slice(&img.px);
        if *animated {
            art::animate(c, name, self.time);
        }
    }

    pub fn render(&mut self, c: &mut Canvas) {
        match &self.mode {
            Mode::Title { sel } => {
                let sel = *sel;
                self.draw_bg(c, "vista_night");
                c.rect_blend(0, 0, W, 250, rgba(8, 8, 28, 120));
                // the story's own title, wrapped and sized to fit
                let title = if self.script.title.is_empty() { "Untitled Story".to_string() } else { self.script.title.to_uppercase() };
                let mut lines = wrap(&title, 14);
                let scale = if lines.len() <= 2 && lines.iter().all(|l| l.chars().count() <= 22) { 6 } else { 4 };
                if scale == 4 {
                    lines = wrap(&title, 30);
                    lines.truncate(3);
                }
                let mut y = if lines.len() == 1 { 86 } else { 54 };
                for line in &lines {
                    c.text_c(W / 2, y, line, GOLD, scale);
                    y += scale * 8 + 16;
                }
                for (i, line) in wrap(&self.script.subtitle, 66).iter().take(2).enumerate() {
                    c.text_c(W / 2, y.max(196) + i as i32 * 22, line, rgb(200, 210, 255), 2);
                }
                c.panel(W / 2 - 170, 316, 340, 222);
                for (i, item) in TITLE_ITEMS.iter().enumerate() {
                    let enabled = !(i == 1 || i == 2) || self.has_save();
                    let col = if !enabled {
                        rgb(90, 96, 140)
                    } else if i == sel {
                        GOLD
                    } else {
                        WHITE
                    };
                    c.text_c(W / 2, title_item_y(i), item, col, 3);
                    if i == sel {
                        c.text_sh(W / 2 - 150, title_item_y(i), ">", GOLD, 3);
                    }
                }
                // (every key there is, for this story, is on the page of controls)
                c.rect_blend(0, 576, W, 40, rgba(8, 8, 28, 150));
                c.text_c(W / 2, 588, "F1: controls", rgb(200, 210, 255), 2);
            }
            Mode::Map { sel } => {
                let sel = *sel;
                self.render_map(c, sel, false);
            }
            Mode::Card { title, sub, t } => {
                c.clear(rgb(8, 8, 24));
                for i in 0..260 {
                    let (x, y) = ((hash(i, 0, 12) % W as u32) as i32, (hash(i, 1, 12) % H as u32) as i32);
                    c.cover(x, y, rgb(150, 160, 220), 0.3 + hashf(i, 2, 12) * 0.7);
                }
                c.text_c(W / 2, 248, title, GOLD, 4);
                c.rect(W / 2 - 240, 300, 480, 2, rgb(112, 128, 208));
                c.text_c(W / 2, 322, sub, rgb(214, 222, 255), 2);
                c.fade(256u32.saturating_sub((*t * 640.0) as u32));
            }
            _ => self.render_scene(c),
        }
        if let Some((t, _)) = &self.fade {
            let k = 1.0 - (t - FADE_HALF).abs() / FADE_HALF;
            c.fade((k.clamp(0.0, 1.0) * 256.0) as u32);
        }
        if self.history.is_some() {
            self.render_history(c);
        }
        if let Some(Menu::Map { sel }) = self.menu {
            self.render_map(c, sel, true);
        }
        match &self.menu {
            Some(Menu::Settings { sel }) => self.render_settings(c, *sel),
            Some(Menu::Slots { sel, saving, info }) => self.render_slots(c, *sel, *saving, info),
            Some(Menu::Stats) => self.render_stats(c),
            Some(Menu::Journal { scroll, tab }) => self.render_journal(c, *scroll, *tab),
            Some(Menu::Craft { sel, said }) => self.render_crafting(c, *sel, said),
            Some(Menu::Decisions { scroll, .. }) => self.render_decisions(c, *scroll),
            Some(Menu::Help) => self.render_help(c),
            Some(Menu::Map { .. }) | None => {}
        }
        if let Some(line) = &self.console {
            self.render_console(c, line);
        }
        if let Some(cf) = &self.confirm {
            render_confirm(c, cf);
        }
        if let Some((msg, _)) = &self.note {
            let w = msg.chars().count() as i32 * 16 + 36;
            let y = self.note_y();
            let h = if self.note_on_page() { PAGE_NOTE_H } else { NOTE_H };
            c.panel(W / 2 - w / 2, y, w, h);
            c.text_sh(W / 2 - w / 2 + 18, y + (h - 16) / 2, msg, WHITE, 2);
        }
    }

    /// A menu panel: a title, rows of (label, value), the selected row lit, and a hint underneath.
    fn render_menu(&self, c: &mut Canvas, title: &str, rows: &[(String, String, bool)], sel: usize, hint: &str) {
        c.fade(150);
        let (top, h, ys) = menu_layout(rows.len());
        let (x, w) = (W / 2 - 400, 800);
        c.panel(x, top, w, h);
        c.text_c(W / 2, top + 22, title, GOLD, 3);
        for (i, ((label, value, enabled), y)) in rows.iter().zip(&ys).enumerate() {
            let on = i == sel;
            if on {
                c.rect_blend(x + 8, y - 6, w - 16, 30, rgba(70, 92, 200, 150));
            }
            let col = if !enabled { rgb(110, 116, 160) } else if on { GOLD } else { WHITE };
            c.text_sh(x + 32, *y, label, col, 2);
            if !value.is_empty() {
                let vw = value.chars().count() as i32 * 16;
                c.text_sh(x + w - 32 - vw, *y, value, if on { GOLD } else { rgb(200, 210, 255) }, 2);
            }
        }
        c.text_c(W / 2, top + h - 26, hint, rgb(150, 160, 220), 2);
    }

    /// The settings: each row's value between a < and a > to click.
    fn render_settings(&self, c: &mut Canvas, sel: usize) {
        let rows: Vec<(String, String, bool)> = SETTING_ROWS.iter().map(|label| (label.to_string(), String::new(), true)).collect();
        self.render_menu(c, "SETTINGS", &rows, sel, "Left/Right or click < >: change   Esc: done");
        let (_, _, ys) = menu_layout(SETTING_ROWS.len());
        for (row, y) in ys.iter().enumerate().take(SETTING_ROWS.len() - 1) {
            let on = row == sel;
            let value = self.setting_value(row);
            c.text_c(SETTING_VALUE_X, *y, &value, if on { GOLD } else { rgb(200, 210, 255) }, 2);
            for (dir, label) in [(-1, "<"), (1, ">")] {
                let (bx, by, bw, bh) = setting_arrow(row, dir);
                let over = in_box(self.mouse, (bx, by, bw, bh));
                c.frame(bx, by, bw, bh, if over { GOLD } else { rgb(104, 122, 204) });
                c.text_c(bx + bw / 2, by + 7, label, if over || on { GOLD } else { WHITE }, 2);
            }
        }
    }

    /// The save or load screen: per slot its name, where its save is (the chapter or
    /// scene, the day and time, how long ago) and the start of its last line, with an
    /// [x] to delete it; then Back.
    fn render_slots(&self, c: &mut Canvas, sel: usize, saving: bool, info: &[Option<SlotInfo>]) {
        c.fade(150);
        let (top, h, rows) = slots_layout();
        let (x, w) = (W / 2 - 400, 800);
        c.panel(x, top, w, h);
        c.text_c(W / 2, top + 22, if saving { "SAVE" } else { "LOAD" }, GOLD, 3);
        let soft = rgb(200, 210, 255);
        for (i, (y, rh)) in rows.iter().enumerate() {
            let on = i == sel;
            if on {
                c.rect_blend(x + 8, y - 2, w - 16, rh - 4, rgba(70, 92, 200, 150));
            }
            let Some(((slot, name), what)) = SAVE_SLOTS.get(i).zip(info.get(i)) else {
                c.text_sh(x + 32, y + 6, "Back", if on { GOLD } else { WHITE }, 2);
                continue;
            };
            let usable = if saving { *slot != "auto" } else { what.is_some() };
            let col = if !usable { rgb(110, 116, 160) } else if on { GOLD } else { WHITE };
            c.text_sh(x + 32, y + 6, name, col, 2);
            let Some(what) = what else {
                c.text_sh(x + w - 80 - 5 * 16, y + 6, "empty", rgb(110, 116, 160), 2);
                continue;
            };
            let head = fit_text(&what.head, 34);
            c.text_sh(x + w - 80 - head.chars().count() as i32 * 16, y + 6, &head, if on { GOLD } else { soft }, 2);
            if !what.line.is_empty() {
                c.text_sh(x + 152, y + 30, &format!("\"{}\"", what.line), rgb(150, 160, 220), 2);
            }
            let (bx, by, bw, bh) = slot_delete_box(i);
            let over = in_box(self.mouse, (bx, by, bw, bh));
            c.frame(bx, by, bw, bh, if over { GOLD } else { rgb(104, 122, 204) });
            c.text_c(bx + bw / 2, by + 9, "x", if over { GOLD } else { soft }, 2);
        }
        c.text_c(W / 2, top + h - 26, "Enter: choose   Del / X: delete   Esc: back", rgb(150, 160, 220), 2);
    }

    /// The history of what was said, newest at the bottom, the chosen entry lit.
    fn render_history(&self, c: &mut Canvas) {
        let back = self.history.unwrap_or(0);
        c.clear(rgb(8, 8, 24));
        c.text_c(W / 2, 18, "HISTORY", GOLD, 3);
        c.rect(W / 2 - 300, 52, 600, 2, rgb(112, 128, 208));
        c.text_c(W / 2, H - 30, "Up / Down / wheel / PgUp / PgDn: scroll   Enter: hear   Esc: close", rgb(150, 160, 220), 2);
        let (top, bottom) = (68, H - 48);
        // each entry, newest first: (who, name, colour, wrapped lines, height)
        let entries: Vec<(&str, String, u32, Vec<String>, i32)> = self
            .backlog
            .iter()
            .rev()
            .map(|(who, text)| {
                let (name, col) = if who == CHOSE { (String::new(), GOLD) } else { self.speaker(who) };
                let lines = wrap(text, 62);
                let h = lines.len() as i32 * 24 + if name.is_empty() { 0 } else { 24 } + 12;
                (who.as_str(), name, col, lines, h)
            })
            .collect();
        if entries.is_empty() {
            return;
        }
        // the newest entries fill the bottom, unless that would push the chosen one off the top
        let mut first = 0;
        while first < back && entries[first..=back.min(entries.len() - 1)].iter().map(|e| e.4).sum::<i32>() > bottom - top {
            first += 1;
        }
        let mut y = bottom;
        for (k, (who, name, col, lines, h)) in entries.iter().enumerate().skip(first) {
            // (the chosen entry is shown even when it is taller than the screen)
            if y - h < top && k != back {
                break;
            }
            y -= h;
            if k == back {
                c.rect_blend(56, y - 6, W - 112, h - 2, rgba(70, 92, 200, 120));
            }
            let mut ly = y;
            if !name.is_empty() {
                c.text_sh(72, ly, name, *col, 2);
                ly += 24;
            }
            let (x, text_col) = match *who {
                CHOSE => (96, GOLD),
                NARRATOR => (72, NARRATION),
                _ => (96, WHITE),
            };
            for line in lines {
                c.text_sh(x, ly, line, text_col, 2);
                ly += 24;
            }
        }
    }

    fn render_scene(&mut self, c: &mut Canvas) {
        let bg = self.bg.clone();
        let world = self.overlay.filter(|_| self.script.world.contains(&bg));
        match world {
            Some(backdrop) => c.clear(backdrop),
            None => {
                self.draw_bg(c, &bg);
                // the camera's crop of the painting, scaled to the frame
                let (left, top, zoom) = self.camera_view();
                look_at(c, left, top, zoom);
            }
        }

        // cast; whoever is not speaking is dimmed (in a 3D world they stand in it instead)
        let speaking = self.speaking();
        for (i, slot) in self.slots.iter().enumerate().filter(|_| world.is_none()) {
            let Some(s) = slot else { continue };
            let key = (s.who.clone(), s.expr.clone());
            let dir = self.art_dir.as_deref();
            let Some(def) = self.script.character(&s.who) else { continue };
            let spr = self.sprites.entry(key).or_insert_with(|| art::sprite(def, &s.expr, dir));
            // (someone crossing the stage is drawn on the way)
            let x = 72 + i as i32 * art::SPR_W + self.staging.walks.get(&s.who).map_or(0.0, Ease::now) as i32;
            let mut y = 30 + ((1.0 - s.appear) * 18.0) as i32;
            if def.sprite == "a" || self.bg == "axis" {
                // the Admiral bobs; at the axis, so does everyone
                y += ((self.time * 1.6 + i as f32).sin() * 7.0) as i32;
            }
            let dim = speaking.as_ref().map_or(false, |w| w != &s.who);
            c.blit(spr, x, y, dim, (s.appear * 256.0) as u32);
        }
        if world.is_none() {
            let (dx, dy) = self.shake_offset();
            shift(c, dx, dy);
        }
        self.render_staging(c);

        // hidden for a look at the picture: only an ending stays
        if self.hide_ui && !matches!(self.mode, Mode::Ending { .. }) {
            return;
        }
        match &self.mode {
            Mode::Say { who, pages, page, shown } => {
                let (name, col) = self.speaker(who);
                let solid = self.settings.box_alpha;
                text_box(c, 24, 456, W - 48, 174, solid);
                if !name.is_empty() {
                    let w = name.len() as i32 * 16 + 36;
                    text_box(c, 44, 424, w, 40, solid);
                    c.text_sh(62, 436, &name, col, 2);
                }
                let text_col = if who == NARRATOR { col } else { WHITE };
                let mut left = *shown as usize;
                let mut done = true;
                for (i, line) in pages[*page].iter().enumerate() {
                    let n = line.chars().count();
                    let part: String = line.chars().take(left).collect();
                    c.text_sh(64, 484 + i as i32 * 34, &part, text_col, 2);
                    if left < n {
                        done = false;
                        break;
                    }
                    left -= n;
                }
                if done && (self.time * 3.0) as i32 % 2 == 0 {
                    c.tri(W - 76, 602, W - 52, 602, W - 64, 614, GOLD);
                }
                self.render_quick(c);
                self.render_hud(c);
            }
            Mode::Choice { opts, sel } => {
                c.fade(96);
                let (top, total, rows) = choice_layout(opts);
                c.panel(96, top, W - 192, total);
                for (i, ((lines, _), (y, h))) in opts.iter().zip(rows.iter()).enumerate() {
                    let on = i == *sel;
                    if on {
                        c.rect_blend(104, *y, W - 208, *h - 4, rgba(70, 92, 200, 150));
                        c.text_sh(114, y + 10, ">", GOLD, 2);
                    }
                    for (j, line) in lines.iter().enumerate() {
                        c.text_sh(144, y + 10 + j as i32 * 24, line, if on { GOLD } else { rgb(214, 222, 255) }, 2);
                    }
                }
                self.render_quick(c);
                self.render_hud(c);
            }
            Mode::Ending { title, lines, t } => {
                c.fade(200);
                let h = lines.len() as i32 * 30;
                let (top, (bx, by, bw, bh)) = ending_layout(lines.len());
                c.text_c(W / 2, top, "- AN ENDING -", rgb(150, 160, 220), 2);
                c.text_c(W / 2, top + 40, title, GOLD, 4);
                c.rect(W / 2 - 300, top + 92, 600, 2, rgb(112, 128, 208));
                for (i, line) in lines.iter().enumerate() {
                    c.text_c(W / 2, top + 116 + i as i32 * 30, line, WHITE, 2);
                }
                if *t > 1.0 && (self.time * 2.0) as i32 % 2 == 0 {
                    c.text_c(W / 2, top + 140 + h, "Press Enter", rgb(150, 160, 220), 2);
                }
                // and a way to look back over the run first
                if *t > 1.0 {
                    c.rect_blend(bx, by, bw, bh, rgba(40, 52, 130, 200));
                    c.frame(bx, by, bw, bh, rgb(232, 236, 255));
                    c.text_c(bx + bw / 2, by + 12, "L: Your decisions", GOLD, 2);
                }
            }
            Mode::Explore { place } => {
                let place = place.clone();
                self.render_explore(c, &place);
                self.render_hud(c);
            }
            _ => {}
        }
        self.render_skip_ring(c);
    }

    /// Who has what: every character with something the player may see.
    fn render_ledger(&self, c: &mut Canvas) {
        // (the console's "reveal" shows what is hidden too, marked with a star)
        let shown: Vec<&crate::script::ThingDef> = self.script.things.iter().filter(|t| !t.hidden || self.reveal).collect();
        let mut rows: Vec<(String, u32, Vec<String>)> = Vec::new();
        if self.reveal && !self.script.vars.is_empty() {
            let props = self.script.vars.iter().map(|v| format!("{}{} {}", if v.label.is_empty() { &v.id } else { &v.label }, if v.hidden { "*" } else { "" }, self.vm.var(&v.id))).collect();
            rows.push(("Properties".into(), GOLD, props));
        }
        for ch in &self.script.characters {
            let mut has = Vec::new();
            for t in &shown {
                let n = self.vm.has(&self.script, &ch.id, &t.id);
                let label = format!("{}{}", if t.label.is_empty() { &t.id } else { &t.label }, if t.hidden { "*" } else { "" });
                match (t.kind.as_str(), n) {
                    ("attribute", _) => has.push(format!("{} {}", label, n)),
                    (_, 0) => {}
                    ("info", _) => has.push(format!("knows: {}", label)),
                    ("item", 1) => has.push(label.to_string()),
                    _ => has.push(format!("{} {}", label, n)),
                }
            }
            if !has.is_empty() {
                rows.push((ch.name.clone(), parse_color(&ch.color).unwrap_or(WHITE), has));
            }
        }
        // names on the left, what they have wrapped beside them
        let mut lines: Vec<(Option<(String, u32)>, String)> = Vec::new();
        for (name, col, has) in rows {
            for (i, line) in wrap(&has.join(", "), 44).into_iter().enumerate() {
                lines.push((if i == 0 { Some((name.clone(), col)) } else { None }, line));
            }
        }
        if lines.is_empty() {
            lines.push((None, "Nobody has anything of note.".into()));
        }
        // what does not fit is said, not dropped in silence
        if lines.len() > 13 {
            let more = lines.len() - 12;
            lines.truncate(12);
            lines.push((None, format!("... and {} more line{}", more, if more == 1 { "" } else { "s" })));
        }
        let h = 70 + lines.len() as i32 * 26;
        let top = (440 - h).max(8) / 2 + 8;
        c.panel(96, top, W - 192, h);
        c.text_c(W / 2, top + 14, "WHO HAS WHAT", GOLD, 2);
        for (i, (name, line)) in lines.iter().enumerate() {
            let y = top + 48 + i as i32 * 26;
            if let Some((name, col)) = name {
                c.text_sh(120, y, &name.chars().take(14).collect::<String>(), *col, 2);
            }
            c.text_sh(360, y, line, WHITE, 2);
        }
    }

    fn render_hud(&self, c: &mut Canvas) {
        // (not over a choice: the options must stay readable)
        if self.ledger && matches!(self.mode, Mode::Say { .. }) {
            self.render_ledger(c);
        }
        // one meter per property that declares one
        let meters: Vec<_> = self.script.vars.iter().filter(|v| v.meter > 0).take(4).collect();
        if !meters.is_empty() {
            let pips = meters.iter().map(|v| v.meter.min(12)).max().unwrap_or(0);
            let widest = meters.iter().map(|v| v.label.chars().count() as i32).max().unwrap_or(0);
            let px = W - 16 - pips * 20;
            let left = px - 12 - widest * 16;
            c.rect_blend(left - 12, 8, W - left + 4, 8 + meters.len() as i32 * 26, rgba(8, 8, 28, 130));
            for (i, v) in meters.iter().enumerate() {
                let y = 16 + i as i32 * 26;
                let label = v.label.to_uppercase();
                let col = if v.good { rgb(120, 230, 150) } else { rgb(255, 110, 100) };
                c.text_sh(px - 12 - label.chars().count() as i32 * 16, y, &label, WHITE, 2);
                for k in 0..v.meter.min(12) {
                    c.rect(px + k * 20, y, 17, 16, OUTLINE);
                    c.rect(px + k * 20 + 2, y + 2, 13, 12, if k < self.vm.var(&v.id) { col } else { rgb(60, 64, 100) });
                }
            }
        }
        // the time, for a story that keeps a clock
        if self.script.clock.is_some() {
            let day = self.vm.clock.div_euclid(crate::script::DAY) + 1;
            let label = format!("DAY {}  {}", day, crate::script::time_text(self.vm.clock));
            let w = label.len() as i32 * 16 + 24;
            c.rect_blend(W / 2 - w / 2, 8, w, 32, rgba(8, 8, 28, 130));
            c.text_c(W / 2, 16, &label, rgb(214, 222, 255), 2);
        }
        for (i, (msg, col, _)) in self.toasts.iter().rev().take(8).enumerate() {
            c.text_sh(20, 16 + i as i32 * 26, msg, *col, 2);
        }
    }
}

// ------------------------------------------------- the player's own screens:
// the journal's quests, crafting and the map

/// One line of the journal: indent, text, colour, and a box ticked or not (an objective).
type JournalLine = (i32, String, u32, Option<bool>);

/// The journal's tabs, when the story has quests of the player's own.
/// The decisions page: the height of each of its lines, and where its words (and the times) end on the right.
const DECISION_ROW: i32 = 26;
const DECISION_RIGHT: i32 = W - 72;
/// The journal's button for the page of decisions, top right.
const JOURNAL_DECISIONS: (i32, i32, i32, i32) = (W - 268, 14, 236, 34);

/// Where the ending's words start, and its button for the page of decisions,
/// for an ending text of so many lines.
/// Below "Press Enter" while there is room; for a longer ending the words take the whole
/// height, as they always did, and the button goes up into the top right corner, clear of them.
fn ending_layout(lines: usize) -> (i32, (i32, i32, i32, i32)) {
    let h = lines as i32 * 30;
    let top = (H - h - 236) / 2;
    if top >= 16 {
        (top, (W / 2 - 180, top + 184 + h, 360, 40))
    } else {
        (((H - h - 190) / 2).max(4), ENDING_CORNER)
    }
}
/// The ending's button for the page of decisions when the ending is too long for it below.
const ENDING_CORNER: (i32, i32, i32, i32) = (W - 300, 4, 284, 34);

const JOURNAL_TABS: [&str; 2] = ["Your quests", "Others' goals"];
const TAB_W: i32 = 280;
const TAB_Y: i32 = 60;
const TAB_H: i32 = 34;

/// Where tab `i` of the journal is drawn (its left edge).
fn journal_tab_x(i: usize) -> i32 {
    W / 2 - TAB_W - 8 + i as i32 * (TAB_W + 16)
}

/// Which of the journal's tabs the mouse is over.
fn journal_tab_hit(mouse: (i32, i32)) -> Option<usize> {
    (0..JOURNAL_TABS.len()).find(|i| in_box(mouse, (journal_tab_x(*i), TAB_Y, TAB_W, TAB_H)))
}

/// The crafting screen: the list of recipes down the left, so many at a time.
const CRAFT_TOP: i32 = 84;
const CRAFT_ROW: i32 = 52;
const CRAFT_ROWS: usize = 9;
/// The detail of the picked recipe on the right, and its "make it" button.
const CRAFT_DETAIL_X: i32 = 592;
const CRAFT_BUTTON: (i32, i32, i32, i32) = (CRAFT_DETAIL_X, H - 118, W - 64 - CRAFT_DETAIL_X, 40);

/// The first recipe row shown, so that the picked one is always on screen.
fn craft_first(n: usize, sel: usize) -> usize {
    sel.saturating_sub(CRAFT_ROWS - 1).min(n.saturating_sub(CRAFT_ROWS))
}

/// Which recipe row the mouse is over.
fn craft_row_hit(mouse: (i32, i32), n: usize, sel: usize) -> Option<usize> {
    if mouse.0 < 48 || mouse.0 >= 536 || mouse.1 < CRAFT_TOP - 6 {
        return None;
    }
    let (first, row) = (craft_first(n, sel), ((mouse.1 - CRAFT_TOP + 6) / CRAFT_ROW) as usize);
    (row < CRAFT_ROWS && first + row < n).then_some(first + row)
}

fn in_box(mouse: (i32, i32), (x, y, w, h): (i32, i32, i32, i32)) -> bool {
    mouse.0 >= x && mouse.0 < x + w && mouse.1 >= y && mouse.1 < y + h
}

/// Where the map is drawn: the frame's own proportions, between its title and the footer.
const MAP_TOP: i32 = 56;
const MAP_H: i32 = 496;
const MAP_W: i32 = MAP_H * W / H;
const MAP_LEFT: i32 = (W - MAP_W) / 2;

/// A place's marker on screen, from its 0..1 position across the frame.
fn map_xy(x: f32, y: f32) -> (i32, i32) {
    (MAP_LEFT + (x.clamp(0.0, 1.0) * MAP_W as f32).round() as i32, MAP_TOP + (y.clamp(0.0, 1.0) * MAP_H as f32).round() as i32)
}

fn spot_label(p: &crate::script::MapSpot) -> &str {
    if p.label.is_empty() {
        &p.place
    } else {
        &p.label
    }
}

/// The place picked after an arrow press: the nearest one that way, those
/// straight ahead before those off to the side; with none that way the pick stays.
fn map_step(spots: &[crate::script::MapSpot], sel: usize, dx: f32, dy: f32) -> usize {
    let Some(from) = spots.get(sel) else { return 0 };
    let (fx, fy) = map_xy(from.x, from.y);
    spots
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != sel)
        .filter_map(|(i, p)| {
            let (x, y) = map_xy(p.x, p.y);
            let (vx, vy) = ((x - fx) as f32, (y - fy) as f32);
            let (along, across) = (vx * dx + vy * dy, (vx * dy - vy * dx).abs());
            (along > 0.0).then_some((i, along + across * 2.0))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(sel, |(i, _)| i)
}

/// Which place the mouse is over (its marker or its label); the nearest, where two overlap.
fn map_hit(spots: &[crate::script::MapSpot], mouse: (i32, i32)) -> Option<usize> {
    let dist = |p: &crate::script::MapSpot| {
        let (x, y) = map_xy(p.x, p.y);
        (mouse.0 - x).pow(2) + (mouse.1 - y).pow(2)
    };
    spots
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            let (x, y) = map_xy(p.x, p.y);
            let half = (fit_text(spot_label(p), 24).chars().count() as i32 * 8 + 6).max(16);
            (mouse.0 - x).abs() <= half && mouse.1 >= y - 16 && mouse.1 <= y + 40
        })
        .min_by_key(|(_, p)| dist(p))
        .map(|(i, _)| i)
}

/// The thing to light after an arrow press while a place is explored: as on
/// the map (see `map_step`), the nearest one that way, by the middles of
/// their boxes; with none that way, the one lit stays.
fn explore_step(targets: &[(Target, [i32; 4], String)], sel: usize, dx: f32, dy: f32) -> usize {
    let mid = |r: &[i32; 4]| ((r[0] + r[2] / 2) as f32, (r[1] + r[3] / 2) as f32);
    let Some((_, from, _)) = targets.get(sel) else { return 0 };
    let (fx, fy) = mid(from);
    targets
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != sel)
        .filter_map(|(i, (_, r, _))| {
            let (x, y) = mid(r);
            let (vx, vy) = (x - fx, y - fy);
            let (along, across) = (vx * dx + vy * dy, (vx * dy - vy * dx).abs());
            (along > 0.0).then_some((i, along + across * 2.0))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(sel, |(i, _)| i)
}

/// A small padlock, for a place that cannot be gone to yet.
fn padlock(c: &mut Canvas, x: i32, y: i32, col: u32) {
    // (the shackle: the top half of a ring, two pixels thick)
    for r in [4.0f32, 5.0] {
        for a in 0..=16 {
            let t = std::f32::consts::PI * a as f32 / 16.0;
            c.put(x + 5 + (t.cos() * r).round() as i32, y + 6 - (t.sin() * r).round() as i32, col);
        }
    }
    c.rect(x, y + 6, 11, 8, col);
    c.rect(x + 5, y + 8, 1, 3, OUTLINE);
}

/// A box for an objective, ticked once it is met.
fn tick_box(c: &mut Canvas, x: i32, y: i32, ticked: bool, col: u32) {
    c.frame(x, y, 16, 16, col);
    if ticked {
        let (x, y) = (x as f32, y as f32);
        c.capsule(x + 3.5, y + 8.5, x + 6.5, y + 12.0, 1.3, col);
        c.capsule(x + 6.5, y + 12.0, x + 13.0, y + 3.5, 1.3, col);
    }
}

impl Game {
    /// The day and the time, small in the top right corner of a screen that hides
    /// the HUD (making something, or a journey, takes time), for a story that keeps a clock.
    fn corner_clock(&self, c: &mut Canvas) {
        if self.script.clock.is_some() {
            let day = self.vm.clock.div_euclid(crate::script::DAY) + 1;
            let label = format!("DAY {}  {}", day, crate::script::time_text(self.vm.clock));
            c.text_sh(W - 24 - label.len() as i32 * 16, 22, &label, rgb(214, 222, 255), 2);
        }
    }

    /// The player's character, if the story names one it has.
    fn player(&self) -> Option<&str> {
        Some(self.script.player.as_str()).filter(|p| self.script.character(p).is_some())
    }

    /// What the player is told a thing is called: its label, else its id.
    fn thing_label(&self, id: &str) -> String {
        self.script.things.iter().find(|t| t.id == id && !t.label.is_empty()).map_or(id.to_string(), |t| t.label.clone())
    }

    /// What the player is told a place is called: its name on the map, else its own.
    fn place_label(&self, place: &str) -> String {
        let on_map = self.script.map.as_ref().and_then(|m| m.places.iter().find(|p| p.place == place && !p.label.is_empty()));
        on_map.map_or(place.to_string(), |p| p.label.clone())
    }

    /// Whether the story is waiting on the player (a line, a choice, a place to
    /// pick), outside a cutscene: then they may turn to the map or the workbench.
    /// (Not during a pause or a timed fade: the story is not waiting on them then.)
    fn free_to_act(&self) -> bool {
        !matches!(self.mode, Mode::Title { .. } | Mode::Run | Mode::Card { .. } | Mode::Ending { .. } | Mode::Wait { .. }) && self.fade.is_none() && !self.vm.in_cutscene()
    }

    /// Open the journal; on the goals' page when the story has no quests of the player's own.
    fn open_journal(&mut self, tab: usize) {
        let tab = if self.script.quests.is_empty() { 1 } else { tab.min(1) };
        self.menu = Some(Menu::Journal { scroll: 0, tab });
    }

    /// The lines of one of the journal's pages.
    fn journal_page(&self, tab: usize) -> Vec<JournalLine> {
        if tab == 0 && !self.script.quests.is_empty() {
            self.quest_lines()
        } else {
            self.journal_lines().into_iter().map(|(i, t, c)| (i, t, c, None)).collect()
        }
    }

    /// How many lines fit on a page of the journal (fewer under its tabs).
    fn journal_rows(&self) -> usize {
        if self.script.quests.is_empty() {
            JOURNAL_ROWS
        } else {
            JOURNAL_ROWS - 2
        }
    }

    /// The player's quests as the journal lists them: those under way, those
    /// completed, those failed and those not yet taken up (unless hidden), each
    /// with what it is about and its objectives, ticked as they are met; an
    /// objective that comes after another shows once that one is met.
    fn quest_lines(&self) -> Vec<JournalLine> {
        let all = self.reveal_goals;
        let (soft, dim, good, bad) = (rgb(200, 210, 255), rgb(140, 146, 190), rgb(150, 240, 160), rgb(255, 170, 120));
        let groups = [(1, "UNDER WAY", GOLD), (2, "COMPLETED", good), (-1, "FAILED", bad), (0, "NOT YET TAKEN UP", dim)];
        let mut out = Vec::new();
        for (status, group, group_col) in groups {
            let quests: Vec<&crate::script::QuestDef> = self.script.quests.iter().filter(|q| self.vm.quest_status(&q.id) == status && (status != 0 || all || !q.hidden)).collect();
            if quests.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push((0, String::new(), WHITE, None));
            }
            out.push((0, group.to_string(), group_col, None));
            for q in quests {
                let mut head = format!("{}{}", if q.title.is_empty() { &q.id } else { &q.title }, if q.hidden && all { " (hidden)" } else { "" });
                // a deadline still to be met is said with the quest
                if let (1, Some(due), true) = (status, self.vm.quest_due.get(&q.id), self.script.clock.is_some()) {
                    let later = due.div_euclid(crate::script::DAY) > self.vm.clock.div_euclid(crate::script::DAY);
                    head += &format!(" - by {}{}", crate::script::time_text(*due), if later { " tomorrow" } else { "" });
                }
                let col = match status {
                    1 => WHITE,
                    2 => good,
                    -1 => bad,
                    _ => dim,
                };
                for (i, l) in wrap(&head, 58).into_iter().enumerate() {
                    out.push((if i == 0 { 24 } else { 40 }, l, col, None));
                }
                // what it is about, while that still matters
                if matches!(status, 0 | 1) && !q.about.is_empty() {
                    for l in wrap(&q.about, 56) {
                        out.push((48, l, if status == 1 { soft } else { dim }, None));
                    }
                }
                if status == 0 {
                    continue;
                }
                for (_, o) in q.objectives.iter().enumerate().filter(|(i, _)| all || self.vm.objective_shown(&self.script, &q.id, *i)) {
                    let met = self.vm.objective_met(&q.id, &o.id);
                    let text = format!("{}{}", if o.text.is_empty() { &o.id } else { &o.text }, if o.optional { " (optional)" } else { "" });
                    let col = match (met, status) {
                        (true, _) => good,
                        (false, 1) => WHITE,
                        _ => dim,
                    };
                    for (k, l) in wrap(&text, 52).into_iter().enumerate() {
                        out.push((if k == 0 { 48 } else { 74 }, l, col, (k == 0).then_some(met)));
                    }
                }
            }
        }
        out
    }

    /// The journal: Left and Right (or a click on a tab) change page, Up and
    /// Down scroll it; its own key, Esc, Enter or a click elsewhere close it.
    fn update_journal(&mut self, inp: &Input) {
        let Some(Menu::Journal { scroll, tab }) = self.menu else { return };
        // (L, or the button top right, turns to the page of decisions, which comes back here)
        if inp.decisions || (inp.click && in_box(inp.mouse, JOURNAL_DECISIONS)) {
            self.open_decisions(Some(tab));
            return;
        }
        let tabs = !self.script.quests.is_empty();
        let hit = journal_tab_hit(inp.mouse).filter(|_| tabs);
        let most = self.journal_page(tab).len().saturating_sub(self.journal_rows());
        let (scroll, tab) = if let (Some(t), true) = (hit, inp.click) {
            (0, t)
        } else if tabs && (inp.left || inp.right) {
            (0, 1 - tab)
        } else if inp.back || inp.journal || inp.advance || inp.click {
            self.menu = None;
            return;
        } else if inp.up || inp.scroll > 0 {
            (scroll.saturating_sub(1), tab)
        } else if inp.down || inp.scroll < 0 {
            ((scroll + 1).min(most), tab)
        } else {
            (scroll, tab)
        };
        self.menu = Some(Menu::Journal { scroll, tab });
    }

    fn render_journal(&self, c: &mut Canvas, scroll: usize, tab: usize) {
        let soft = rgb(150, 160, 220);
        c.clear(rgb(8, 8, 24));
        c.text_c(W / 2, 18, if self.reveal_goals { "JOURNAL (EVERYTHING)" } else { "JOURNAL" }, GOLD, 3);
        let (bx, by, bw, bh) = JOURNAL_DECISIONS;
        c.frame(bx, by, bw, bh, rgb(90, 100, 170));
        c.text_c(bx + bw / 2, by + 9, "L: Decisions", soft, 2);
        let tabs = !self.script.quests.is_empty();
        let top = if tabs {
            for (i, name) in JOURNAL_TABS.iter().enumerate() {
                let x = journal_tab_x(i);
                if i == tab {
                    c.rect_blend(x, TAB_Y, TAB_W, TAB_H, rgba(70, 92, 200, 160));
                    c.frame(x, TAB_Y, TAB_W, TAB_H, rgb(232, 236, 255));
                } else {
                    c.frame(x, TAB_Y, TAB_W, TAB_H, rgb(90, 100, 170));
                }
                c.text_c(x + TAB_W / 2, TAB_Y + 9, name, if i == tab { GOLD } else { soft }, 2);
            }
            c.rect(64, TAB_Y + TAB_H + 6, W - 128, 2, rgb(112, 128, 208));
            TAB_Y + TAB_H + 22
        } else {
            c.rect(W / 2 - 300, 52, 600, 2, rgb(112, 128, 208));
            72
        };
        let hint = if tabs { "Left / Right: page   Up / Down: scroll   J / Esc: close" } else { "Up / Down / wheel: scroll   J / Esc: close" };
        c.text_c(W / 2, H - 30, hint, soft, 2);
        let lines = self.journal_page(tab);
        if lines.is_empty() {
            let (first, then) = if tabs && tab == 0 {
                ("No quests yet.", ["The quests you take up, and how each stands,", "are kept here."])
            } else {
                ("Nothing yet.", ["What people set out to do, and what you hear of it,", "is kept here as you learn of it."])
            };
            c.text_c(W / 2, top + 106, first, WHITE, 2);
            c.text_c(W / 2, top + 142, then[0], rgb(200, 210, 255), 2);
            c.text_c(W / 2, top + 166, then[1], rgb(200, 210, 255), 2);
            return;
        }
        let rows = self.journal_rows();
        let scroll = scroll.min(lines.len().saturating_sub(1));
        for (i, (indent, text, col, tick)) in lines.iter().skip(scroll).take(rows).enumerate() {
            let (x, y) = (80 + indent, top + i as i32 * 26);
            match tick {
                Some(met) => {
                    tick_box(c, x, y - 1, *met, *col);
                    c.text_sh(x + 26, y, text, *col, 2);
                }
                None => c.text_sh(x, y, text, *col, 2),
            }
        }
        // more above or below is said, not hidden
        if scroll > 0 {
            c.text_sh(W - 120, top, "more ^", soft, 2);
        }
        if lines.len() > scroll + rows {
            c.text_sh(W - 120, top + (rows as i32 - 1) * 26, "more v", soft, 2);
        }
    }

    // ---- the decision log

    /// A decision of this kind about `text`, made now: in this chapter and
    /// scene, at this time of the story's clock.
    fn decision(&self, kind: DecisionKind, text: &str) -> Decision {
        let scene = self.script.label_at(self.cur_pc).map_or(String::new(), |(label, _)| label.to_string());
        let clock = self.script.clock.is_some().then_some(self.vm.clock);
        Decision { kind, chapter: self.chapter.clone(), scene, clock, who: String::new(), asked: String::new(), text: text.trim().to_string(), others: Vec::new() }
    }

    /// Put a decision into the log.
    fn decide(&mut self, d: Decision) {
        self.decisions.push(d);
    }

    /// The decision log as a headless run prints it: one line per entry.
    pub fn decision_lines(&self) -> Vec<String> {
        self.decisions
            .iter()
            .map(|d| {
                let when = d.clock.map_or(String::new(), |c| format!(" {}", crate::script::time_text(c)));
                let what = match d.kind {
                    DecisionKind::Choice => {
                        let asked = if d.who.is_empty() || d.who == NARRATOR { d.asked.clone() } else { format!("{}: {}", d.who, d.asked) };
                        let others = if d.others.is_empty() { String::new() } else { format!(" (not: {})", d.others.join(" / ")) };
                        format!("\"{}\" -> {}{}", asked, d.text, others)
                    }
                    _ => format!("{}: {}", d.kind.words(), d.text),
                };
                format!("{} [{}{}] {}", d.kind.tag(), d.scene, when, what)
            })
            .collect()
    }

    /// What the page says first: how many of each sort of decision there were ("3 places").
    fn decision_counts(&self) -> Vec<String> {
        let count = |kind: DecisionKind| self.decisions.iter().filter(|d| d.kind == kind).count();
        let places: HashSet<&str> = self.decisions.iter().filter(|d| d.kind == DecisionKind::Travel).map(|d| d.text.as_str()).collect();
        let parts = [
            (count(DecisionKind::Choice), "choice", "choices"),
            (places.len(), "place", "places"),
            (count(DecisionKind::Made), "thing made", "things made"),
            (count(DecisionKind::QuestTaken), "quest taken up", "quests taken up"),
            (count(DecisionKind::QuestDone), "quest completed", "quests completed"),
            (count(DecisionKind::QuestFailed), "quest failed", "quests failed"),
            (count(DecisionKind::Talk), "conversation", "conversations"),
            (count(DecisionKind::Cheat), "cheat", "cheats"),
        ];
        // (the choices are always counted, even none; the rest only where there were some)
        parts.iter().enumerate().filter(|(i, (n, _, _))| *i == 0 || *n > 0).map(|(_, (n, one, many))| format!("{} {}", n, if *n == 1 { one } else { many })).collect()
    }

    /// The page's lines: the decisions in order, under the chapter each was made
    /// in (where the story has chapter cards). A choice shows what was being
    /// asked, then the option picked on a band, then those not picked, dimmed;
    /// the lesser decisions take a single dimmer line each.
    fn decision_rows(&self) -> Vec<DecisionRow> {
        let (soft, dim, faint, cheat) = (rgb(214, 222, 255), rgb(112, 118, 160), rgb(132, 142, 196), rgb(230, 140, 120));
        // (the day is said only in a run that went past its first)
        let first_day = self.decisions.iter().filter_map(|d| d.clock).map(|c| c.div_euclid(crate::script::DAY)).min().unwrap_or(0);
        let days = self.decisions.iter().filter_map(|d| d.clock).any(|c| c.div_euclid(crate::script::DAY) != first_day);
        let stamp_of = |d: &Decision| match d.clock {
            Some(c) if days => format!("Day {} {}", c.div_euclid(crate::script::DAY) + 1, crate::script::time_text(c)),
            Some(c) => crate::script::time_text(c),
            None => String::new(),
        };
        // the words stop short of the times down the right
        let stamp_w = self.decisions.iter().map(|d| stamp_of(d).chars().count()).max().unwrap_or(0) as i32 * 16;
        let right = DECISION_RIGHT - if stamp_w > 0 { stamp_w + 24 } else { 0 };
        let cols = |x: i32| ((right - x) / 16).max(12) as usize;
        let row = |x: i32, text: String, col: u32| DecisionRow { x, head: false, name: None, text, col, band: false, stamp: String::new() };
        let grouped = self.decisions.iter().any(|d| !d.chapter.is_empty());
        let mut out: Vec<DecisionRow> = Vec::new();
        let mut chapter: Option<&str> = None;
        for d in &self.decisions {
            if grouped && chapter != Some(d.chapter.as_str()) {
                chapter = Some(d.chapter.as_str());
                if !out.is_empty() {
                    out.push(row(0, String::new(), WHITE));
                }
                let head = if d.chapter.is_empty() { "Before the first chapter" } else { &d.chapter };
                out.push(DecisionRow { head: true, ..row(64, fit_text(head, cols(64) - 4), GOLD) });
            }
            match d.kind {
                DecisionKind::Choice => {
                    // a choice stands apart from what came before it (but not from its chapter's name)
                    if out.last().map_or(false, |r| !r.head && !r.text.is_empty()) {
                        out.push(row(0, String::new(), WHITE));
                    }
                    let first = out.len();
                    let (name, name_col) = if d.who.is_empty() { (String::new(), soft) } else { self.speaker(&d.who) };
                    // (a speaker the story no longer has is named by their id)
                    let name = if name.is_empty() && !d.who.is_empty() && d.who != NARRATOR && self.script.character(&d.who).is_none() { d.who.clone() } else { name };
                    let asked = if d.asked.is_empty() { "(a choice)".to_string() } else { d.asked.clone() };
                    let x = 80;
                    if name.is_empty() {
                        out.extend(wrap(&asked, cols(x)).into_iter().map(|l| row(x, l, soft)));
                    } else {
                        let lead = format!("{}: ", name);
                        for (i, l) in wrap(&format!("{}{}", lead, asked), cols(x)).into_iter().enumerate() {
                            match (i, l.strip_prefix(&lead)) {
                                (0, Some(rest)) => out.push(DecisionRow { name: Some((lead.trim_end().to_string(), name_col)), ..row(x, rest.to_string(), soft) }),
                                _ => out.push(row(x, l, soft)),
                            }
                        }
                    }
                    for (i, l) in wrap(&d.text, cols(x + 56)).into_iter().enumerate() {
                        out.push(DecisionRow { band: true, ..row(x + 24, format!("{} {}", if i == 0 { ">" } else { " " }, l), GOLD) });
                    }
                    for o in &d.others {
                        for (i, l) in wrap(o, cols(x + 72)).into_iter().enumerate() {
                            out.push(row(x + 40, format!("{} {}", if i == 0 { "-" } else { " " }, l), dim));
                        }
                    }
                    out.push(row(0, String::new(), WHITE));
                    if let Some(r) = out.get_mut(first) {
                        r.stamp = stamp_of(d);
                    }
                }
                kind => {
                    let first = out.len();
                    let col = if kind == DecisionKind::Cheat { cheat } else { faint };
                    let x = 96;
                    out.extend(wrap(&format!("{}: {}", kind.words(), d.text), cols(x)).into_iter().map(|l| row(x, l, col)));
                    if let Some(r) = out.get_mut(first) {
                        r.stamp = stamp_of(d);
                    }
                }
            }
        }
        // (no gap left hanging at the bottom)
        while out.last().map_or(false, |r| r.text.is_empty()) {
            out.pop();
        }
        out
    }

    /// Where the page's list starts (under the summary, which may take two
    /// lines) and how many of its lines fit at a time.
    fn decisions_layout(&self) -> (Vec<String>, i32, usize) {
        // (each count kept whole on its line)
        let mut summary: Vec<String> = Vec::new();
        for part in self.decision_counts() {
            match summary.last_mut() {
                Some(last) if last.chars().count() + part.chars().count() + 3 <= 66 => *last += &format!(", {}", part),
                Some(last) => {
                    // (a line that goes on below ends with its comma)
                    last.push(',');
                    summary.push(part);
                }
                None => summary.push(part),
            }
        }
        summary.truncate(2);
        let top = 62 + summary.len() as i32 * 24 + 22;
        let rows = ((H - 56 - top) / DECISION_ROW).max(1) as usize;
        (summary, top, rows)
    }

    /// Open the page of decisions; from the journal (on this tab), it goes back there.
    fn open_decisions(&mut self, journal: Option<usize>) {
        self.audio.stop_voice();
        self.menu = Some(Menu::Decisions { scroll: 0, journal });
    }

    /// The page of decisions: Up and Down (or the wheel) scroll it, Page Up and
    /// Page Down a page, Home and End to the top and bottom; Esc, Enter, its own
    /// key or a click close it (back to the journal, if it was opened from there).
    fn update_decisions(&mut self, inp: &Input) {
        let Some(Menu::Decisions { scroll, journal }) = self.menu else { return };
        let (_, _, page) = self.decisions_layout();
        let most = self.decision_rows().len().saturating_sub(page);
        let scroll = if inp.journal {
            self.menu = None;
            return;
        } else if inp.back || inp.advance || inp.decisions || inp.click {
            self.menu = journal.map(|tab| Menu::Journal { scroll: 0, tab });
            return;
        } else if inp.home {
            0
        } else if inp.end {
            most
        } else if inp.page_up {
            scroll.saturating_sub(page.saturating_sub(1).max(1))
        } else if inp.page_down {
            scroll + page.saturating_sub(1).max(1)
        } else if inp.scroll != 0 {
            // (the wheel moves a few lines at a time)
            if inp.scroll > 0 {
                scroll.saturating_sub(3)
            } else {
                scroll + 3
            }
        } else if inp.up {
            scroll.saturating_sub(1)
        } else if inp.down {
            scroll + 1
        } else {
            scroll
        };
        self.menu = Some(Menu::Decisions { scroll: scroll.min(most), journal });
    }

    fn render_decisions(&self, c: &mut Canvas, scroll: usize) {
        let soft = rgb(150, 160, 220);
        c.clear(rgb(8, 8, 24));
        c.text_c(W / 2, 18, "YOUR DECISIONS", GOLD, 3);
        let (summary, top, page) = self.decisions_layout();
        for (i, line) in summary.iter().enumerate() {
            c.text_c(W / 2, 62 + i as i32 * 24, line, rgb(200, 210, 255), 2);
        }
        c.rect(64, top - 16, W - 128, 2, rgb(112, 128, 208));
        c.text_c(W / 2, H - 30, "Up / Down / PgUp / PgDn / Home / End: scroll   Esc: close", soft, 2);
        let rows = self.decision_rows();
        if rows.is_empty() {
            c.text_c(W / 2, top + 106, "No decisions yet.", WHITE, 2);
            c.text_c(W / 2, top + 142, "The choices you make, the places you go and", rgb(200, 210, 255), 2);
            c.text_c(W / 2, top + 166, "the things you make are kept here, in order.", rgb(200, 210, 255), 2);
            return;
        }
        let scroll = scroll.min(rows.len().saturating_sub(page));
        for (i, r) in rows.iter().skip(scroll).take(page).enumerate() {
            let y = top + i as i32 * DECISION_ROW;
            if r.band {
                c.rect_blend(r.x - 10, y - 5, DECISION_RIGHT + 12 - r.x, DECISION_ROW - 2, rgba(70, 92, 200, 120));
            }
            let mut x = r.x;
            if let Some((name, col)) = &r.name {
                c.text_sh(x, y, name, *col, 2);
                x += (name.chars().count() as i32 + 1) * 16;
            }
            c.text_sh(x, y, &r.text, r.col, 2);
            // (a chapter's name has a rule after it, across to the right)
            let end = x + r.text.chars().count() as i32 * 16 + 16;
            if r.head && end < DECISION_RIGHT {
                c.rect(end, y + 7, DECISION_RIGHT - end, 2, rgb(80, 90, 150));
            }
            if !r.stamp.is_empty() {
                c.text_sh(DECISION_RIGHT - r.stamp.chars().count() as i32 * 16, y, &r.stamp, rgb(130, 140, 190), 2);
            }
        }
        // a bar down the right says how far down the page is, and how much more there is
        if rows.len() > page {
            let (track_y, track_h) = (top - 4, page as i32 * DECISION_ROW);
            let thumb_h = (track_h * page as i32 / rows.len() as i32).max(24);
            let thumb_y = track_y + (track_h - thumb_h) * scroll as i32 / (rows.len() - page) as i32;
            c.rect(W - 44, track_y, 6, track_h, rgb(40, 46, 90));
            c.rect(W - 46, thumb_y, 10, thumb_h, rgb(150, 160, 220));
        }
    }

    // ---- crafting

    /// The recipes the player knows now, in the story's order.
    fn known_recipes(&self) -> Vec<&crate::script::RecipeDef> {
        self.script.recipes.iter().filter(|r| self.vm.knows_recipe(&self.script, &r.id)).collect()
    }

    /// C: the crafting screen, while the story waits on the player.
    fn open_crafting(&mut self) {
        if self.vm.in_cutscene() && !matches!(self.mode, Mode::Title { .. } | Mode::Ending { .. }) {
            self.note = Some(("Not during a cutscene".into(), 2.0));
        } else if self.player().is_none() {
            self.note = Some(("This story has no player character to make things".into(), 2.5));
        } else if self.free_to_act() {
            self.menu = Some(Menu::Craft { sel: 0, said: None });
        }
    }

    /// The crafting screen: Up and Down (or the mouse) pick a recipe, Enter
    /// (or its button) makes it, its own key or Esc closes it.
    fn update_crafting(&mut self, inp: &Input) {
        let n = self.known_recipes().len();
        let Some(Menu::Craft { sel, .. }) = &mut self.menu else { return };
        if inp.back || inp.craft || (n == 0 && (inp.advance || inp.click)) {
            self.menu = None;
            return;
        }
        if n == 0 {
            return;
        }
        *sel = (*sel).min(n - 1);
        if inp.down {
            *sel = (*sel + 1) % n;
        }
        if inp.up {
            *sel = (*sel + n - 1) % n;
        }
        if let (Some(i), true) = (craft_row_hit(inp.mouse, n, *sel), inp.mouse_moved || inp.click) {
            *sel = i;
        }
        let at = *sel;
        if inp.advance || (inp.click && in_box(inp.mouse, CRAFT_BUTTON)) {
            self.craft_from_screen(at);
        }
    }

    /// The player makes the recipe picked on the crafting screen, or is told why not.
    fn craft_from_screen(&mut self, sel: usize) {
        let Some((id, label)) = self.known_recipes().get(sel).map(|r| (r.id.clone(), if r.label.is_empty() { r.id.clone() } else { r.label.clone() })) else { return };
        let Some(who) = self.player().map(String::from) else { return };
        let said = match self.vm.craft(&self.script, &who, &id) {
            Ok(()) => {
                let changes = std::mem::take(&mut self.vm.changes);
                self.tell_changes(&changes);
                self.dirty = true;
                // (what was made first, then the quests that making it ended, as when items are put together)
                self.decide(self.decision(DecisionKind::Made, &label));
                self.collect_goal_news();
                // (its minutes may have moved people about)
                if self.fade.is_none() && !self.bg.is_empty() {
                    self.sync_presence();
                }
                (format!("Made: {}", label), true)
            }
            Err(why) => (format!("Cannot make it: {}", why), false),
        };
        if let Some(Menu::Craft { said: s, .. }) = &mut self.menu {
            *s = Some(said);
        }
    }

    fn render_crafting(&self, c: &mut Canvas, sel: usize, said: &Option<(String, bool)>) {
        let (soft, dim, good, bad) = (rgb(150, 160, 220), rgb(130, 136, 180), rgb(150, 240, 160), rgb(255, 170, 120));
        c.clear(rgb(8, 8, 24));
        c.text_c(W / 2, 18, "CRAFTING", GOLD, 3);
        self.corner_clock(c);
        c.rect(W / 2 - 300, 52, 600, 2, rgb(112, 128, 208));
        c.text_c(W / 2, H - 30, "Up / Down: choose   Enter: make it   C / Esc: close", soft, 2);
        if let Some((text, ok)) = said {
            c.text_c(W / 2, H - 64, &fit_text(text, 68), if *ok { good } else { bad }, 2);
        }
        let recipes = self.known_recipes();
        let who = self.player().unwrap_or("").to_string();
        if recipes.is_empty() {
            c.text_c(W / 2, 200, "You know no recipes yet.", WHITE, 2);
            c.text_c(W / 2, 236, "What you learn to make is listed here.", rgb(200, 210, 255), 2);
            return;
        }
        let sel = sel.min(recipes.len() - 1);
        let label = |r: &crate::script::RecipeDef| if r.label.is_empty() { r.id.clone() } else { r.label.clone() };
        // the list: each recipe, and whether it can be made now (or why not)
        let first = craft_first(recipes.len(), sel);
        for (k, r) in recipes.iter().enumerate().skip(first).take(CRAFT_ROWS) {
            let y = CRAFT_TOP + (k - first) as i32 * CRAFT_ROW;
            let can = self.vm.can_craft(&self.script, &who, &r.id);
            if k == sel {
                c.rect_blend(48, y - 6, 488, CRAFT_ROW - 4, rgba(70, 92, 200, 150));
                c.text_sh(56, y, ">", GOLD, 2);
            }
            let col = match (&can, k == sel) {
                (_, true) => GOLD,
                (Ok(()), _) => WHITE,
                _ => rgb(170, 176, 210),
            };
            c.text_sh(80, y, &fit_text(&label(r), 28), col, 2);
            let (status, status_col) = match &can {
                Ok(()) => ("can be made now".to_string(), good),
                Err(why) => (why.clone(), dim),
            };
            c.text_sh(96, y + 22, &fit_text(&status, 27), status_col, 2);
        }
        if first > 0 {
            c.text_sh(440, CRAFT_TOP - 22, "more ^", soft, 2);
        }
        if recipes.len() > first + CRAFT_ROWS {
            c.text_sh(440, CRAFT_TOP + CRAFT_ROWS as i32 * CRAFT_ROW - 8, "more v", soft, 2);
        }
        c.rect(560, 72, 2, H - 200, rgb(60, 70, 130));
        // the picked one: what it needs (had against needed), where, how long, and what it makes
        let r = recipes[sel];
        let (x, right) = (CRAFT_DETAIL_X, W - 64);
        let line = |c: &mut Canvas, y: i32, name: &str, value: &str, col: u32| {
            c.text_sh(x + 16, y, &fit_text(name, 18), WHITE, 2);
            c.text_sh(right - value.chars().count() as i32 * 16, y, value, col, 2);
        };
        let section = |c: &mut Canvas, y: &mut i32, head: &str| {
            c.text_sh(x, *y, head, soft, 2);
            *y += 26;
        };
        c.text_sh(x, CRAFT_TOP, &fit_text(&label(r), 30), GOLD, 2);
        let mut y = CRAFT_TOP + 38;
        if !r.inputs.is_empty() {
            section(c, &mut y, "USES UP");
            for a in &r.inputs {
                let (have, need) = (self.vm.has(&self.script, &who, &a.thing), a.n.max(1));
                line(c, y, &self.thing_label(&a.thing), &format!("{} / {}", have, need), if have >= need { good } else { bad });
                y += 24;
            }
            y += 10;
        }
        if !r.tools.is_empty() {
            section(c, &mut y, "NEEDS TO HAND");
            for t in &r.tools {
                let have = self.vm.has(&self.script, &who, t) > 0;
                line(c, y, &self.thing_label(t), if have { "have" } else { "missing" }, if have { good } else { bad });
                y += 24;
            }
            y += 10;
        }
        section(c, &mut y, "MAKES");
        for a in &r.outputs {
            line(c, y, &self.thing_label(&a.thing), &format!("x{}", a.n.max(1)), WHITE);
            y += 24;
        }
        y += 10;
        if !r.place.is_empty() {
            let there = self.vm.place == r.place;
            line(c, y, "Where", &fit_text(&self.place_label(&r.place), 12), if there { good } else { bad });
            y += 24;
        }
        if r.minutes > 0 && self.script.clock.is_some() {
            line(c, y, "Time", &format!("{} min", r.minutes), WHITE);
        }
        // and whether it can be made: a button to press, or the reason it cannot
        let (bx, by, bw, bh) = CRAFT_BUTTON;
        match self.vm.can_craft(&self.script, &who, &r.id) {
            Ok(()) => {
                c.rect_blend(bx, by, bw, bh, rgba(70, 92, 200, 170));
                c.frame(bx, by, bw, bh, rgb(232, 236, 255));
                c.text_c(bx + bw / 2, by + 12, "Enter: make it", GOLD, 2);
            }
            Err(why) => {
                c.frame(bx, by, bw, bh, rgb(90, 100, 170));
                c.text_c(bx + bw / 2, by + 12, &fit_text(&format!("Cannot: {}", why), 30), bad, 2);
            }
        }
    }

    // ---- the map

    /// M: the map, to leave the scene for somewhere on it, while the story allows it.
    fn open_map(&mut self) {
        if matches!(self.mode, Mode::Map { .. } | Mode::Title { .. } | Mode::Ending { .. }) {
            return;
        }
        if self.vm.in_cutscene() {
            self.note = Some(("Not during a cutscene".into(), 2.0));
            return;
        }
        if !self.free_to_act() {
            return;
        }
        let spots = self.vm.map_places(&self.script);
        if !self.vm.can_roam(&self.script) || spots.is_empty() {
            self.note = Some(("The map cannot be used just now".into(), 2.0));
            return;
        }
        // the place the story is in, picked to begin with (else the first that can be gone to)
        let sel = spots.iter().position(|p| p.place == self.vm.place).or_else(|| spots.iter().position(|p| p.open)).unwrap_or(0);
        self.menu = Some(Menu::Map { sel });
    }

    /// The map's keys and mouse: the place picked now, and whether to go there.
    fn map_input(&self, inp: &Input, sel: usize) -> (usize, bool) {
        let spots = self.vm.map_places(&self.script);
        if spots.is_empty() {
            return (0, false);
        }
        let mut sel = sel.min(spots.len() - 1);
        for (on, dx, dy) in [(inp.left, -1.0, 0.0), (inp.right, 1.0, 0.0), (inp.up, 0.0, -1.0), (inp.down, 0.0, 1.0)] {
            if on {
                sel = map_step(&spots, sel, dx, dy);
            }
        }
        let hit = map_hit(&spots, inp.mouse);
        if let (Some(i), true) = (hit, inp.mouse_moved || inp.click) {
            sel = i;
        }
        (sel, inp.advance || (inp.click && hit.is_some()))
    }

    /// Go to the place picked on the map: the journey's time passes and the
    /// story goes on from the place's scene; a locked one says why not.
    fn go_by_map(&mut self, sel: usize) {
        let Some(spot) = self.vm.map_places(&self.script).into_iter().nth(sel) else { return };
        match self.vm.travel(&self.script, &spot.place) {
            Ok(()) => {
                // (roaming away leaves the scene for good: a fade's veil it left down, for a
                // `fade in` there that is never come to now, is lifted)
                if self.menu.take().is_some() {
                    self.staging.veil = Ease::at(0.0);
                }
                self.remember(CHOSE, format!("went to: {}", spot_label(&spot)));
                self.question = Default::default();
                self.decide(self.decision(DecisionKind::Travel, spot_label(&spot)));
                let place = spot.place.clone();
                self.count(|s| {
                    s.places.insert(place.clone());
                });
                self.dirty = true;
                self.collect_goal_news();
                // (a cutscene the journey made due plays on arrival)
                self.run_on();
            }
            Err(why) => self.note = Some((why, 2.5)),
        }
    }

    /// The backdrop of the map: parchment, with the story's painting faded into it if it names one.
    fn map_backdrop(&self, image: &str) -> Canvas {
        let mut m = Canvas::new(MAP_W, MAP_H);
        let picture = (!image.is_empty()).then(|| art::background_of(image, self.art_dir.as_deref(), self.story_file.as_deref()).0.resized(MAP_W, MAP_H));
        let (cx, cy) = (MAP_W as f32 / 2.0, MAP_H as f32 / 2.0);
        for y in 0..MAP_H {
            for x in 0..MAP_W {
                let stain = (fbm(x as f32 / 110.0, y as f32 / 110.0, 4, 7) - 0.4).max(0.0) * 1.5;
                let mut p = lerp(rgb(234, 216, 172), rgb(196, 164, 110), stain + hashf(x, y, 3) * 0.06);
                if let Some(img) = &picture {
                    p = lerp(img.px[(y * MAP_W + x) as usize], p, 0.6);
                }
                // darker towards the edges, like old paper
                let (dx, dy) = ((x as f32 - cx) / cx, (y as f32 - cy) / cy);
                let edge = ((dx * dx + dy * dy).sqrt() - 0.6).max(0.0);
                m.px[(y * MAP_W + x) as usize] = scale_rgb(p, 1.0 - (edge * 0.45).min(0.4));
            }
        }
        m
    }

    /// The map: its places (locked ones dim, with a padlock), the roads between
    /// them, the place the story is in, who is where, and the picked place's
    /// journey time and note along the bottom.
    fn render_map(&mut self, c: &mut Canvas, sel: usize, roaming: bool) {
        let Some(map) = &self.script.map else { return };
        let (title, image, paths) = (map.title.clone(), map.image.clone(), map.paths.clone());
        if self.map_cache.as_ref().map_or(true, |(name, _)| *name != image) {
            let backdrop = self.map_backdrop(&image);
            self.map_cache = Some((image, backdrop));
        }
        c.clear(rgb(8, 8, 24));
        if let Some((_, backdrop)) = &self.map_cache {
            c.blit(backdrop, MAP_LEFT, MAP_TOP, false, 256);
        }
        let ink = rgb(92, 60, 34);
        c.frame(MAP_LEFT - 1, MAP_TOP - 1, MAP_W + 2, MAP_H + 2, ink);
        c.frame(MAP_LEFT - 4, MAP_TOP - 4, MAP_W + 8, MAP_H + 8, rgb(150, 116, 70));
        c.text_c(W / 2, 14, &fit_text(&if title.is_empty() { "MAP".to_string() } else { title.to_uppercase() }, 28), GOLD, 3);
        self.corner_clock(c);
        let spots = self.vm.map_places(&self.script);
        let sel = sel.min(spots.len().saturating_sub(1));
        let at = |place: &str| spots.iter().find(|p| p.place == place).map(|p| map_xy(p.x, p.y));
        // the roads, dashed in ink
        for [a, b] in &paths {
            let (Some((x0, y0)), Some((x1, y1))) = (at(a), at(b)) else { continue };
            let (dx, dy) = ((x1 - x0) as f32, (y1 - y0) as f32);
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let mut t = 0.0;
            while t < len {
                let (s, e) = (t / len, ((t + 9.0) / len).min(1.0));
                c.capsule(x0 as f32 + dx * s, y0 as f32 + dy * s, x0 as f32 + dx * e, y0 as f32 + dy * e, 1.6, with_alpha(ink, 200));
                t += 16.0;
            }
        }
        // who is where: everyone but the player, by the place they are in
        let mut here: HashMap<&str, Vec<(String, u32)>> = HashMap::new();
        for ch in self.script.characters.iter().filter(|ch| ch.id != self.script.player) {
            if let Some(place) = self.vm.where_is(&self.script, &ch.id) {
                here.entry(place).or_default().push((ch.name.clone(), parse_color(&ch.color).unwrap_or(WHITE)));
            }
        }
        let pulse = (self.time * 3.0).sin() * 0.5 + 0.5;
        for (i, p) in spots.iter().enumerate() {
            let (x, y) = map_xy(p.x, p.y);
            let (on, current) = (i == sel, p.place == self.vm.place);
            let (fx, fy) = (x as f32, y as f32);
            if current {
                c.glow(fx, fy, 30.0, GOLD, 0.5 + pulse * 0.3);
            }
            if on {
                c.ellipse_aa(fx, fy, 15.5, 15.5, with_alpha(GOLD, 230));
                c.ellipse_aa(fx, fy, 13.0, 13.0, with_alpha(OUTLINE, 160));
            }
            c.ellipse_aa(fx, fy, 10.0, 10.0, OUTLINE);
            c.ellipse_aa(fx, fy, 8.0, 8.0, if p.open { rgb(176, 52, 40) } else { rgb(132, 122, 106) });
            c.ellipse_aa(fx - 2.5, fy - 2.5, 2.5, 2.5, with_alpha(WHITE, if p.open { 150 } else { 60 }));
            if !p.open {
                padlock(c, x + 12, y - 18, rgb(70, 64, 58));
            }
            if current {
                c.rect_blend(x - 52, y - 34, 104, 14, rgba(36, 24, 14, 210));
                c.text_c(x, y - 31, "YOU ARE HERE", GOLD, 1);
            }
            // the label on a dark plate, to read over any part of the paper
            let label = fit_text(spot_label(p), 24);
            let w = label.chars().count() as i32 * 16 + 12;
            c.rect_blend(x - w / 2, y + 14, w, 24, rgba(36, 24, 14, if p.open { 210 } else { 140 }));
            let col = if on { GOLD } else if p.open { WHITE } else { rgb(178, 170, 160) };
            c.text_c(x, y + 18, &label, col, 2);
            // and who is there, small, underneath
            if let Some(people) = here.get(p.place.as_str()) {
                let width = people.iter().map(|(n, _)| n.chars().count() as i32 * 8 + 8).sum::<i32>() + (people.len() as i32 - 1) * 4;
                let mut tx = x - width / 2;
                for (name, col) in people {
                    let tw = name.chars().count() as i32 * 8 + 8;
                    c.rect_blend(tx, y + 41, tw, 14, rgba(20, 16, 30, 210));
                    c.text_scaled(tx + 4, y + 44, name, *col, 1);
                    tx += tw + 4;
                }
            }
        }
        // the footer: the picked place, how far it is, and why it is locked
        let (soft, bad) = (rgb(150, 160, 220), rgb(255, 170, 120));
        if let Some(p) = spots.get(sel) {
            let mut head = spot_label(p).to_string();
            if p.minutes > 0 && self.script.clock.is_some() {
                head += &format!("  ({} min)", p.minutes);
            }
            c.text_c(W / 2, MAP_TOP + MAP_H + 10, &fit_text(&head, 68), GOLD, 2);
            let (what, col) = if !p.open {
                (if p.note.is_empty() { "Locked: it cannot be reached yet.".to_string() } else { p.note.clone() }, bad)
            } else if p.place == self.vm.place {
                ("You are here.".to_string(), WHITE)
            } else {
                let people = here.get(p.place.as_str()).map_or(String::new(), |ps| format!("   Here now: {}", ps.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")));
                (format!("Enter / click: go there{}", people), WHITE)
            };
            c.text_c(W / 2, MAP_TOP + MAP_H + 36, &fit_text(&what, 70), col, 2);
        }
        let hint = if roaming { "Arrows / mouse: pick a place   Enter: go   M / Esc: close" } else { "Arrows / mouse: pick a place   Enter / click: go" };
        c.text_c(W / 2, H - 24, hint, soft, 2);
    }
}

// ------------------------------------------------- cutscenes and the presentation blocks

impl Game {
    /// The camera's view of the painting now: its top left corner (pixels) and zoom.
    fn camera_view(&self) -> (f32, f32, f32) {
        let [x, y, zoom] = self.staging.camera.map(|e| e.now());
        let zoom = zoom.clamp(1.0, 20.0);
        let (vw, vh) = (W as f32 / zoom, H as f32 / zoom);
        // (the view stays on the painting, however near its edge the point is)
        ((x * W as f32 - vw / 2.0).clamp(0.0, W as f32 - vw), (y * H as f32 - vh / 2.0).clamp(0.0, H as f32 - vh), zoom)
    }

    /// Where a point of the painting (0..1 across and down) is on screen, through the camera.
    fn on_screen(&self, fx: f32, fy: f32) -> (f32, f32) {
        let (left, top, zoom) = self.camera_view();
        ((fx * W as f32 - left) * zoom, (fy * H as f32 - top) * zoom)
    }

    /// How far a shake throws the stage this frame; it dies away as it ends.
    fn shake_offset(&self) -> (i32, i32) {
        let (left, total, strength) = self.staging.shake;
        if left <= 0.0 || total <= 0.0 {
            return (0, 0);
        }
        let a = strength * left / total;
        (((self.time * 71.0).sin() * a).round() as i32, ((self.time * 53.0 + 1.3).cos() * a * 0.7).round() as i32)
    }

    /// Time passes for the camera, the bars, a shake, a fade and walks; and a
    /// cutscene that has just ended takes its bars and camera away with it.
    fn stage_time(&mut self, dt: f32) {
        let playing = self.vm.in_cutscene();
        let st = &mut self.staging;
        if st.in_cutscene && !playing {
            // (a cutscene leaves the picture as it found it, should its last blocks forget to)
            if st.bars.to > 0.0 {
                st.bars.go(0.0, BARS_SECS);
            }
            for (e, whole) in st.camera.iter_mut().zip(WHOLE) {
                if e.to != whole {
                    e.go(whole, CAMERA_BACK_SECS);
                }
            }
        }
        st.in_cutscene = playing;
        for e in st.camera.iter_mut().chain([&mut st.bars, &mut st.veil]) {
            e.t += dt;
        }
        st.shake.0 = (st.shake.0 - dt).max(0.0);
        for w in st.walks.values_mut() {
            w.t += dt;
        }
        st.walks.retain(|_, w| !w.done());
    }

    /// Carry out a camera, shake, letterbox or walk block. None of them holds
    /// the story: the next line is shown while they move.
    fn stage(&mut self, cmd: Cmd) {
        // (a cutscene being skipped gets everything at once)
        let quick = self.staging.skip_depth.is_some();
        let secs = |s: f32| if quick { 0.0 } else { s.max(0.0) };
        match cmd {
            Cmd::Camera { x, y, zoom, secs: s } => {
                let to = [x.clamp(0.0, 1.0), y.clamp(0.0, 1.0), zoom.clamp(1.0, 20.0)];
                for (e, v) in self.staging.camera.iter_mut().zip(to) {
                    e.go(v, secs(s));
                }
            }
            Cmd::Shake { secs: s, strength } => {
                if !quick && s > 0.0 {
                    self.staging.shake = (s, s, strength.max(0.0));
                }
            }
            Cmd::Letterbox(on) => self.staging.bars.go(if on { 1.0 } else { 0.0 }, secs(BARS_SECS)),
            Cmd::Walk { who, slot, secs: s } => {
                let Some(from) = (0..3).find(|i| self.slots[*i].as_ref().map_or(false, |sl| sl.who == who)) else { return };
                if from == slot || slot > 2 {
                    return;
                }
                // whoever stood there takes the walker's place: the two cross
                let walker = self.slots[from].take();
                self.slots[from] = self.slots[slot].take();
                self.slots[slot] = walker;
                let s = secs(s);
                if s > 0.0 {
                    let gap = (from as f32 - slot as f32) * art::SPR_W as f32;
                    self.staging.walks.insert(who, Ease { from: gap, to: 0.0, t: 0.0, secs: s });
                    if let Some(other) = &self.slots[from] {
                        self.staging.walks.insert(other.who.clone(), Ease { from: -gap, to: 0.0, t: 0.0, secs: s });
                    }
                }
            }
            _ => {}
        }
    }

    /// A fade block: the veil comes down (black or white) or lifts ("in").
    /// Whether the story should wait while it does.
    fn veil(&mut self, to: &str, secs: f32) -> bool {
        let secs = if self.staging.skip_depth.is_some() { 0.0 } else { secs.max(0.0) };
        if to == "in" {
            self.staging.veil.go(0.0, secs);
        } else {
            // (from black to white the colour changes at once, and the cover goes on)
            self.staging.veil_col = if to == "white" { WHITE } else { BLACK };
            self.staging.veil.go(1.0, secs);
        }
        secs > 0.0
    }

    /// Be in a new place: its painting, the whole of it, and whoever is due there.
    fn arrive(&mut self, place: String) {
        self.bg = place;
        self.slots = [None, None, None];
        self.dismissed.clear();
        // whoever is in the new place is there as it comes into view
        self.presence_place.clear();
        self.sync_presence();
        self.staging.camera = WHOLE.map(Ease::at);
        self.staging.walks.clear();
    }

    /// While a cutscene is being skipped: a command it passes through at once
    /// (true), or one to carry out as ever (false). Once the story is out of
    /// the cutscene, or at something that needs the player, skipping stops.
    fn skipped(&mut self, cmd: &Cmd) -> bool {
        let Some(depth) = self.staging.skip_depth else { return false };
        if self.vm.calls.len() < depth {
            self.staging.skip_depth = None;
            self.staging.settle();
            return false;
        }
        match cmd {
            // (passed, but kept in the history, so what was skipped can still be read; and, as
            // when a line is read, a cutscene that has become due plays, skipped along with it)
            Cmd::Say { who, text } => {
                self.remember(who, text.clone());
                self.question = (who.clone(), text.clone());
                self.play_due_cutscene();
                true
            }
            // (arriving somewhere is a safe point for a cutscene, skipped or not)
            Cmd::Bg(place) => {
                if *place != self.bg {
                    self.arrive(place.clone());
                    self.play_due_cutscene();
                }
                true
            }
            Cmd::Wait(_) => true,
            Cmd::Choice(_) | Cmd::Card(..) | Cmd::End(..) | Cmd::Travel | Cmd::Explore(_) => {
                self.staging.skip_depth = None;
                self.staging.settle();
                false
            }
            _ => false,
        }
    }

    /// Esc held in a cutscene fills the ring and, after a second, skips the
    /// rest of it; exploring, Esc puts away the item in hand. True when Esc
    /// was used so, or pressed anywhere in a cutscene (it then does not ask
    /// about going back to the title).
    fn take_keys(&mut self, inp: &Input, dt: f32) -> bool {
        let skippable = self.vm.in_cutscene() && matches!(self.mode, Mode::Say { .. } | Mode::Wait { .. });
        if !(skippable && inp.back_held) {
            self.staging.hold = 0.0;
        }
        if skippable {
            if inp.back_held {
                self.staging.hold += dt;
                if self.staging.hold >= SKIP_HOLD {
                    self.staging.hold = 0.0;
                    self.skip_cutscene();
                }
            }
            return inp.back || inp.back_held;
        }
        let put_away = matches!(self.mode, Mode::Explore { .. }) && inp.back && self.exploring.held.take().is_some();
        // (at a choice, a map or a fade inside a cutscene, Esc alone is not a way out either)
        let in_cutscene = self.vm.in_cutscene() && !matches!(self.mode, Mode::Title { .. } | Mode::Ending { .. });
        put_away || (in_cutscene && (inp.back || inp.back_held))
    }

    /// Skip the rest of the cutscene playing: everything it does still
    /// happens, at once, and the story is shown again where it comes back to.
    fn skip_cutscene(&mut self) {
        let depth = self.vm.calls.len();
        if depth == 0 {
            return;
        }
        self.audio.stop_voice();
        self.staging.skip_depth = Some(depth);
        self.staging.read = 0.0;
        self.run();
        self.staging.skip_depth = None;
        self.staging.settle();
    }

    /// The letterbox bars and the veil of a fade, over the stage and under the words.
    fn render_staging(&self, c: &mut Canvas) {
        let bars = (self.staging.bars.now() * BAR_H as f32).round() as i32;
        if bars > 0 {
            c.rect(0, 0, W, bars, BLACK);
            c.rect(0, H - bars, W, bars, BLACK);
        }
        let veil = self.staging.veil.now();
        if veil > 0.0 {
            c.rect_blend(0, 0, W, H, with_alpha(self.staging.veil_col, (veil * 255.0).round() as u32));
        }
    }

    /// In a cutscene: "HOLD ESC: SKIP", with a ring that fills while Esc is held.
    fn render_skip_ring(&self, c: &mut Canvas) {
        if !self.vm.in_cutscene() || self.hide_ui || !matches!(self.mode, Mode::Say { .. } | Mode::Wait { .. }) {
            return;
        }
        let label = "HOLD ESC: SKIP";
        let w = label.len() as i32 * 16;
        let y = 428;
        let x = W - 24 - w;
        let (cx, cy) = (x - 22, y + 7);
        c.rect_blend(x - 42, y - 8, w + 56, 30, rgba(8, 8, 28, 160));
        c.ring(cx, cy, 10, rgb(110, 116, 160));
        let k = (self.staging.hold / SKIP_HOLD).clamp(0.0, 1.0);
        let steps = (k * 40.0) as i32;
        for i in 0..steps {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 / 40.0 * std::f32::consts::TAU;
            c.rect(cx + (a.cos() * 10.0).round() as i32 - 1, cy + (a.sin() * 10.0).round() as i32 - 1, 3, 3, GOLD);
        }
        c.text_sh(x, y, label, if k > 0.0 { GOLD } else { rgb(170, 178, 220) }, 2);
    }
}

// ------------------------------------------------- exploring a place

impl Game {
    /// Whether the player is looking round a place (Tab then picks hotspots,
    /// rather than hiding the text box).
    #[cfg_attr(not(feature = "world3d"), allow(dead_code))]
    pub fn exploring(&self) -> bool {
        matches!(self.mode, Mode::Explore { .. })
    }

    /// Whether anything in a place can still lead on, whatever the player
    /// does there (taking, using and making things, again and again: see
    /// Vm::could_lead_on), since the strip and the workbench can make things
    /// while exploring.
    fn can_lead_on(&self, place: &str) -> bool {
        self.vm.could_lead_on(&self.script, place)
    }

    /// While a place is explored: if nothing there can lead on any more (what
    /// was done there, made or cheated closed the last way on), the story goes
    /// straight on past the Explore block, as when nothing led on to begin
    /// with, saying first what the last click said. Whether it went on.
    fn explore_dead_end(&mut self, say: &str) -> bool {
        let Mode::Explore { place } = &self.mode else { return false };
        // (a cutscene that is due plays first and comes back here; it may open a way on)
        if self.vm.due_cutscene(&self.script).is_some() || self.can_lead_on(&place.clone()) {
            return false;
        }
        self.vm.pc = self.cur_pc + 1;
        self.move_on(say.to_string(), false);
        true
    }

    /// An Explore block: the player looks round the place. False if nothing
    /// there can lead on, now or after anything the player could do there
    /// (the story then goes straight on, as it does played without a window).
    fn begin_explore(&mut self, i: usize, place: String) -> bool {
        if !self.can_lead_on(&place) {
            return false;
        }
        self.cur_pc = i;
        if place != self.bg {
            // the place comes into view first; the block is come to again once it has
            self.vm.pc = i;
            self.fade = Some((0.0, Some(place)));
            return true;
        }
        self.sync_presence();
        self.visited(i);
        self.exploring = Exploring::default();
        self.skip_on = false;
        self.mode = Mode::Explore { place };
        // (like a choice, a good place to come back to)
        self.save_to("auto", true);
        true
    }

    /// The player's items, as the strip shows them: (thing, how many).
    fn inventory(&self) -> Vec<(String, i32)> {
        if self.script.character(&self.script.player).is_none() {
            return Vec::new();
        }
        self.script
            .things
            .iter()
            .filter(|t| t.kind == "item" && !t.hidden)
            .map(|t| (t.id.clone(), self.vm.has(&self.script, &self.script.player, &t.id)))
            .filter(|(_, n)| *n > 0)
            .collect()
    }

    /// What can be clicked in the place, where on screen (x, y, w, h), and its name:
    /// the hotspots (through the camera), the people to talk to, and the items in the strip.
    fn explore_targets(&self, place: &str) -> Vec<(Target, [i32; 4], String)> {
        let mut out = Vec::new();
        for sp in self.vm.spots_here(&self.script, place) {
            let (x0, y0) = self.on_screen(sp.x, sp.y);
            let (x1, y1) = self.on_screen(sp.x + sp.w, sp.y + sp.h);
            let label = if sp.label.is_empty() { sp.id.clone() } else { sp.label.clone() };
            out.push((Target::Spot(sp.id.clone()), [x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32], label));
        }
        let mut tags = 0;
        for (who, _) in self.vm.talkers_here(&self.script, place) {
            let name = self.speaker(&who).0;
            // over their portrait if they are on stage, else a name tag down the right
            let rect = match (0..3).find(|i| self.slots[*i].as_ref().map_or(false, |s| s.who == who)) {
                Some(i) => [72 + i as i32 * art::SPR_W + 88, 70, art::SPR_W - 176, 380],
                None => {
                    tags += 1;
                    [W - 252, 56 + (tags - 1) * 42, 228, 34]
                }
            };
            out.push((Target::Talker(who), rect, if name.is_empty() { "someone".into() } else { name }));
        }
        // (more items than fit are shown a page at a time; the item in hand stays in hand across pages)
        let items = self.inventory();
        let per = strip_page_size(items.len());
        let pages = items.len().div_ceil(per).max(1);
        let page = self.exploring.page % pages;
        for (k, (thing, n)) in items.into_iter().skip(page * per).take(per).enumerate() {
            let label = self.thing_label(&thing);
            out.push((Target::Item(thing), item_rect(k), if n > 1 { format!("{} x{}", label, n) } else { label }));
        }
        if pages > 1 {
            out.push((Target::More, item_rect(ITEMS_FIT - 1), format!("More {}/{}", page + 1, pages)));
        }
        out
    }

    /// What is under the pointer: the strip and the people first (they are
    /// drawn over the painting), then the smallest hotspot there.
    fn explore_hit(targets: &[(Target, [i32; 4], String)], (mx, my): (i32, i32)) -> Option<Target> {
        let inside = |r: &[i32; 4]| mx >= r[0] && my >= r[1] && mx < r[0] + r[2] && my < r[1] + r[3];
        let over = |t: &Target| !matches!(t, Target::Spot(_));
        targets
            .iter()
            .find(|(t, r, _)| over(t) && inside(r))
            .or_else(|| targets.iter().filter(|(t, r, _)| !over(t) && inside(r)).min_by_key(|(_, r, _)| r[2] * r[3]))
            .map(|(t, _, _)| t.clone())
    }

    /// What the label says over a target, with the item in hand in mind.
    fn target_words(&self, t: &Target, label: &str) -> String {
        let held = self.exploring.held.as_deref().map(|h| self.thing_label(h));
        match (t, held) {
            (Target::Talker(_), _) => format!("Talk to {}", label),
            (Target::More, _) => "Next page of items".to_string(),
            (Target::Item(x), Some(h)) if self.exploring.held.as_deref() == Some(x.as_str()) => format!("Put away {}", h),
            (Target::Item(_), Some(h)) => format!("Use {} with {}", h, label),
            (Target::Spot(_), Some(h)) => format!("Use {} on {}", h, label),
            _ => label.to_string(),
        }
    }

    /// The keys and the mouse while a place is explored: the pointer lights
    /// what it is over and a click acts on it; Tab picks the next thing and
    /// Enter acts on it; I takes the next item in hand; a right click (or Esc)
    /// puts it away.
    fn update_explore(&mut self, inp: &Input, dt: f32) {
        // (the workbench or the console may have closed the last way on since the last frame)
        let key = self.vm.state_key();
        if self.exploring.checked != Some(key) {
            self.exploring.checked = Some(key);
            // (a cutscene the change made due plays now, then comes back to the place)
            if self.after_explore_action("") || self.explore_dead_end("") {
                return;
            }
        }
        let Mode::Explore { place } = &self.mode else { return };
        let place = place.clone();
        if let Some((_, t)) = &mut self.exploring.said {
            *t -= dt;
            if *t <= 0.0 {
                self.exploring.said = None;
            }
        }
        let targets = self.explore_targets(&place);
        let under = Game::explore_hit(&targets, inp.mouse);
        if inp.mouse_moved || inp.click {
            self.exploring.focus = under.clone();
            self.exploring.by_mouse = true;
            self.exploring.mouse = inp.mouse;
        }
        // (what was lit may be gone: taken, used up)
        if self.exploring.focus.as_ref().map_or(false, |f| !targets.iter().any(|(t, _, _)| t == f)) {
            self.exploring.focus = None;
        }
        let items = self.inventory();
        if self.exploring.held.as_ref().map_or(false, |h| !items.iter().any(|(t, _)| t == h)) {
            self.exploring.held = None;
        }
        if inp.right_click {
            self.exploring.held = None;
        }
        if inp.ledger && !items.is_empty() {
            let at = self.exploring.held.as_ref().and_then(|h| items.iter().position(|(t, _)| t == h));
            let next = at.map_or(0, |i| i + 1);
            self.exploring.held = items.get(next).map(|(t, _)| t.clone());
            // (the strip turns to the page the item taken in hand is on)
            if next < items.len() {
                self.exploring.page = next / strip_page_size(items.len());
            }
        }
        if (inp.tab || inp.tab_back) && !targets.is_empty() {
            let at = self.exploring.focus.as_ref().and_then(|f| targets.iter().position(|(t, _, _)| t == f));
            let n = targets.len();
            // (Shift+Tab: the one before; from nothing lit, the last)
            let next = if inp.tab_back { at.map_or(n - 1, |i| (i + n - 1) % n) } else { at.map_or(0, |i| (i + 1) % n) };
            self.exploring.focus = Some(targets[next].0.clone());
            self.exploring.by_mouse = false;
        }
        // the arrows light the nearest thing that way
        for (on, dx, dy) in [(inp.left, -1.0, 0.0), (inp.right, 1.0, 0.0), (inp.up, 0.0, -1.0), (inp.down, 0.0, 1.0)] {
            if on && !targets.is_empty() {
                let at = self.exploring.focus.as_ref().and_then(|f| targets.iter().position(|(t, _, _)| t == f));
                let next = at.map_or(0, |i| explore_step(&targets, i, dx, dy));
                self.exploring.focus = Some(targets[next].0.clone());
                self.exploring.by_mouse = false;
            }
        }
        if inp.click {
            self.exploring.said = None;
            match under {
                Some(t) => self.explore_act(&place, t),
                // (a click on nothing puts the item in hand away)
                None => self.exploring.held = None,
            }
        } else if inp.advance {
            match self.exploring.focus.clone() {
                Some(t) => {
                    self.exploring.said = None;
                    self.explore_act(&place, t);
                }
                None => {
                    self.exploring.focus = targets.first().map(|(t, _, _)| t.clone());
                    self.exploring.by_mouse = false;
                }
            }
        }
    }

    /// Click something in the place: a hotspot (with the item in hand, if
    /// any), someone to talk to, or an item (taking it in hand, or using the
    /// one in hand with it).
    fn explore_act(&mut self, place: &str, t: Target) {
        match t {
            Target::Spot(id) => {
                let held = self.exploring.held.clone();
                let out = self.vm.click_spot(&self.script, place, &id, held.as_deref());
                self.dirty = true;
                let changes = std::mem::take(&mut self.vm.changes);
                self.tell_changes(&changes);
                self.collect_goal_news();
                if out.goto.is_some() {
                    self.move_on(out.say, true);
                } else if !self.after_explore_action(&out.say) && !self.explore_dead_end(&out.say) {
                    self.exploring.said = Some((out.say.clone(), 2.5 + out.say.chars().count() as f32 * 0.05));
                }
            }
            Target::Talker(who) => {
                if self.vm.talk_to(&self.script, place, &who).is_some() {
                    self.dirty = true;
                    let name = self.script.character(&who).map_or(who.clone(), |c| c.name.clone());
                    self.decide(self.decision(DecisionKind::Talk, &name));
                    self.move_on(String::new(), true);
                }
            }
            Target::Item(thing) => self.use_item(&thing),
            Target::More => self.exploring.page += 1,
        }
    }

    /// After something done in a place that did not lead on: a cutscene that
    /// has become due plays now (once what was said has been read), and comes
    /// back to the place. Whether one did.
    fn after_explore_action(&mut self, say: &str) -> bool {
        if self.vm.due_cutscene(&self.script).is_none() {
            return false;
        }
        // (back to the Explore block itself, which shows the place again)
        self.vm.pc = self.cur_pc;
        self.move_on(say.to_string(), false);
        true
    }

    /// An item clicked: taken in hand; or, with another in hand, the two put
    /// together if a known recipe uses both ("These don't go together" if none does).
    fn use_item(&mut self, thing: &str) {
        let h = match self.exploring.held.take() {
            None => {
                self.exploring.held = Some(thing.to_string());
                return;
            }
            // (the item in hand clicked again is put away)
            Some(h) if h == thing => return,
            Some(h) => h,
        };
        let say = match self.vm.recipe_combining(&self.script, &h, thing).map(|r| (r.id.clone(), r.label.clone())) {
            None => "These don't go together.".to_string(),
            Some((id, label)) => {
                let player = self.script.player.clone();
                match self.vm.craft(&self.script, &player, &id) {
                    Ok(()) => {
                        self.dirty = true;
                        self.decide(self.decision(DecisionKind::Made, if label.is_empty() { &id } else { &label }));
                        let changes = std::mem::take(&mut self.vm.changes);
                        self.tell_changes(&changes);
                        self.collect_goal_news();
                        let made = format!("Made: {}", label);
                        if self.after_explore_action(&made) || self.explore_dead_end(&made) {
                            return;
                        }
                        made
                    }
                    Err(why) => format!("{}: {}", label, why),
                }
            }
        };
        self.exploring.said = Some((say, 3.0));
    }

    /// Leave the place being explored and go on with the story (from where
    /// the VM now is), saying first what the click said, if anything.
    /// `led`: the click led to another scene (a save then resumes there).
    fn move_on(&mut self, say: String, led: bool) {
        self.exploring = Exploring::default();
        // (what the click said, or what was said before the place was explored, asks nothing)
        self.question = Default::default();
        if say.trim().is_empty() {
            self.run_on();
            return;
        }
        if led {
            self.cur_pc = self.vm.pc;
        }
        // said as a line of narration, read before the story goes on (or a due cutscene plays)
        self.remember(NARRATOR, say.clone());
        self.auto_t = 0.0;
        self.staging.read = 0.0;
        self.say_read = true;
        self.skip_noted = false;
        let lines = wrap(&say, COLS);
        self.mode = Mode::Say { who: NARRATOR.to_string(), pages: lines.chunks(LINES).map(|c| c.to_vec()).collect(), page: 0, shown: 0.0 };
    }

    /// A headless run explores as the VM's own rule does: the first thing that
    /// leads on; if nothing does, the story goes on past the block.
    pub fn auto_explore(&mut self) {
        let Mode::Explore { place } = &self.mode else { return };
        let place = place.clone();
        let led = self.vm.auto_explore(&self.script, &place);
        let changes = std::mem::take(&mut self.vm.changes);
        self.tell_changes(&changes);
        self.collect_goal_news();
        self.exploring = Exploring::default();
        if led.is_none() {
            self.vm.pc = self.cur_pc + 1;
        }
        self.run_on();
    }

    /// The place being explored: marks on its hotspots, the people to talk
    /// to, the inventory strip, what was said, and the label of what is lit.
    fn render_explore(&self, c: &mut Canvas, place: &str) {
        let targets = self.explore_targets(place);
        let lit = self.exploring.focus.as_ref();
        for (t, r, label) in &targets {
            let on = lit == Some(t);
            match t {
                Target::Spot(_) => corners(c, *r, if on { GOLD } else { rgba(236, 240, 255, 130) }, if on { 3 } else { 2 }),
                Target::Talker(who) if self.slots.iter().flatten().any(|s| &s.who == who) => {
                    if on {
                        corners(c, *r, GOLD, 3);
                    }
                }
                Target::Talker(_) => {
                    c.panel(r[0], r[1], r[2], r[3]);
                    c.text_sh(r[0] + 14, r[1] + 9, &fit_text(&format!("Talk: {}", label), 12), if on { GOLD } else { WHITE }, 2);
                }
                Target::Item(_) | Target::More => {}
            }
        }
        let mut bottom = H - 8;
        if self.script.character(&self.script.player).is_some() {
            bottom = STRIP_Y - 8;
            c.panel(24, STRIP_Y, W - 48, STRIP_H);
            let items = self.inventory();
            if items.is_empty() {
                c.text_sh(44, STRIP_Y + 20, "Nothing in your pockets yet.", rgb(150, 160, 220), 2);
            }
            for (t, r, label) in targets.iter().filter(|(t, _, _)| matches!(t, Target::Item(_) | Target::More)) {
                let on = lit == Some(t);
                let Target::Item(thing) = t else {
                    // (the page turner: drawn plainer than an item)
                    c.rect_blend(r[0], r[1], r[2], r[3], rgba(40, 46, 90, if on { 200 } else { 120 }));
                    c.frame(r[0], r[1], r[2], r[3], if on { WHITE } else { rgb(104, 122, 204) });
                    c.text_c(r[0] + r[2] / 2, r[1] + 12, &fit_text(label, 9), rgb(200, 210, 255), 2);
                    continue;
                };
                let held = self.exploring.held.as_deref() == Some(thing.as_str());
                c.rect_blend(r[0], r[1], r[2], r[3], rgba(70, 92, 200, if held { 210 } else if on { 140 } else { 70 }));
                c.frame(r[0], r[1], r[2], r[3], if held { GOLD } else if on { WHITE } else { rgb(104, 122, 204) });
                c.text_c(r[0] + r[2] / 2, r[1] + 12, &fit_text(label, 9), if held { GOLD } else { WHITE }, 2);
            }
        }
        // what the last click said; else how to play
        match &self.exploring.said {
            Some((say, _)) => {
                let lines: Vec<String> = wrap(say, 66).into_iter().take(2).collect();
                let h = 20 + lines.len() as i32 * 26;
                c.panel(24, bottom - h, W - 48, h);
                for (i, line) in lines.iter().enumerate() {
                    c.text_sh(48, bottom - h + 12 + i as i32 * 26, line, WHITE, 2);
                }
            }
            None => {
                let hint = match &self.exploring.held {
                    Some(h) => fit_text(&format!("In hand: {}. Click where to use it.  Esc: put away", self.thing_label(h)), 68),
                    None => "Click: look, take, go   Tab: next   Enter: click   I: items".to_string(),
                };
                let w = hint.chars().count() as i32 * 16 + 24;
                c.rect_blend(W / 2 - w / 2, bottom - 30, w, 28, rgba(8, 8, 28, 160));
                c.text_c(W / 2, bottom - 24, &hint, rgb(200, 210, 255), 2);
            }
        }
        // the label of what is lit: by the pointer, or over what Tab picked
        if let Some((t, r, label)) = targets.iter().find(|(t, _, _)| lit == Some(t)) {
            let words = fit_text(&self.target_words(t, label), 60);
            let w = words.chars().count() as i32 * 16 + 24;
            // (over what Tab picked, or just inside it where the clock would be in the way)
            let (x, y) = if self.exploring.by_mouse {
                (self.exploring.mouse.0 + 18, self.exploring.mouse.1 + 22)
            } else {
                (r[0] + r[2] / 2 - w / 2, if r[1] - 42 < 48 { r[1] + 8 } else { r[1] - 42 })
            };
            let (x, y) = (x.clamp(8, W - w - 8), y.clamp(8, H - 44));
            c.panel(x, y, w, 36);
            c.text_sh(x + 12, y + 10, &words, GOLD, 2);
        }
    }
}

impl Drop for Game {
    /// However the game ends (a closed window, a 3D presenter shutting
    /// down), what was played since the last save is kept in the auto slot.
    fn drop(&mut self) {
        self.on_close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::Doc;

    const STORY: &str = "title Test Story | A subtitle
clock 07:00 | 1
character q | Quince | #aac8e6 | q
var heat | Suspicion | 0 | meter=4 bad
item key | Brass key | 0

*start
card One | The first
bg pantry
q: Hello there.
n: A second line.
choice
- Go on => next
- Stop => stop

*next
q: You went on.
q: And on.
if event.alarm == 1 goto stop
end Done | Fine.

*stop
end Stopped | Halted.
";

    fn game(text: &str) -> Game {
        let (doc, errors) = Doc::parse(text);
        assert!(errors.is_empty(), "{:?}", errors);
        Game::new(Script::compile(&doc), None, Audio::new(None, false))
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bsas-game-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Let fades, cards and the typewriter finish.
    fn settle(g: &mut Game) {
        for _ in 0..3 {
            g.update(&Input::default(), 5.0);
        }
    }

    fn press(g: &mut Game, inp: Input) {
        g.update(&inp, 0.0);
    }

    fn advance(g: &mut Game) {
        press(g, Input { advance: true, ..Input::default() });
        settle(g);
    }

    /// F9, saying yes if it asks first (there is play since the last save).
    fn quick_load(g: &mut Game) {
        press(g, Input { load: true, ..Input::default() });
        if g.confirm.as_ref().map_or(false, |c| matches!(c.yes, ConfirmAction::Load(_))) {
            press(g, Input { yes: true, ..Input::default() });
        }
    }

    /// The words on screen, if a line is being said.
    fn line(g: &Game) -> Option<String> {
        match &g.mode {
            Mode::Say { pages, .. } => Some(pages.concat().join(" ")),
            _ => None,
        }
    }

    /// From a new game to the first line ("Hello there.").
    fn begun(g: &mut Game) {
        g.new_game();
        settle(g);
        advance(g); // past the card
        assert_eq!(line(g).as_deref(), Some("Hello there."));
    }

    #[test]
    fn settings_survive_a_round_trip_and_bad_values_keep_defaults() {
        let s = Settings { speed: 3, auto: true, auto_delay: 2.5, music: 4, voice: 7, muted: true, fullscreen: true, skip_all: true, box_alpha: 4, seen_help: true };
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(Settings::from_text("speed=warp\nmusic=99\nauto_delay=nan\nnonsense\n"), Settings { music: 10, ..Settings::default() });
        assert!(Settings::default().cps() == 48.0 && s.cps().is_infinite());
    }

    #[test]
    fn settings_are_written_when_the_screen_closes_and_read_back() {
        let dir = temp("settings");
        let file = dir.join("settings.txt");
        let mut g = game(STORY);
        g.set_settings_file(file.clone());
        press(&mut g, Input { settings: true, ..Input::default() });
        assert!(g.menu_open());
        press(&mut g, Input { right: true, ..Input::default() }); // text speed: fast
        press(&mut g, Input { down: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() }); // auto-advance on
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(!g.menu_open());
        let mut again = game(STORY);
        again.set_settings_file(file);
        assert_eq!((again.settings.speed, again.settings.auto), (2, true));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_preset_starts_the_run_in_the_chosen_state() {
        let mut g = game(STORY);
        let sets = vec![("heat".to_string(), 3), ("event.alarm".to_string(), 1), ("q.key".to_string(), 2), ("nope".to_string(), 1)];
        let has = vec![("q".to_string(), "key".to_string(), 5), ("z".to_string(), "key".to_string(), 1), ("q".to_string(), "hat".to_string(), 1)];
        let unused = g.set_preset(&sets, Some("21:15"), &has, None);
        assert_eq!(unused.len(), 3, "{:?}", unused);
        g.start_at("next");
        settle(&mut g);
        assert_eq!(g.var("heat"), 3);
        assert!(g.vm.events.contains("alarm"));
        assert_eq!(g.vm.clock, 21 * 60 + 15);
        assert_eq!(g.vm.has(&g.script, "q", "key"), 5);
        // with the alarm on, "next" ends early
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.ending_title(), Some("Stopped"));
        // a story without a clock says so rather than pretending
        let mut plain = game(&STORY.replace("clock 07:00 | 1\n", ""));
        assert_eq!(plain.set_preset(&[], Some("08:00"), &[], None).len(), 1);
    }

    #[test]
    fn saves_go_to_slots_and_come_back() {
        let dir = temp("slots");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        // the chapter card was saved by itself
        assert!(dir.join("auto.sav").is_file());
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A second line."));
        press(&mut g, Input { save: true, ..Input::default() });
        assert!(dir.join("quick.sav").is_file() && !g.dirty);
        advance(&mut g);
        // before a choice the game saves by itself too
        assert_eq!(g.kind(), "choice");
        let auto = std::fs::read_to_string(dir.join("auto.sav")).unwrap();
        assert!(auto.contains("label=start") && auto.contains("story=Test Story"));
        g.pick(0);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("You went on."));
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A second line."));
        // the slot screen loads the auto save (at the choice)
        press(&mut g, Input { load_menu: true, ..Input::default() });
        assert!(g.menu_open());
        while !matches!(g.menu, Some(Menu::Slots { sel: 0, .. })) {
            press(&mut g, Input { up: true, ..Input::default() });
        }
        press(&mut g, Input { advance: true, ..Input::default() });
        settle(&mut g);
        assert_eq!(g.kind(), "choice");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn goals_run_during_play_bring_people_on_stage_and_are_saved() {
        let story = "title Goals
clock 07:00 | 1
character q | Quince | #aac8e6 | q
character c | Cook | #ffb070 | c
item key | Key | 0
holds c | key 1
goal q fetch | Fetch the key
step q fetch | wait 2
step q fetch | go pantry
step q fetch | take key 1 from c
step q fetch | wait 30
goal c stay | Stay put | hidden
step c stay | go pantry
step c stay | wait 1000

*start
bg pantry
n: One.
n: Two.
n: Three.
n: Four.
n: Five.
end Done | .
";
        let dir = temp("goals");
        let mut g = game(story);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        let on_stage = |g: &Game| g.slots.iter().flatten().map(|s| s.who.clone()).collect::<Vec<_>>();
        assert_eq!((line(&g).as_deref(), on_stage(&g)), (Some("One."), vec!["c".to_string()]), "Cook's goal has her in the pantry from the start");
        advance(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Three."));
        assert!(on_stage(&g).contains(&"q".to_string()), "Quince's goal brings him in");
        advance(&mut g);
        assert_eq!(g.vm.has(&g.script, "q", "key"), 1);
        press(&mut g, Input { save: true, ..Input::default() });
        let saved = std::fs::read_to_string(dir.join("quick.sav")).unwrap();
        assert!(saved.contains("goals_begun=1") && saved.contains("goal.q.fetch=0 1 3 30 -"), "{}", saved);
        let before = g.vm.goal_state(&g.script, "q", "fetch");
        advance(&mut g);
        assert_ne!(g.vm.goal_state(&g.script, "q", "fetch"), before);
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Four."));
        assert_eq!(g.vm.goal_state(&g.script, "q", "fetch"), before);
        assert!(g.vm.goals_begun);
        assert!(g.goal_log.iter().any(|l| l == "07:00 q fetch taken"), "{:?}", g.goal_log);
        // a test run can start with a goal already ended
        let mut g = game(story);
        assert!(g.set_preset(&[("goal.q.fetch".to_string(), 1), ("goal.q.nope".to_string(), 1)], None, &[], None).len() == 1);
        g.new_game();
        settle(&mut g);
        assert_eq!((g.vm.goal_status(&g.script, "q", "fetch"), g.vm.has(&g.script, "q", "key")), (1, 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_players_quests_and_the_map_run_during_play_and_are_saved() {
        let dir = temp("adventure");
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        // (the quest is taken up as the story moves past the event that starts it)
        advance(&mut g);
        assert_eq!(g.vm.quest_status("find"), 1);
        assert!(g.goal_log.iter().any(|l| l.ends_with("quest_taken find")), "{:?}", g.goal_log);
        press(&mut g, Input { save: true, ..Input::default() });
        let saved = std::fs::read_to_string(dir.join("quick.sav")).unwrap();
        assert!(saved.contains("var.quest.find=1") && saved.contains("quest_due.find=1080"), "{}", saved);
        // a Travel block stops on the map, the first place open picked; Enter goes there
        advance(&mut g);
        assert_eq!(g.kind(), "map");
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Looking for something? Have a look round."));
        assert_eq!(g.vm.value(&g.script, "visited.pantry"), 1);
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!((g.vm.quest_status("find"), g.vm.quest_due.get("find").copied(), g.vm.value(&g.script, "visited.pantry")), (1, Some(1080), 0));
        for _ in 0..20 {
            if g.ending_title().is_some() {
                break;
            }
            if matches!(g.mode, Mode::Choice { .. }) {
                g.pick(0);
                settle(&mut g);
            } else if g.exploring() {
                // (the pantry is explored as a headless run explores it)
                g.auto_explore();
                settle(&mut g);
            } else {
                advance(&mut g);
            }
        }
        assert_eq!(g.ending_title(), Some("Thanks"));
        assert_eq!((g.vm.quest_status("find"), g.vm.quest_status("ball")), (2, 2));
        // the run's stats: the quests that ended, where the map went and the cutscene seen
        let st = g.stats.clone();
        assert_eq!((st.quests_done, st.quests_failed), (2, 0));
        assert_eq!(st.places.iter().cloned().collect::<Vec<_>>(), ["ballroom", "pantry"]);
        assert_eq!(st.cutscenes.iter().cloned().collect::<Vec<_>>(), ["bell"]);
        assert_eq!(Stats::from_pairs(&save_pairs(&st.to_text("stat.")), "stat."), st);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The example adventure, begun, at the line after the event that opens the map to roaming.
    fn adventure() -> Game {
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("The map of the house is yours now: M opens it."));
        g
    }

    /// Where a place's marker is on screen, for the mouse.
    fn marker(g: &Game, place: &str) -> (i32, i32) {
        let p = g.vm.map_places(&g.script).into_iter().find(|p| p.place == place).unwrap();
        map_xy(p.x, p.y)
    }

    fn picked(g: &Game) -> Option<String> {
        let sel = match (&g.mode, &g.menu) {
            (_, Some(Menu::Map { sel })) | (Mode::Map { sel }, _) => *sel,
            _ => return None,
        };
        g.vm.map_places(&g.script).get(sel).map(|p| p.place.clone())
    }

    #[test]
    fn a_travel_block_stops_on_the_map_until_an_open_place_is_picked() {
        let dir = temp("travel");
        let mut g = adventure();
        g.set_save_dir(dir.clone(), None);
        advance(&mut g);
        assert_eq!((g.kind(), picked(&g).as_deref()), ("map", Some("pantry")), "the first place open is picked");
        // the arrows go to the nearest place that way: right to the study, up to the ballroom
        press(&mut g, Input { right: true, ..Input::default() });
        assert_eq!(picked(&g).as_deref(), Some("study"));
        press(&mut g, Input { up: true, ..Input::default() });
        assert_eq!(picked(&g).as_deref(), Some("ballroom"));
        press(&mut g, Input { up: true, ..Input::default() });
        assert_eq!(picked(&g).as_deref(), Some("ballroom"), "nothing further that way: the pick stays");
        // the ballroom is locked: Enter says why and the map stays
        press(&mut g, Input { advance: true, ..Input::default() });
        assert_eq!((g.kind(), g.note.as_ref().map(|n| n.0.as_str())), ("map", Some("Locked: you need the brass key.")));
        // a save made at the map comes back to it
        press(&mut g, Input { save: true, ..Input::default() });
        assert!(dir.join("quick.sav").is_file(), "the map is a place to save");
        // the mouse picks, and a click goes: the journey takes its time and is counted
        let clock = g.vm.clock;
        let at = marker(&g, "study");
        press(&mut g, Input { mouse: at, mouse_moved: true, ..Input::default() });
        assert_eq!(picked(&g).as_deref(), Some("study"));
        press(&mut g, Input { mouse: at, click: true, ..Input::default() });
        settle(&mut g);
        assert!(line(&g).unwrap().starts_with("A sewing basket"));
        assert_eq!((g.vm.clock - clock, g.vm.value(&g.script, "visited.study"), g.vm.place.as_str()), (5, 1, "study"));
        assert!(g.stats.places.contains("study"));
        assert!(g.backlog.iter().any(|(w, t)| w == CHOSE && t == "went to: The study"));
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!((g.kind(), g.vm.value(&g.script, "visited.study")), ("map", 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_map_opens_with_m_only_while_the_story_allows_roaming() {
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.new_game();
        settle(&mut g);
        // before the event that allows it, M says so and nothing opens
        press(&mut g, Input { map: true, mute: true, ..Input::default() });
        assert!(g.menu.is_none());
        assert_eq!(g.note.as_ref().map(|n| n.0.as_str()), Some("The map cannot be used just now"));
        let mut g = adventure();
        press(&mut g, Input { map: true, mute: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Map { .. })) && !g.settings.muted, "in a story with a map, M is the map's key");
        // M (or Esc) closes it again, and the line is still there
        press(&mut g, Input { map: true, ..Input::default() });
        assert!(g.menu.is_none());
        press(&mut g, Input { map: true, ..Input::default() });
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(g.menu.is_none() && g.confirm.is_none());
        assert_eq!(line(&g).as_deref(), Some("The map of the house is yours now: M opens it."));
        // roaming leaves the scene for the place picked
        press(&mut g, Input { map: true, ..Input::default() });
        press(&mut g, Input { right: true, ..Input::default() });
        assert_eq!(picked(&g).as_deref(), Some("study"));
        advance(&mut g);
        assert!(g.menu.is_none());
        assert!(line(&g).unwrap().starts_with("A sewing basket"));
        // ... and opens on the place the story is in
        press(&mut g, Input { map: true, ..Input::default() });
        assert_eq!(picked(&g).as_deref(), Some("study"));
        press(&mut g, Input { back: true, ..Input::default() });
        // never during a cutscene, nor at a Travel block (the map is already open)
        g.vm.calls.push(crate::script::Call { label: "bell".into(), scene: "bell".into(), back: g.vm.pc });
        press(&mut g, Input { map: true, ..Input::default() });
        assert_eq!((g.menu.is_none(), g.note.as_ref().map(|n| n.0.as_str())), (true, Some("Not during a cutscene")));
        g.vm.calls.clear();
        advance(&mut g);
        assert_eq!(g.kind(), "map");
        press(&mut g, Input { map: true, ..Input::default() });
        assert!(g.menu.is_none());
        // a story without a map keeps M for the sound, and opens nothing
        let mut g = game(STORY);
        begun(&mut g);
        press(&mut g, Input { map: true, mute: true, ..Input::default() });
        assert!(g.menu.is_none() && g.note.is_none());
    }

    #[test]
    fn things_are_made_on_the_crafting_screen_from_what_the_player_holds() {
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.set_preset(&[("event.heard".to_string(), 1)], None, &[], None);
        g.start_at("study_visit");
        settle(&mut g);
        assert_eq!(g.vm.place, "study");
        press(&mut g, Input { craft: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Craft { sel: 0, .. })));
        let names = |g: &Game| g.known_recipes().iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(names(&g), ["disguise", "pie"]);
        let clock = g.vm.clock;
        press(&mut g, Input { advance: true, ..Input::default() });
        let said = |g: &Game| match &g.menu {
            Some(Menu::Craft { said, .. }) => said.clone(),
            _ => None,
        };
        assert_eq!(said(&g), Some(("Made: A disguise".to_string(), true)));
        assert_eq!((g.vm.has(&g.script, "p", "disguise"), g.vm.has(&g.script, "p", "cloth"), g.vm.has(&g.script, "p", "needle")), (1, 0, 1));
        assert_eq!((g.vm.clock - clock, g.vm.var("crafted.disguise"), g.stats.crafted), (30, 1, 1));
        assert!(g.vm.objective_met("find", "dress"), "the quest's objective is ticked off");
        assert!(g.toasts.iter().any(|t| t.0 == "Peregrine made: A disguise"), "{:?}", g.toasts);
        // again: there is not enough left, and it says what is missing
        advance(&mut g);
        assert_eq!(said(&g), Some(("Cannot make it: needs 2 more cloth".to_string(), false)));
        // the pie is made in the pantry
        press(&mut g, Input { down: true, ..Input::default() });
        advance(&mut g);
        assert_eq!(said(&g), Some(("Cannot make it: must be at the pantry".to_string(), false)));
        // the mouse picks a row, and the button makes it
        press(&mut g, Input { mouse: (200, CRAFT_TOP + 10), mouse_moved: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Craft { sel: 0, .. })));
        let (bx, by, ..) = CRAFT_BUTTON;
        press(&mut g, Input { mouse: (bx + 10, by + 10), click: true, ..Input::default() });
        assert_eq!(said(&g), Some(("Cannot make it: needs 2 more cloth".to_string(), false)));
        // C closes it; an unknown recipe is not listed
        press(&mut g, Input { craft: true, ..Input::default() });
        assert!(g.menu.is_none());
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.start_at("study_visit");
        settle(&mut g);
        assert_eq!(names(&g), ["pie"]);
        // a story with no recipes leaves C alone
        let mut g = game(STORY);
        begun(&mut g);
        press(&mut g, Input { craft: true, ..Input::default() });
        assert!(g.menu.is_none());
    }

    #[test]
    fn the_journal_has_a_page_of_quests_and_one_of_others_goals() {
        let mut g = adventure();
        press(&mut g, Input { journal: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Journal { tab: 0, .. })), "the player's quests come first");
        let page = |g: &Game, tab: usize| g.journal_page(tab).into_iter().map(|(_, t, _, tick)| (t, tick)).collect::<Vec<_>>();
        let quests = page(&g, 0);
        let texts: Vec<&str> = quests.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(texts[..2], ["UNDER WAY", "Find the brass key - by 18:00"]);
        assert!(quests.contains(&("Search the pantry".to_string(), Some(false))));
        assert!(quests.contains(&("Sew a disguise for the ball (optional)".to_string(), Some(false))));
        assert!(!texts.contains(&"Find the key in the pantry"), "it comes after the search: hidden until then");
        assert!(texts.contains(&"Go to the ball") && !texts.contains(&"NOT YET TAKEN UP"));
        // Right goes to the other page: what the characters are up to
        press(&mut g, Input { right: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Journal { tab: 1, .. })));
        assert_eq!(page(&g, 1).len(), g.journal_lines().len());
        // a click on a tab changes page (and does not close the journal)
        let tab0 = (journal_tab_x(0) + 20, TAB_Y + 10);
        press(&mut g, Input { mouse: tab0, click: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Journal { tab: 0, .. })));
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(g.menu.is_none());
        // once the pantry is searched, that objective is ticked and the next one shows
        advance(&mut g);
        advance(&mut g);
        let quests = page(&g, 0);
        assert!(quests.contains(&("Search the pantry".to_string(), Some(true))));
        assert!(quests.contains(&("Find the key in the pantry".to_string(), Some(false))));
        assert_eq!(page(&g, 1)[..2], [("Cook".to_string(), None), ("Bake a pie - pursuing".to_string(), None)]);
        // ended quests move down; one not yet taken up is listed unless hidden
        g.vm.finish_quest(&g.script, "ball", false);
        g.collect_goal_news();
        let texts: Vec<String> = page(&g, 0).into_iter().map(|(t, _)| t).collect();
        assert!(texts.iter().position(|t| t == "FAILED") > texts.iter().position(|t| t == "UNDER WAY"));
        assert_eq!(g.stats.quests_failed, 1);
        assert!(g.toasts.iter().any(|t| t.0 == "Quest failed: Go to the ball"));
        let mut fresh = game(include_str!("../assets/example_adventure.txt"));
        fresh.new_game();
        settle(&mut fresh);
        assert_eq!(page(&fresh, 0).into_iter().map(|(t, _)| t).collect::<Vec<_>>()[..2], ["NOT YET TAKEN UP".to_string(), "Find the brass key".to_string()]);
        // a story with no quests keeps the one page of goals
        let mut g = game(CHEATS);
        g.new_game();
        settle(&mut g);
        press(&mut g, Input { journal: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Journal { tab: 1, .. })));
        press(&mut g, Input { right: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Journal { tab: 1, .. })));
    }

    #[test]
    fn a_cutscene_plays_at_a_safe_point_comes_back_and_is_saved_while_playing() {
        let story = "title Bells
var heat | Heat

*start
n: One.
add heat 1
n: Two.
n: Three.
end Done | .

*bell
cutscene heat >= 1
letterbox on
n: A bell.
n: Another bell.
letterbox off
";
        let dir = temp("cutscene");
        let mut g = game(story);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("One."));
        advance(&mut g);
        // (the heat rises as the story moves past it, and the bell is due after the next line)
        assert_eq!(line(&g).as_deref(), Some("Two."));
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A bell."));
        assert!(g.vm.in_cutscene());
        press(&mut g, Input { save: true, ..Input::default() });
        let saved = std::fs::read_to_string(dir.join("quick.sav")).unwrap();
        assert!(saved.contains("call=bell|bell|start|3") && saved.contains("var.seen.bell=1"), "{}", saved);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Three."), "back where the story was, not on past the cutscene");
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A bell."));
        advance(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Three."));
        advance(&mut g);
        assert_eq!(g.ending_title(), Some("Done"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_cutscene_that_just_ended_does_not_play_again_after_a_load() {
        let story = "title Bells
var heat | Heat

*start
set heat 1
n: Two.
choice
- Go => gone

*gone
n: Gone.
end Done | .

*hot
cutscene heat >= 1 | every
n: Hot.
";
        let dir = temp("quiet");
        let mut g = game(story);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Two."));
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Hot."));
        advance(&mut g);
        assert!(matches!(g.mode, Mode::Choice { .. }));
        press(&mut g, Input { save: true, ..Input::default() });
        let saved = std::fs::read_to_string(dir.join("quick.sav")).unwrap();
        assert!(saved.contains("quiet=hot"), "{}", saved);
        quick_load(&mut g);
        settle(&mut g);
        assert!(matches!(g.mode, Mode::Choice { .. }));
        g.pick(0);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Gone."), "the cutscene that just ended is not played again");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_save_outlives_an_edit_to_the_story() {
        let dir = temp("edited");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        advance(&mut g);
        advance(&mut g);
        g.pick(0);
        settle(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("And on."));
        press(&mut g, Input { save: true, ..Input::default() });
        drop(g);
        // lines added before it, in its own scene and in an earlier one
        let edited = STORY.replace("q: Hello there.\n", "q: Hello there.\nq: A new line.\n").replace("*next\n", "*next\nq: Something new first.\n");
        let mut g = game(&edited);
        g.set_save_dir(dir.clone(), None);
        quick_load(&mut g);
        assert!(g.note.as_ref().map_or(false, |n| n.0.contains("Story changed")), "{:?}", g.note);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("And on."));
        // another story will not take it
        let mut other = game(&edited.replace("title Test Story", "title Another"));
        other.set_save_dir(dir.clone(), None);
        press(&mut other, Input { load: true, ..Input::default() });
        assert_eq!(other.kind(), "title");
        assert!(other.note.as_ref().map_or(false, |n| n.0.contains("another story")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn resuming_an_edited_story_never_repeats_a_change() {
        // the saved line is reworded and a line put before it: the save resumes as far into the
        // scene as before, but at a line, so "add heat 1" (already in the save) is not done again
        let dir = temp("offset");
        let story = "title Offset\ncharacter q | Quince | #ffffff\nvar heat | Suspicion | 0\n*start\nn: one\nadd heat 1\nn: two\nn: three\nend Done | Fine.\n";
        let mut g = game(story);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!((line(&g).as_deref(), g.var("heat")), (Some("two"), 1));
        press(&mut g, Input { save: true, ..Input::default() });
        drop(g);
        let edited = story.replace("n: one\n", "n: zero\nn: one\n").replace("n: two", "n: two, reworded");
        let mut g = game(&edited);
        g.set_save_dir(dir.clone(), None);
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!(g.var("heat"), 1, "the change is not made twice");
        assert!(matches!(line(&g).as_deref(), Some("two, reworded") | Some("three")), "{:?}", line(&g));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn closing_the_window_mid_fade_or_on_the_settings_screen_keeps_everything() {
        let dir = temp("fade");
        let story = "title Fade\ncharacter q | Quince | #ffffff\n*start\nbg pantry\nq: Hi.\nchoice\n- Go => next\n*next\nq: Two.\nq: Three.\nbg axis\nq: Four.\nend Done | Fine.\n";
        let mut g = game(story);
        g.set_save_dir(dir.clone(), None);
        let settings = dir.join("settings.txt");
        g.set_settings_file(settings.clone());
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        g.pick(0);
        settle(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Three."));
        // into the fade to the next place, then the window closes
        press(&mut g, Input { advance: true, ..Input::default() });
        g.update(&Input::default(), 0.1);
        assert_eq!(g.kind(), "run");
        // (and a setting changed but its screen never closed)
        g.settings.music = 3;
        g.on_close();
        let auto = std::fs::read_to_string(dir.join("auto.sav")).unwrap();
        assert!(auto.contains("label=next") && auto.contains("offset=2"), "the save is at the change of place, after 'Three.': {}", auto);
        assert!(std::fs::read_to_string(&settings).unwrap().contains("music=3"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_old_save_file_still_loads() {
        let dir = temp("legacy");
        std::fs::create_dir_all(&dir).unwrap();
        let legacy = dir.join("old.sav");
        let mut g = game(STORY);
        // where "And on." is, as an old save would have it: no story, no scene
        let pc = (0..g.script.cmds.len()).find(|i| matches!(&g.script.cmds[*i], Cmd::Say { text, .. } if text == "And on.")).unwrap();
        std::fs::write(&legacy, format!("pc={}\nbg=pantry\nmusic=\nvar.heat=2\nclock=480\n", pc)).unwrap();
        g.set_save_dir(dir.join("saves"), Some(legacy));
        assert!(g.has_save());
        press(&mut g, Input { down: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() }); // Continue
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("And on."));
        assert_eq!(g.var("heat"), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn leaving_with_unsaved_progress_asks_first() {
        let dir = temp("confirm");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        assert!(g.dirty);
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(g.confirm.is_some() && g.kind() == "say");
        // everything else waits for the answer
        press(&mut g, Input { save: true, ..Input::default() });
        press(&mut g, Input { no: true, ..Input::default() });
        assert!(g.confirm.is_none() && g.kind() == "say" && g.dirty);
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { yes: true, ..Input::default() });
        assert_eq!(g.kind(), "title");
        // at a choice just auto-saved there is nothing to lose
        begun(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert!(g.kind() == "choice" && !g.dirty);
        press(&mut g, Input { back: true, ..Input::default() });
        assert_eq!(g.kind(), "title");
        // and closing the window keeps what was played in the auto slot
        begun(&mut g);
        advance(&mut g);
        g.on_close();
        let auto = std::fs::read_to_string(dir.join("auto.sav")).unwrap();
        assert!(auto.contains("offset=3"), "{}", auto);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_history_keeps_lines_and_choices() {
        let mut g = game(STORY);
        begun(&mut g);
        advance(&mut g);
        advance(&mut g);
        g.pick(1);
        settle(&mut g);
        let kept: Vec<String> = g.backlog.iter().map(|(w, t)| format!("{}:{}", w, t)).collect();
        assert_eq!(kept, ["q:Hello there.", "n:A second line.", ">:chose: Stop"]);
        // (open from an ending too, to read back)
        press(&mut g, Input { history: true, ..Input::default() });
        assert_eq!(g.history, Some(0));
        press(&mut g, Input { scroll: 1, ..Input::default() });
        press(&mut g, Input { up: true, ..Input::default() });
        press(&mut g, Input { up: true, ..Input::default() }); // (no further back than the oldest)
        assert_eq!(g.history, Some(2));
        press(&mut g, Input { advance: true, ..Input::default() }); // hear it again: no sound here, no harm
        for _ in 0..3 {
            press(&mut g, Input { down: true, ..Input::default() });
        }
        assert_eq!(g.history, None);
        // the history is capped
        for i in 0..BACKLOG + 5 {
            g.remember("q", format!("line {}", i));
        }
        assert_eq!(g.backlog.len(), BACKLOG);
    }

    #[test]
    fn skipping_stops_at_text_not_read_before() {
        let dir = temp("skip");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        // read the first line only, then start again
        g.to_title();
        assert!(dir.join(READ_FILE).is_file());
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        let hold = Input { skip: true, ..Input::default() };
        for _ in 0..20 {
            g.update(&hold, 0.1);
        }
        assert_eq!(line(&g).as_deref(), Some("A second line."));
        assert!(g.note.as_ref().map_or(false, |n| n.0.contains("skip stopped")));
        // skip all goes on to the choice, and never past it
        g.settings.skip_all = true;
        press(&mut g, Input { skip_toggle: true, ..Input::default() });
        for _ in 0..20 {
            g.update(&Input::default(), 0.1);
        }
        assert_eq!(g.kind(), "choice");
        assert!(!g.skip_on);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hiding_the_text_box_holds_the_story_and_auto_advance_moves_it() {
        let mut g = game(STORY);
        begun(&mut g);
        press(&mut g, Input { advance: true, hide: true, ..Input::default() });
        assert_eq!(line(&g).as_deref(), Some("Hello there."));
        // auto-advance: a finished page moves on by itself after a while
        g.settings.auto = true;
        g.update(&Input::default(), 0.5);
        assert_eq!(line(&g).as_deref(), Some("Hello there."));
        for _ in 0..10 {
            g.update(&Input::default(), 0.5);
        }
        assert_eq!(g.kind(), "choice");
    }

    /// A story with goals (one hidden), a hidden property and thing, and a cheat code.
    const CHEATS: &str = "title Cheats
clock 07:00 | 1
character q | Quince | #aac8e6 | q
character p | Pip | #ffb070 | p
var favor | Favor | 0
var secret | Secret | 0 | hidden
item key | Brass key | 0
item map | Old map | 0 | hidden
goal q find | Find the brass key
step q find | note Quince was seen in the pantry.
step q find | wait 30
goal q plot | A secret plot | hidden
step q plot | note Shh.
step q plot | wait 500
cheat ROSEBUD | All the keys | grant key 5 to p | add favor 3

*start
bg pantry
n: One.
n: Two.
n: Three.
end Done | Fine.

*other
n: Elsewhere.
end Other | Away.
";

    /// Type a line into the open console and press Enter.
    fn type_in(g: &mut Game, text: &str) {
        press(g, Input { text: text.to_string(), submit: true, ..Input::default() });
    }

    #[test]
    fn loading_a_cheated_save_keeps_it_cheated_and_counts_the_run_once() {
        let dir = temp("cheatload");
        let story = STORY.replace("*start\n", "cheat ROSEBUD | Keys | add heat 1\n\n*start\n");
        let mut g = game(&story);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "choice");
        press(&mut g, Input { console: true, ..Input::default() });
        type_in(&mut g, "rosebud");
        press(&mut g, Input { console: true, ..Input::default() });
        press(&mut g, Input { save: true, ..Input::default() });
        assert!(std::fs::read_to_string(dir.join("quick.sav")).unwrap().contains("stat.cheated=1"));
        // a clean new run, then the cheated save is loaded: it resumes at the choice, which auto-saves
        begun(&mut g);
        assert!(!g.stats.cheated);
        quick_load(&mut g);
        settle(&mut g);
        assert!(g.stats.cheated);
        assert!(std::fs::read_to_string(dir.join("auto.sav")).unwrap().contains("stat.cheated=1"), "the auto-save made on loading holds the loaded run's numbers");
        // loading it again and again and cheating each time is still one cheated run
        for _ in 0..3 {
            quick_load(&mut g);
            settle(&mut g);
            press(&mut g, Input { console: true, ..Input::default() });
            type_in(&mut g, "rosebud");
            press(&mut g, Input { console: true, ..Input::default() });
        }
        assert!(g.lifetime.cheated_runs <= g.lifetime.runs, "{} of {}", g.lifetime.cheated_runs, g.lifetime.runs);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reveal_goto_and_the_ledger_leave_nothing_stuck() {
        // a story with properties and no things: the ledger has rows only while "reveal" holds
        let mut g = game("title Plain\ncharacter q | Quince | #ffffff\nvar heat | Heat | 0\n*start\nbg pantry\nq: One.\nbg axis\nq: Two.\nend Done | Fine.\n*other\nq: Elsewhere.\nend Other | Away.\n");
        g.new_game();
        settle(&mut g);
        press(&mut g, Input { console: true, ..Input::default() });
        type_in(&mut g, "reveal");
        press(&mut g, Input { console: true, ..Input::default() });
        press(&mut g, Input { ledger: true, ..Input::default() });
        assert!(g.ledger);
        g.new_game();
        settle(&mut g);
        assert!(!g.ledger, "a new run without reveal closes a ledger with nothing in it");
        // and I closes it in any case
        g.ledger = true;
        press(&mut g, Input { ledger: true, ..Input::default() });
        assert!(!g.ledger);
        // goto while the next place fades in: that place is where the story is, painted too
        assert_eq!(line(&g).as_deref(), Some("One."));
        press(&mut g, Input { advance: true, ..Input::default() });
        g.update(&Input::default(), 0.05);
        assert_eq!(g.kind(), "run");
        press(&mut g, Input { console: true, ..Input::default() });
        type_in(&mut g, "goto other");
        settle(&mut g);
        assert_eq!((g.bg.as_str(), line(&g).as_deref()), ("axis", Some("Elsewhere.")));
    }

    #[test]
    fn the_console_runs_codes_and_commands_and_marks_the_run_cheated() {
        let dir = temp("console");
        let mut g = game(CHEATS);
        g.set_save_dir(dir.clone(), None);
        // not on the title: there is nothing to cheat at yet
        press(&mut g, Input { console: true, ..Input::default() });
        assert!(g.console.is_none());
        g.new_game();
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("One."));
        press(&mut g, Input { console: true, ..Input::default() });
        assert!(g.console.is_some() && g.menu_open());
        // while it is open, other keys are only letters: nothing else happens
        press(&mut g, Input { text: "rose".into(), advance: true, skip_toggle: true, ..Input::default() });
        assert_eq!((line(&g).as_deref(), g.skip_on, g.console.as_deref()), (Some("One."), false, Some("rose")));
        press(&mut g, Input { text: "`buD".into(), erase: true, ..Input::default() });
        assert_eq!(g.console.as_deref(), Some("rosbuD"));
        press(&mut g, Input { erase: true, ..Input::default() });
        press(&mut g, Input { erase: true, ..Input::default() });
        press(&mut g, Input { erase: true, ..Input::default() });
        // a story's code, in any case and with spaces
        type_in(&mut g, "ebud");
        assert_eq!(g.console_said.last().map(String::as_str), Some("Cheat: All the keys"));
        assert_eq!((g.vm.has(&g.script, "p", "key"), g.var("favor")), (5, 3));
        assert!(g.toasts.iter().any(|t| t.0 == "Cheat: All the keys") && g.toasts.iter().any(|t| t.0 == "Pip: Brass key +5"), "{:?}", g.toasts);
        assert!(g.stats.cheated && g.stats.cheats == 1 && g.lifetime.cheated_runs == 1);
        type_in(&mut g, "ROSE BUD");
        assert_eq!((g.stats.cheats, g.lifetime.cheated_runs), (2, 1), "one cheated run, however many cheats");
        // the built-in commands
        type_in(&mut g, "help");
        assert!(g.console_said.iter().any(|s| s.contains("give <who> <thing> <n>")));
        type_in(&mut g, "set secret 7");
        type_in(&mut g, "add favor -1");
        type_in(&mut g, "give q map 2");
        type_in(&mut g, "time 09:30");
        assert_eq!((g.var("secret"), g.var("favor"), g.vm.has(&g.script, "q", "map"), g.vm.clock), (7, 5, 2, 9 * 60 + 30));
        // Quince's goal (a 30 minute wait) has run its course in that time
        assert_eq!(g.vm.goal_status(&g.script, "q", "find"), 1);
        type_in(&mut g, "finish q plot");
        assert_eq!(g.vm.goal_status(&g.script, "q", "plot"), 1);
        type_in(&mut g, "fail q plot");
        assert!(g.console_said.last().unwrap().contains("already ended"));
        type_in(&mut g, "give z key 1");
        assert!(g.console_said.last().unwrap().contains("no character"));
        type_in(&mut g, "xyzzy");
        assert!(g.console_said.last().unwrap().starts_with("Not a command or a code"));
        type_in(&mut g, "set favor lots");
        assert!(g.console_said.last().unwrap().starts_with("Usage: set"));
        type_in(&mut g, "reveal");
        assert!(g.reveal);
        assert_eq!(g.stats.cheats, 8, "only what worked counts");
        // closed with Esc, and the game has its keys back
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(g.console.is_none() && !g.menu_open() && g.kind() == "say");
        // a cheated run says so in its save, and is one again when loaded
        press(&mut g, Input { save: true, ..Input::default() });
        let saved = std::fs::read_to_string(dir.join("quick.sav")).unwrap();
        assert!(saved.contains("stat.cheated=1") && saved.contains("reveal=1"), "{}", saved);
        g.new_game();
        settle(&mut g);
        assert!(!g.stats.cheated && !g.reveal);
        quick_load(&mut g);
        settle(&mut g);
        assert!(g.stats.cheated && g.reveal && g.stats.cheats == 8);
        // goto goes on from another scene, keeping everything as it stands; goals opens the journal
        press(&mut g, Input { console: true, ..Input::default() });
        type_in(&mut g, "goto nowhere");
        assert!(g.console_said.last().unwrap().contains("no scene"));
        type_in(&mut g, "goto other");
        settle(&mut g);
        assert_eq!((line(&g).as_deref(), g.var("secret"), g.console.is_none()), (Some("Elsewhere."), 7, true));
        press(&mut g, Input { console: true, ..Input::default() });
        type_in(&mut g, "goals");
        assert!(g.reveal_goals && matches!(g.menu, Some(Menu::Journal { .. })));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn stats_are_counted_kept_in_saves_and_added_up_over_every_run() {
        let dir = temp("stats");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        advance(&mut g);
        press(&mut g, Input { save: true, ..Input::default() });
        advance(&mut g);
        g.pick(0);
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.ending_title(), Some("Done"));
        let s = g.stats.clone();
        assert_eq!((s.lines, s.words, s.choices, s.saves, s.loads), (4, 10, 1, 1, 0));
        assert_eq!(s.scenes.iter().cloned().collect::<Vec<_>>(), ["next", "start"]);
        assert_eq!(s.endings.iter().cloned().collect::<Vec<_>>(), ["Done"]);
        assert!(s.secs > 0.0 && !s.cheated);
        assert_eq!((g.lifetime.runs, g.lifetime.lines), (1, 4));
        // the save holds the run's numbers as they were then
        let saved = std::fs::read_to_string(dir.join("quick.sav")).unwrap();
        assert!(saved.contains("stat.lines=2") && saved.contains("stat.saves=1") && saved.contains("stat.scene=start"), "{}", saved);
        // ... and every run's are in the save folder once the ending is reached
        let file = std::fs::read_to_string(dir.join(STATS_FILE)).unwrap();
        assert!(file.contains("ending=Done") && file.contains("runs=1"), "{}", file);
        // another run, another ending; then a load (counted) puts the saved run's numbers back
        advance(&mut g);
        assert_eq!(g.kind(), "title");
        begun(&mut g);
        advance(&mut g);
        advance(&mut g);
        g.pick(1);
        settle(&mut g);
        assert_eq!((g.ending_title(), g.lifetime.runs, g.lifetime.endings.len()), (Some("Stopped"), 2, 2));
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!((g.stats.lines, g.stats.saves, g.stats.loads, g.lifetime.loads), (2, 1, 1, 1));
        drop(g);
        // the next time the story is played, every run so far is remembered
        let mut again = game(STORY);
        again.set_save_dir(dir.clone(), None);
        let all = &again.lifetime;
        assert_eq!((all.runs, all.lines, all.choices, all.saves, all.loads), (2, 6, 2, 1, 1));
        assert_eq!(all.endings.iter().cloned().collect::<Vec<_>>(), ["Done", "Stopped"]);
        assert_eq!(Stats::from_pairs(&save_pairs(&all.to_text("x.")), "x."), *all);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_endings_list_names_those_found_and_hides_the_rest() {
        let mut g = game(STORY);
        assert_eq!(g.ending_titles(), ["Done", "Stopped"]);
        assert_eq!((g.script.scenes.len(), played(59.0), played(65.0), played(3725.0)), (3, "59s".to_string(), "1m 05s".to_string(), "1h 02m".to_string()));
        g.lifetime.endings.insert("Stopped".into());
        // drawn: the found one by name, the other as ???; checked by drawing each alone over the same page
        let mut c = Canvas::new(W, H);
        g.menu = Some(Menu::Stats);
        g.render(&mut c);
        let with = c.px.clone();
        g.lifetime.endings.clear();
        g.render(&mut c);
        assert_ne!(with, c.px, "a found ending is drawn differently from one not found");
        // the title screen opens the Stats page, and T or Esc closes it
        g.menu = None;
        // (with no save, Continue and Load are passed over)
        press(&mut g, Input { down: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Stats)));
        press(&mut g, Input { stats: true, ..Input::default() });
        assert!(g.menu.is_none());
    }

    #[test]
    fn the_journal_is_fed_by_goal_news_and_keeps_hidden_goals_out() {
        let dir = temp("journal");
        let mut g = game(CHEATS);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        // the first look at the goals: taken up, and a rumour heard (the hidden goal says nothing)
        assert!(g.toasts.iter().any(|t| t.0 == "Quince sets out: Find the brass key"), "{:?}", g.toasts);
        assert!(g.toasts.iter().any(|t| t.0 == "Heard: Quince was seen in the pantry."));
        assert!(!g.toasts.iter().any(|t| t.0.contains("Shh") || t.0.contains("secret")));
        settle(&mut g);
        let text = |g: &Game| g.journal_lines().into_iter().map(|(_, t, _)| t).collect::<Vec<_>>();
        assert_eq!(text(&g), ["Quince", "Find the brass key - pursuing", "\"Quince was seen in the pantry.\""]);
        assert_eq!((g.stats.journal, g.stats.goals_done), (2, 0));
        // J opens it (and closes it)
        press(&mut g, Input { journal: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Journal { .. })));
        press(&mut g, Input { journal: true, ..Input::default() });
        assert!(g.menu.is_none());
        // time passes: the goal is done, said and counted
        g.vm.pass_time(&g.script, 40);
        g.collect_goal_news();
        assert_eq!(text(&g)[1], "Find the brass key - succeeded");
        assert!(g.toasts.iter().any(|t| t.0 == "Quince succeeded: Find the brass key"));
        assert_eq!((g.stats.goals_done, g.stats.journal), (1, 3));
        // the rumours are kept in the save
        press(&mut g, Input { save: true, ..Input::default() });
        g.new_game();
        settle(&mut g);
        g.rumours.clear();
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!(text(&g).len(), 3);
        // the console's goals shows the hidden one too, with what was heard of it
        g.reveal_goals = true;
        let all = text(&g);
        assert!(all.contains(&"A secret plot (hidden) - pursuing".to_string()) && all.contains(&"\"Shh.\"".to_string()), "{:?}", all);
        // cheat notes go in under "Heard"
        let story = CHEATS.replace("cheat ROSEBUD | All the keys | grant key 5 to p | add favor 3", "cheat gossip | Gossip | note The cook keeps a second key.");
        let mut g = game(&story);
        g.new_game();
        settle(&mut g);
        assert_eq!(g.run_console("gossip"), ["Cheat: Gossip"]);
        assert_eq!(text(&g)[3..], ["Heard".to_string(), "\"The cook keeps a second key.\"".to_string()]);
        assert!(g.goal_log.iter().any(|l| l == "07:00 note The cook keeps a second key."), "{:?}", g.goal_log);
        let _ = std::fs::remove_dir_all(dir);
    }

    const ROOMS: &str = "title Rooms
clock 08:00 | 1
character p | Pip | #c8b4ff | p
character c | Cook | #ffb070 | c
player p
item key | Brass key | 0
item cloth | Cloth | 0
item thread | Thread | 0
item rope | Rope | 0
item sash | Sash | 0
holds p | key 1 | cloth 1 | rope 1
schedule c | 05:00 pantry
var heat | Heat | 0
recipe sash | A sash | needs cloth 1, thread 1 | makes sash 1
spot pantry shelf | The shelf | 0.05 0.2 0.25 0.35 | look Jars, and a reel of thread. | take thread 1
spot pantry box | The box | 0.62 0.1 0.15 0.15 | look A locked box.
use pantry box | key | say The box opens. | goto opened | consume
use pantry box | rope | say You tie it shut. | add heat 1
spot pantry door | The door | 0.85 0.1 0.14 0.8 | look The hall. | go hall
talk c | pantry | chat

*start
bg pantry
show c neutral center
c: Have a look round.
explore

*chat
c: Hello.
explore pantry

*opened
n: Opened.
end Opened | .

*hall
end Hall | .

*bell
cutscene heat >= 1
letterbox on
n: The bell.
letterbox off
";

    /// Where things are on screen in ROOMS: the shelf, the box, the door, the
    /// cook (on stage in the middle), and the n-th item of the strip.
    const SHELF: (i32, i32) = (200, 240);
    const BOX: (i32, i32) = (800, 113);
    const DOOR: (i32, i32) = (1060, 300);
    const COOK: (i32, i32) = (576, 260);
    fn item_at(k: usize) -> (i32, i32) {
        let r = item_rect(k);
        (r[0] + r[2] / 2, r[1] + r[3] / 2)
    }

    fn click_at(g: &mut Game, at: (i32, i32)) {
        press(g, Input { mouse: at, mouse_moved: true, ..Input::default() });
        press(g, Input { mouse: at, click: true, ..Input::default() });
    }

    /// What the last click in the place said.
    fn said(g: &Game) -> Option<String> {
        g.exploring.said.as_ref().map(|(s, _)| s.clone())
    }

    /// From a new game of ROOMS to the pantry, being explored.
    fn in_pantry() -> Game {
        let mut g = game(ROOMS);
        g.new_game();
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Have a look round."));
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        g
    }

    #[test]
    fn exploring_a_place_looks_takes_uses_goes_and_talks() {
        let mut g = in_pantry();
        // the pointer lights what it is over, and the label says it
        press(&mut g, Input { mouse: SHELF, mouse_moved: true, ..Input::default() });
        assert_eq!(g.exploring.focus, Some(Target::Spot("shelf".into())));
        // a click looks, and takes what can be taken: the spot is gone afterwards
        click_at(&mut g, SHELF);
        assert_eq!(said(&g).as_deref(), Some("Jars, and a reel of thread."));
        assert_eq!(g.vm.has(&g.script, "p", "thread"), 1);
        assert!(g.vm.spots_here(&g.script, "pantry").iter().all(|s| s.id != "shelf"));
        assert!(g.exchanges.iter().any(|e| e == "p thread +1"), "{:?}", g.exchanges);
        // a look that leads nowhere keeps the place
        click_at(&mut g, BOX);
        assert_eq!((said(&g).as_deref(), g.kind()), (Some("A locked box."), "explore"));
        // with an item in hand that does nothing there: nothing happens
        click_at(&mut g, item_at(1));
        assert_eq!(g.exploring.held.as_deref(), Some("cloth"));
        press(&mut g, Input { mouse: DOOR, mouse_moved: true, ..Input::default() });
        let (t, _, label) = g.explore_targets("pantry").into_iter().find(|(t, _, _)| *t == Target::Spot("door".into())).unwrap();
        assert_eq!(g.target_words(&t, &label), "Use Cloth on The door");
        click_at(&mut g, DOOR);
        assert_eq!(said(&g).as_deref(), Some("Nothing happens."));
        assert_eq!(g.kind(), "explore");
        // the cook, on stage, is clicked over her portrait to talk to; her scene comes back here
        click_at(&mut g, COOK);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Hello."));
        advance(&mut g);
        assert!(g.exploring());
        // using the key on the box: what it says is read, the key is used up, and the story goes on there
        click_at(&mut g, item_at(0));
        click_at(&mut g, BOX);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("The box opens."));
        assert_eq!(g.vm.has(&g.script, "p", "key"), 0);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Opened."));
        advance(&mut g);
        assert_eq!(g.ending_title(), Some("Opened"));
        // a door: its look is read, then the story goes through it
        let mut g = in_pantry();
        click_at(&mut g, DOOR);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("The hall."));
        advance(&mut g);
        assert_eq!(g.ending_title(), Some("Hall"));
    }

    #[test]
    fn the_inventory_strip_uses_items_on_spots_and_puts_them_together() {
        let mut g = in_pantry();
        click_at(&mut g, SHELF);
        assert_eq!(g.inventory(), [("key".to_string(), 1), ("cloth".to_string(), 1), ("thread".to_string(), 1), ("rope".to_string(), 1)]);
        // two things no recipe puts together
        click_at(&mut g, item_at(0));
        click_at(&mut g, item_at(3));
        assert_eq!(said(&g).as_deref(), Some("These don't go together."));
        assert_eq!(g.exploring.held, None);
        // the cloth with the thread: a known recipe uses both, so it is made
        click_at(&mut g, item_at(2));
        click_at(&mut g, item_at(1));
        assert_eq!(said(&g).as_deref(), Some("Made: A sash"));
        assert_eq!((g.vm.has(&g.script, "p", "sash"), g.vm.has(&g.script, "p", "cloth"), g.vm.value(&g.script, "crafted.sash")), (1, 0, 1));
        assert!(g.goal_log.iter().any(|l| l.ends_with("crafted sash")), "{:?}", g.goal_log);
        // the item in hand clicked again, a right click, and Esc all put it away (Esc not asking about the title)
        click_at(&mut g, item_at(0));
        click_at(&mut g, item_at(0));
        assert_eq!(g.exploring.held, None);
        click_at(&mut g, item_at(0));
        press(&mut g, Input { right_click: true, ..Input::default() });
        assert_eq!(g.exploring.held, None);
        click_at(&mut g, item_at(0));
        press(&mut g, Input { back: true, back_held: true, ..Input::default() });
        assert!(g.exploring.held.is_none() && g.confirm.is_none());
        // I goes through the items in hand, and back to none
        let items = g.inventory().len();
        press(&mut g, Input { ledger: true, ..Input::default() });
        assert_eq!(g.exploring.held.as_deref(), Some("key"));
        assert!(!g.ledger, "exploring, I is for items, not the ledger");
        for _ in 0..items {
            press(&mut g, Input { ledger: true, ..Input::default() });
        }
        assert_eq!(g.exploring.held, None);
        // the rope on the box: what it says is read first, then the cutscene it set off plays, then the pantry is back
        press(&mut g, Input { ledger: true, ..Input::default() });
        press(&mut g, Input { ledger: true, ..Input::default() });
        assert_eq!(g.exploring.held.as_deref(), Some("rope"));
        // (by the keyboard: Tab to the box, Enter to use the rope on it)
        press(&mut g, Input { mouse: (300, 500), mouse_moved: true, ..Input::default() });
        assert_eq!(g.exploring.focus, None);
        press(&mut g, Input { tab: true, ..Input::default() });
        assert_eq!(g.exploring.focus, Some(Target::Spot("box".into())));
        press(&mut g, Input { advance: true, ..Input::default() });
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("You tie it shut."));
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("The bell."));
        assert!(g.vm.in_cutscene());
        advance(&mut g);
        assert!(g.exploring() && !g.vm.in_cutscene());
        assert_eq!((g.var("heat"), g.vm.value(&g.script, "seen.bell")), (1, 1));
        // saved while exploring, it comes back to the place
        let dir = temp("explore-save");
        g.set_save_dir(dir.clone(), None);
        press(&mut g, Input { save: true, ..Input::default() });
        quick_load(&mut g);
        settle(&mut g);
        assert!(g.exploring(), "{}", g.kind());
        assert_eq!(g.vm.has(&g.script, "p", "sash"), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    const BELLS: &str = "title Bells
var heat | Heat
var rung | Rung

*start
n: One.
add heat 1
n: Two.
event moved
bg pantry
n: Three.
n: Four.
end Done | .

*bell
cutscene heat >= 1 | every
add rung 1
n: A bell.

*arrival
cutscene event.moved == 1 | priority 5
n: Somewhere new.
";

    #[test]
    fn cutscenes_play_at_safe_points_once_or_every_time_and_come_back_to_the_very_place() {
        let mut g = game(BELLS);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Two."));
        // after a line is read
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A bell."));
        // ... and on arriving in a new place (the higher priority first)
        advance(&mut g);
        assert_eq!((line(&g).as_deref(), g.bg.as_str()), (Some("Somewhere new."), "pantry"));
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Three."), "back at the very place it left: not past it, not the bell again before a line");
        // an `every` cutscene plays again once the story has moved on; a `once` one never does
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A bell."));
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Four."));
        assert_eq!((g.vm.value(&g.script, "seen.bell"), g.vm.value(&g.script, "seen.arrival"), g.var("rung")), (2, 1, 2));
    }

    const SKIPPED: &str = "title Skipped
var heat | Heat

*start
bg study
n: One.
add heat 1
n: Two.
n: Three.
end Done | .

*bell
cutscene heat >= 1
letterbox on
camera 0.3 0.4 2 | 1
n: A.
wait 3
add heat 5
bg pantry
n: B.
fade black | 1
fade in | 1
letterbox off
n: C.
";

    #[test]
    fn holding_esc_skips_a_cutscene_and_everything_it_does_still_happens() {
        let mut g = game(SKIPPED);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A."));
        // a press of Esc alone does nothing in a cutscene (it does not ask about the title)
        press(&mut g, Input { back: true, back_held: true, ..Input::default() });
        assert!(g.confirm.is_none());
        g.update(&Input { back_held: true, ..Input::default() }, 0.5);
        assert!(g.vm.in_cutscene() && g.staging.hold > 0.4);
        g.update(&Input { back_held: true, ..Input::default() }, 0.6);
        assert_eq!(line(&g).as_deref(), Some("Three."));
        assert!(!g.vm.in_cutscene());
        assert_eq!((g.var("heat"), g.bg.as_str()), (6, "pantry"));
        // the picture is as the cutscene left it: bars gone, veil lifted; the camera then comes back
        assert_eq!((g.staging.bars.now(), g.staging.veil.now()), (0.0, 0.0));
        let skipped: Vec<&str> = g.backlog.iter().map(|(_, t)| t.as_str()).collect();
        assert!(skipped.ends_with(&["A.", "B.", "C.", "Three."]), "the lines skipped are in the history: {:?}", skipped);
        g.update(&Input::default(), 1.0);
        assert_eq!(g.camera_view(), (0.0, 0.0, 1.0));
        // letting go before the second is up skips nothing
        let mut g = game(SKIPPED);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        g.update(&Input { back_held: true, ..Input::default() }, 0.7);
        g.update(&Input::default(), 0.1);
        g.update(&Input { back_held: true, ..Input::default() }, 0.7);
        assert_eq!(line(&g).as_deref(), Some("A."));
    }

    #[test]
    fn the_camera_bars_waits_fades_and_walks_move_over_time() {
        let story = "title Staged
character q | Quince | #ffd27f | q

*start
bg pantry
show q neutral left
n: Here.
letterbox on
camera 0.25 0.5 2 | 2
walk q right | 1
n: Look.
wait 1.5
fade white | 1
n: Bright.
fade in | 1
end Done | .
";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        assert_eq!((g.staging.bars.now(), g.camera_view()), (0.0, (0.0, 0.0, 1.0)));
        press(&mut g, Input { advance: true, ..Input::default() });
        // the bars slide in over half a second; the camera takes its two
        assert_eq!(line(&g).as_deref(), Some("Look."));
        assert!(g.slots[2].as_ref().map_or(false, |s| s.who == "q") && g.slots[0].is_none());
        let (bars0, walk0) = (g.staging.bars.now(), g.staging.walks.get("q").map(Ease::now));
        assert!(bars0 == 0.0 && walk0 == Some(-2.0 * art::SPR_W as f32), "{} {:?}", bars0, walk0);
        g.update(&Input::default(), 0.25);
        let bars1 = g.staging.bars.now();
        assert!(bars1 > 0.2 && bars1 < 0.8, "{}", bars1);
        let zoom1 = g.camera_view().2;
        assert!(zoom1 > 1.0 && zoom1 < 1.3, "{}", zoom1);
        g.update(&Input::default(), 0.5);
        assert_eq!(g.staging.bars.now(), 1.0);
        g.update(&Input::default(), 0.5);
        assert!(g.staging.walks.is_empty(), "the walk is over after its second");
        g.update(&Input::default(), 1.0);
        // (the point near the left edge: the view keeps to the painting)
        assert_eq!(g.camera_view(), (0.0, H as f32 / 4.0, 2.0));
        // a wait holds the story for its time, and a click does not cut it short
        press(&mut g, Input { advance: true, ..Input::default() });
        assert_eq!(g.kind(), "wait");
        press(&mut g, Input { click: true, ..Input::default() });
        g.update(&Input::default(), 1.0);
        assert_eq!(g.kind(), "wait");
        g.update(&Input::default(), 0.6);
        // a fade takes its time too, and leaves its veil on
        assert_eq!(g.kind(), "wait");
        g.update(&Input::default(), 1.1);
        assert_eq!((line(&g).as_deref(), g.staging.veil.now(), g.staging.veil_col), (Some("Bright."), 1.0, WHITE));
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.ending_title(), Some("Done"));
        assert_eq!(g.staging.veil.now(), 0.0);
    }

    #[test]
    fn a_headless_run_explores_as_the_vm_does() {
        let mut g = in_pantry();
        // (the first spot that leads on, in the story's order: the box, with the key held)
        g.auto_explore();
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Opened."));
    }

    #[test]
    fn every_screen_over_the_game_draws() {
        // BSAS_SHOTS=dir writes each one as a picture, to look at
        let shots = std::env::var_os("BSAS_SHOTS").map(PathBuf::from);
        let mut c = Canvas::new(W, H);
        let mut shoot = |g: &mut Game, name: &str| {
            g.render(&mut c);
            if let Some(dir) = &shots {
                std::fs::create_dir_all(dir).unwrap();
                c.save_png(&dir.join(format!("{}.png", name)), false).unwrap();
            }
        };
        let dir = temp("overlays");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        shoot(&mut g, "title");
        begun(&mut g);
        advance(&mut g);
        advance(&mut g);
        g.pick(0);
        settle(&mut g);
        press(&mut g, Input { save: true, ..Input::default() });
        g.settings.auto = true;
        press(&mut g, Input { skip_toggle: true, ..Input::default() });
        shoot(&mut g, "tags");
        // (the quick menu, the pointer over one of its buttons)
        let over = quick_at(&g, Quick::History);
        press(&mut g, Input { mouse: over, mouse_moved: true, ..Input::default() });
        shoot(&mut g, "quickmenu");
        press(&mut g, Input { mouse: (0, 0), mouse_moved: true, ..Input::default() });
        g.skip_on = false;
        g.settings.auto = false;
        press(&mut g, Input { history: true, ..Input::default() });
        press(&mut g, Input { up: true, ..Input::default() });
        shoot(&mut g, "history");
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { settings: true, ..Input::default() });
        press(&mut g, Input { down: true, ..Input::default() });
        shoot(&mut g, "settings");
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { load_menu: true, ..Input::default() });
        shoot(&mut g, "load");
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { save_menu: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        assert!(g.confirm.is_some());
        shoot(&mut g, "overwrite");
        press(&mut g, Input { no: true, ..Input::default() });
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { hide: true, ..Input::default() });
        shoot(&mut g, "hidden");
        advance(&mut g);
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(g.confirm.is_some());
        shoot(&mut g, "confirm");
        // the console, the journal (every goal), the ledger with all revealed, and the stats
        let mut g = game(CHEATS);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        press(&mut g, Input { console: true, ..Input::default() });
        type_in(&mut g, "rosebud");
        type_in(&mut g, "help");
        press(&mut g, Input { text: "give q key 1".into(), ..Input::default() });
        shoot(&mut g, "console");
        type_in(&mut g, "");
        type_in(&mut g, "reveal");
        type_in(&mut g, "goals");
        shoot(&mut g, "journal");
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { ledger: true, ..Input::default() });
        shoot(&mut g, "ledger_revealed");
        g.lifetime.endings.insert("Done".into());
        press(&mut g, Input { stats: true, ..Input::default() });
        shoot(&mut g, "stats");
        // the player's own screens: the map at a travel block (a place locked), crafting,
        // the journal's two pages, the map opened to roam, and the stats that count them
        let mut g = adventure();
        advance(&mut g);
        shoot(&mut g, "map_travel");
        press(&mut g, Input { right: true, ..Input::default() });
        press(&mut g, Input { up: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        shoot(&mut g, "map_locked");
        press(&mut g, Input { down: true, ..Input::default() });
        advance(&mut g);
        press(&mut g, Input { craft: true, ..Input::default() });
        shoot(&mut g, "crafting");
        press(&mut g, Input { advance: true, ..Input::default() });
        press(&mut g, Input { down: true, ..Input::default() });
        shoot(&mut g, "crafting_cannot");
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { journal: true, ..Input::default() });
        shoot(&mut g, "journal_quests");
        press(&mut g, Input { right: true, ..Input::default() });
        shoot(&mut g, "journal_goals");
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { map: true, ..Input::default() });
        shoot(&mut g, "map_roaming");
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { stats: true, ..Input::default() });
        shoot(&mut g, "stats_adventure");
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { help: true, ..Input::default() });
        shoot(&mut g, "help");
        press(&mut g, Input { back: true, ..Input::default() });
        // a map with no painting of its own is drawn on parchment
        let mut g = game(&include_str!("../assets/example_adventure.txt").replace("map Below Stairs | image vista |", "map Below Stairs |"));
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        advance(&mut g);
        shoot(&mut g, "map_parchment");
        // a place being explored: an item in hand, the label by the pointer, the strip, what was said
        let mut g = in_pantry();
        click_at(&mut g, SHELF);
        click_at(&mut g, item_at(3));
        press(&mut g, Input { mouse: BOX, mouse_moved: true, ..Input::default() });
        shoot(&mut g, "explore");
        press(&mut g, Input { mouse: (300, 500), mouse_moved: true, ..Input::default() });
        press(&mut g, Input { tab: true, ..Input::default() });
        press(&mut g, Input { tab: true, ..Input::default() });
        press(&mut g, Input { tab: true, ..Input::default() });
        shoot(&mut g, "explore_keys");
        // a cutscene: letterboxed, the camera in close, Esc being held
        let mut g = game(SKIPPED);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        g.update(&Input::default(), 1.0);
        g.update(&Input { back_held: true, ..Input::default() }, 0.6);
        shoot(&mut g, "cutscene");
        // an ending, and the page of the run's decisions (the lesser sorts among them), scrolled
        let mut g = game(include_str!("../assets/story.txt"));
        g.new_game();
        play_through(&mut g, &[0, 1, 2, 1, 0, 2, 1]);
        let at = 1;
        let like = g.decisions[at].clone();
        let lesser = [(DecisionKind::Travel, "The orbital gardens"), (DecisionKind::Made, "A forged seating plan"), (DecisionKind::QuestTaken, "Keep the peace at the summit"), (DecisionKind::Talk, "Quince"), (DecisionKind::Cheat, "set peace 5")];
        for (k, (kind, text)) in lesser.into_iter().enumerate() {
            g.decisions.insert(at + k, Decision { kind, text: text.into(), who: String::new(), asked: String::new(), others: Vec::new(), ..like.clone() });
        }
        g.update(&Input::default(), 2.0);
        shoot(&mut g, "ending");
        press(&mut g, Input { decisions: true, ..Input::default() });
        shoot(&mut g, "decisions");
        press(&mut g, Input { end: true, ..Input::default() });
        shoot(&mut g, "decisions_scrolled");
        // during play, from the journal, in a story with a clock: the times down the right
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.new_game();
        play_through(&mut g, &[]);
        press(&mut g, Input { journal: true, ..Input::default() });
        shoot(&mut g, "journal_with_decisions");
        press(&mut g, Input { decisions: true, ..Input::default() });
        shoot(&mut g, "decisions_journal");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The middle of a box on screen (x, y, w, h).
    fn mid((x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32) {
        (x + w / 2, y + h / 2)
    }

    fn click(g: &mut Game, at: (i32, i32)) {
        press(g, Input { click: true, mouse: at, mouse_moved: true, ..Input::default() });
    }

    #[test]
    fn the_question_is_answered_by_its_buttons_as_well_as_its_keys() {
        let mut g = game(STORY);
        begun(&mut g);
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(g.confirm.as_ref().map_or(false, |c| c.yes == ConfirmAction::ToTitle && c.on_yes));
        // the pointer lights a button, and Left or Right moves to the other
        press(&mut g, Input { mouse: mid(CONFIRM_NO), mouse_moved: true, ..Input::default() });
        assert!(!g.confirm.as_ref().unwrap().on_yes);
        press(&mut g, Input { left: true, ..Input::default() });
        assert!(g.confirm.as_ref().unwrap().on_yes);
        // a click beside the buttons answers nothing; on No it closes the question
        click(&mut g, (W / 2, CONFIRM_BOX.1 + 12));
        assert!(g.confirm.is_some());
        click(&mut g, mid(CONFIRM_NO));
        assert!(g.confirm.is_none() && g.kind() == "say" && line(&g).as_deref() == Some("Hello there."));
        // Enter takes the one lit, and a click on Yes goes to the title
        press(&mut g, Input { back: true, ..Input::default() });
        press(&mut g, Input { right: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        assert!(g.confirm.is_none() && g.kind() == "say");
        press(&mut g, Input { back: true, ..Input::default() });
        click(&mut g, mid(CONFIRM_YES));
        assert_eq!(g.kind(), "title");
    }

    #[test]
    fn saving_over_a_save_loading_over_play_and_deleting_all_ask_first() {
        let dir = temp("asking");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        // an empty slot is saved into at once
        press(&mut g, Input { save_menu: true, ..Input::default() });
        press(&mut g, Input { down: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        assert!(g.menu.is_none() && dir.join("slot1.sav").is_file());
        advance(&mut g);
        // a slot with a save in it asks first: no leaves it as it was, yes writes over it
        press(&mut g, Input { save_menu: true, ..Input::default() });
        press(&mut g, Input { down: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        assert!(matches!(g.confirm.as_ref().map(|c| &c.yes), Some(ConfirmAction::Overwrite("slot1"))), "{:?}", g.confirm);
        assert!(g.confirm.as_ref().unwrap().detail.starts_with("(One, day 1 07:"), "{:?}", g.confirm);
        press(&mut g, Input { no: true, ..Input::default() });
        assert!(std::fs::read_to_string(dir.join("slot1.sav")).unwrap().contains("line=Quince: Hello there."));
        press(&mut g, Input { advance: true, ..Input::default() });
        press(&mut g, Input { yes: true, ..Input::default() });
        assert!(g.menu.is_none() && std::fs::read_to_string(dir.join("slot1.sav")).unwrap().contains("line=A second line."));
        // the row says the chapter, the time and the start of the last line
        press(&mut g, Input { load_menu: true, ..Input::default() });
        let Some(Menu::Slots { info, .. }) = &g.menu else { panic!("no load screen") };
        assert_eq!(info[2].as_ref().map(|i| (i.head.split(", ").next().unwrap().to_string(), i.line.clone())), Some(("One".to_string(), "A second line.".to_string())));
        press(&mut g, Input { back: true, ..Input::default() });
        // F9 with play since the last save asks first
        press(&mut g, Input { save: true, ..Input::default() });
        advance(&mut g);
        advance(&mut g);
        g.pick(0);
        settle(&mut g);
        assert!(g.dirty);
        press(&mut g, Input { load: true, ..Input::default() });
        assert!(matches!(g.confirm.as_ref().map(|c| &c.yes), Some(ConfirmAction::Load(_))));
        press(&mut g, Input { no: true, ..Input::default() });
        assert_eq!(line(&g).as_deref(), Some("You went on."));
        press(&mut g, Input { load: true, ..Input::default() });
        press(&mut g, Input { yes: true, ..Input::default() });
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A second line."));
        // just loaded, there is nothing to lose: F9 loads at once
        press(&mut g, Input { load: true, ..Input::default() });
        assert!(g.confirm.is_none());
        // Delete on a slot asks, then the save is gone and the screen shows it empty
        press(&mut g, Input { load_menu: true, ..Input::default() });
        while !matches!(g.menu, Some(Menu::Slots { sel: 2, .. })) {
            press(&mut g, Input { down: true, ..Input::default() });
        }
        press(&mut g, Input { delete: true, ..Input::default() });
        assert!(matches!(g.confirm.as_ref().map(|c| &c.yes), Some(ConfirmAction::Delete("slot1"))));
        press(&mut g, Input { yes: true, ..Input::default() });
        assert!(!dir.join("slot1.sav").exists());
        assert!(matches!(&g.menu, Some(Menu::Slots { info, sel: 2, .. }) if info[2].is_none()));
        // ... and so does a click on a row's [x], the Auto slot's too
        click(&mut g, mid(slot_delete_box(0)));
        assert!(matches!(g.confirm.as_ref().map(|c| &c.yes), Some(ConfirmAction::Delete("auto"))));
        press(&mut g, Input { yes: true, ..Input::default() });
        assert!(!dir.join("auto.sav").exists() && dir.join("quick.sav").exists());
        // (an empty slot has nothing to delete)
        press(&mut g, Input { delete: true, ..Input::default() });
        assert!(g.confirm.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    const ROLL: &str = "title Roll
var heat | Heat | 0

*start
n: One.
n: Two.
choice
- Hot => hot
- Cold => cold

*hot
add heat 2
n: Hot now.
end Hot | .

*cold
n: Cold.
end Cold | .
";

    #[test]
    fn the_history_outlives_a_load_and_backspace_goes_back_a_line() {
        let dir = temp("rollback");
        let mut g = game(ROLL);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        press(&mut g, Input { save: true, ..Input::default() });
        g.to_title();
        assert!(g.backlog.is_empty());
        press(&mut g, Input { load: true, ..Input::default() });
        settle(&mut g);
        let kept = |g: &Game| g.backlog.iter().map(|(w, t)| format!("{}:{}", w, t)).collect::<Vec<_>>();
        assert_eq!((line(&g).as_deref(), kept(&g)), (Some("Two."), vec!["n:One.".to_string(), "n:Two.".to_string()]));
        // a save from before saves kept the history loads with none
        let old: String = std::fs::read_to_string(dir.join("quick.sav")).unwrap().lines().filter(|l| !l.starts_with("said=")).map(|l| format!("{}\n", l)).collect();
        std::fs::write(dir.join("quick.sav"), old).unwrap();
        quick_load(&mut g);
        assert_eq!(kept(&g), vec!["n:Two.".to_string()]);
        // back a line from a choice made: the choice again, with everything as it was before it
        let mut g = game(ROLL);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "choice");
        g.pick(0);
        settle(&mut g);
        assert_eq!((line(&g).as_deref(), g.var("heat"), g.decisions.len()), (Some("Hot now."), 2, 1));
        g.skip_on = true;
        press(&mut g, Input { back_line: true, ..Input::default() });
        assert_eq!((g.kind(), g.var("heat"), g.decisions.len(), g.skip_on), ("choice", 0, 0, false));
        assert_eq!(kept(&g), vec!["n:One.".to_string(), "n:Two.".to_string()]);
        g.pick(1);
        settle(&mut g);
        assert_eq!((line(&g).as_deref(), g.var("heat")), (Some("Cold."), 0));
        // from the ending, back is its last line
        advance(&mut g);
        assert_eq!(g.ending_title(), Some("Cold"));
        press(&mut g, Input { back_line: true, ..Input::default() });
        assert_eq!(line(&g).as_deref(), Some("Cold."));
        // and on back, line by line, to the first, and no further
        for want in ["choice", "say", "say", "say"] {
            press(&mut g, Input { back_line: true, ..Input::default() });
            assert_eq!(g.kind(), want);
        }
        assert_eq!(line(&g).as_deref(), Some("One."));
        assert_eq!(g.note.as_ref().map(|n| n.0.as_str()), Some("Nothing to go back to"));
        assert_eq!((kept(&g), g.stats.loads), (vec!["n:One.".to_string()], 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn backspace_with_the_history_full_takes_the_undone_line_out_and_adds_none() {
        let mut g = game(ROLL);
        g.new_game();
        settle(&mut g);
        // (a long run: the history is full, so each new entry drops the oldest)
        for i in 0..BACKLOG + 5 {
            g.remember("q", format!("filler {}", i));
        }
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "choice");
        let tail = |g: &Game| g.backlog.iter().rev().take(3).map(|(_, t)| t.clone()).collect::<Vec<_>>();
        let want = ["Two.".to_string(), format!("filler {}", BACKLOG + 4), format!("filler {}", BACKLOG + 3)];
        assert_eq!(tail(&g), want);
        press(&mut g, Input { back_line: true, ..Input::default() });
        assert_eq!(line(&g).as_deref(), Some("Two."));
        assert_eq!(tail(&g), want, "the line gone back to is in the history once");
        // a choice taken and gone back on leaves nothing of it behind
        settle(&mut g);
        advance(&mut g);
        g.pick(0);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Hot now."));
        press(&mut g, Input { back_line: true, ..Input::default() });
        assert_eq!(g.kind(), "choice");
        assert_eq!(tail(&g), want);
        assert_eq!(g.backlog.iter().filter(|(_, t)| t == "Two.").count(), 1);
    }

    #[test]
    fn backspace_keeps_the_music_going_and_the_line_gone_back_to_is_heard() {
        let dir = temp("rollback-audio");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{}.wav", crate::audio::music_stem("calm"))), b"").unwrap();
        std::fs::write(dir.join(format!("{}.wav", crate::audio::voice_stem("n", "One."))), b"").unwrap();
        let (doc, errors) = Doc::parse("title Tune\n\n*start\nmusic calm\nn: One.\nn: Two.\nend Done | .\n");
        assert!(errors.is_empty(), "{:?}", errors);
        let mut g = Game::new(Script::compile(&doc), None, Audio::new(Some(dir.clone()), false));
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Two."));
        let started = g.audio.log.iter().filter(|l| l.as_str() == "music calm").count();
        press(&mut g, Input { back_line: true, ..Input::default() });
        assert_eq!(line(&g).as_deref(), Some("One."));
        assert!(g.audio.voice_live(), "the voice of the line gone back to plays");
        assert_eq!(g.audio.log.iter().filter(|l| l.as_str() == "music calm").count(), started, "{:?}", g.audio.log);
        assert!(!g.audio.log.iter().any(|l| l == "music off"), "{:?}", g.audio.log);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_history_pages_with_page_up_and_down_home_and_end() {
        let mut g = game(STORY);
        begun(&mut g);
        for i in 0..20 {
            g.remember("q", format!("line {}", i));
        }
        press(&mut g, Input { history: true, ..Input::default() });
        press(&mut g, Input { page_up: true, scroll: 1, ..Input::default() });
        assert_eq!(g.history, Some(5));
        press(&mut g, Input { home: true, ..Input::default() });
        assert_eq!(g.history, Some(g.backlog.len() - 1));
        press(&mut g, Input { page_down: true, down: true, ..Input::default() });
        assert_eq!(g.history, Some(g.backlog.len() - 6));
        press(&mut g, Input { end: true, ..Input::default() });
        assert_eq!(g.history, Some(0));
        // (the message over a page like this goes to its foot, clear of its title, above its hint)
        assert!(g.note_y() > H / 2 && g.note_y() + PAGE_NOTE_H <= H - 30, "{}", g.note_y());
        g.note = Some(("Unread text: skip stopped".into(), 2.0));
        let mut c = Canvas::new(W, H);
        g.render(&mut c);
        if let Some(dir) = std::env::var_os("BSAS_SHOTS").map(PathBuf::from) {
            std::fs::create_dir_all(&dir).unwrap();
            c.save_png(&dir.join("history_note.png"), false).unwrap();
        }
        g.note = None;
        press(&mut g, Input { back: true, ..Input::default() });
        assert_eq!(g.note_y(), 46, "under the clock");
    }

    /// Where a button of the quick menu is now.
    fn quick_at(g: &Game, q: Quick) -> (i32, i32) {
        let (_, _, r) = g.quick_buttons().into_iter().find(|b| b.0 == q).unwrap_or_else(|| panic!("no {:?} button", q));
        mid(r)
    }

    /// A click on a button of the quick menu.
    fn tap(g: &mut Game, q: Quick) {
        let at = quick_at(g, q);
        click(g, at);
    }

    #[test]
    fn the_quick_menu_does_what_its_buttons_say_and_never_moves_the_story_on() {
        let dir = temp("quick");
        let mut g = adventure();
        g.set_save_dir(dir.clone(), None);
        let at = line(&g);
        let open = |g: &mut Game, q: Quick| {
            tap(g, q);
            let shown = g.menu.as_ref().map(|m| match m {
                Menu::Slots { saving: true, .. } => "save",
                Menu::Slots { .. } => "load",
                Menu::Settings { .. } => "settings",
                Menu::Journal { .. } => "journal",
                Menu::Map { .. } => "map",
                Menu::Craft { .. } => "craft",
                Menu::Help => "help",
                _ => "other",
            });
            press(g, Input { back: true, ..Input::default() });
            shown
        };
        for (q, want) in [(Quick::Save, "save"), (Quick::Load, "load"), (Quick::Settings, "settings"), (Quick::Journal, "journal"), (Quick::Map, "map"), (Quick::Craft, "craft"), (Quick::Help, "help")] {
            assert_eq!(open(&mut g, q), Some(want));
            assert_eq!(line(&g), at, "{:?} moved the story on", q);
        }
        tap(&mut g, Quick::History);
        assert_eq!(g.history, Some(0));
        press(&mut g, Input { back: true, ..Input::default() });
        // (skipping stops at a line not read before, unless it is to skip everything)
        g.settings.skip_all = true;
        tap(&mut g, Quick::Skip);
        tap(&mut g, Quick::Auto);
        assert!(g.skip_on && g.settings.auto);
        tap(&mut g, Quick::Skip);
        tap(&mut g, Quick::Auto);
        assert!(!g.skip_on && !g.settings.auto);
        assert_eq!(line(&g), at);
        // Back is a line back
        tap(&mut g, Quick::Back);
        assert_eq!(line(&g).as_deref(), Some("Cook may have seen it. Will you look?"));
        // a click anywhere else goes on, as ever (once the line, shown again, has been written out)
        settle(&mut g);
        click(&mut g, (W / 2, 300));
        settle(&mut g);
        assert_eq!(line(&g), at);
        // a story without a map or recipes has no buttons for them; and none while the text is hidden
        let mut g = game(STORY);
        begun(&mut g);
        assert!(g.quick_buttons().iter().all(|b| !matches!(b.0, Quick::Map | Quick::Craft)) && g.quick_buttons().len() == 9);
        press(&mut g, Input { hide: true, ..Input::default() });
        assert!(g.quick_buttons().is_empty());
        // over a choice too
        press(&mut g, Input::default());
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "choice");
        tap(&mut g, Quick::Back);
        assert_eq!(line(&g).as_deref(), Some("A second line."));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn f1_shows_the_controls_this_story_has_from_anywhere() {
        let mut g = game(STORY);
        press(&mut g, Input { help: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Help)));
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(g.menu.is_none() && g.kind() == "title" && !g.quit);
        begun(&mut g);
        press(&mut g, Input { help: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Help)));
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(g.menu.is_none() && g.confirm.is_none() && line(&g).as_deref() == Some("Hello there."));
        // a story without a map: M is the sound, not the map; no crafting, no places to explore
        let rows = g.controls_shown(false);
        assert!(rows.contains(&("M", "sound on and off")) && !rows.iter().any(|(_, a)| *a == "the map" || *a == "crafting" || a.starts_with("exploring")), "{:?}", rows);
        assert!(!rows.iter().any(|(k, _)| k.starts_with("WASD")), "no walking over paintings");
        // exploring a place
        let mut g = in_pantry();
        press(&mut g, Input { help: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Help)));
        press(&mut g, Input { help: true, ..Input::default() });
        assert!(g.menu.is_none() && g.exploring());
        // a story with everything; in a 3D place, the 3D presenter's keys
        let g = adventure();
        let rows = g.controls_shown(false);
        assert!(rows.contains(&("M", "the map")) && rows.contains(&("C", "crafting")) && !rows.iter().any(|(_, a)| *a == "sound on and off"));
        let rows = g.controls_shown(true);
        assert!(rows.iter().any(|(k, _)| k.starts_with("WASD")) && rows.contains(&("F2 (A over a painting)", "auto-advance on and off")));
        // the first New Game shows it by itself, once
        let dir = temp("first-help");
        let mut g = game(STORY);
        g.set_settings_file(dir.join("settings.txt"));
        press(&mut g, Input { advance: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Help)) && g.settings.seen_help);
        assert!(std::fs::read_to_string(dir.join("settings.txt")).unwrap().contains("seen_help=on"));
        g.to_title();
        g.menu = None;
        press(&mut g, Input { advance: true, ..Input::default() });
        assert!(g.menu.is_none() && g.kind() != "title");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_change_by_their_arrows_or_the_wheel_and_a_choice_goes_round() {
        let mut g = game(STORY);
        press(&mut g, Input { settings: true, ..Input::default() });
        assert_eq!(g.settings.music, 10);
        click(&mut g, mid(setting_arrow(3, -1)));
        assert_eq!(g.settings.music, 9);
        click(&mut g, mid(setting_arrow(3, 1)));
        click(&mut g, mid(setting_arrow(3, 1)));
        assert_eq!(g.settings.music, 10, "a number stops at its end");
        // the wheel over a row steps that row
        let voice = menu_layout(SETTING_ROWS.len()).2[4];
        press(&mut g, Input { scroll: -1, mouse: (W / 2, voice + 8), ..Input::default() });
        assert_eq!(g.settings.voice, 9);
        // the text speed goes round from the last to the first
        for _ in 0..3 {
            click(&mut g, mid(setting_arrow(0, 1)));
        }
        assert_eq!(g.settings.speed, 0);
        click(&mut g, mid(setting_arrow(0, -1)));
        assert_eq!(g.settings.speed, SPEEDS.len() - 1);
        // the text box, from solid to clear
        click(&mut g, mid(setting_arrow(8, -1)));
        assert_eq!((g.settings.box_alpha, g.setting_value(8).as_str()), (8, "80%"));
        assert!(matches!(g.menu, Some(Menu::Settings { sel: 8 })), "the clicks change values; they do not close the screen");
        assert_eq!(Settings::from_text(&g.settings.to_text()), g.settings);
    }

    #[test]
    fn a_right_click_hides_the_text_box_until_the_next_but_not_while_exploring() {
        let mut g = game(STORY);
        begun(&mut g);
        press(&mut g, Input { right_click: true, ..Input::default() });
        assert!(g.hidden && g.hide_ui);
        // (it holds: the story does not move on until it is shown again)
        g.update(&Input::default(), 5.0);
        assert!(g.hide_ui);
        press(&mut g, Input { right_click: true, ..Input::default() });
        assert!(!g.hidden);
        assert_eq!(line(&g).as_deref(), Some("Hello there."));
        // a click shows it again too, without going on
        press(&mut g, Input { right_click: true, ..Input::default() });
        press(&mut g, Input { click: true, ..Input::default() });
        assert!(!g.hidden && line(&g).as_deref() == Some("Hello there."));
        // exploring, a right click puts the item away and hides nothing
        let mut g = in_pantry();
        press(&mut g, Input { right_click: true, ..Input::default() });
        assert!(!g.hidden && !g.hide_ui);
        // Shift+Tab lights the thing before, the arrows the nearest that way
        let targets: Vec<Target> = g.explore_targets("pantry").into_iter().map(|t| t.0).collect();
        press(&mut g, Input { tab: true, ..Input::default() });
        press(&mut g, Input { tab: true, ..Input::default() });
        assert_eq!(g.exploring.focus.as_ref(), Some(&targets[1]));
        press(&mut g, Input { tab_back: true, ..Input::default() });
        assert_eq!(g.exploring.focus.as_ref(), Some(&targets[0]));
        press(&mut g, Input { tab_back: true, ..Input::default() });
        assert_eq!(g.exploring.focus.as_ref(), targets.last());
        // (from the shelf on the left, right is the cook in the middle, nearer than the box or the door)
        g.exploring.focus = Some(Target::Spot("shelf".into()));
        press(&mut g, Input { right: true, ..Input::default() });
        assert_eq!(g.exploring.focus, Some(Target::Talker("c".into())));
        press(&mut g, Input { up: true, ..Input::default() });
        assert_eq!(g.exploring.focus, Some(Target::Spot("box".into())), "up from her, the box high on the right");
        g.exploring.focus = Some(Target::Talker("c".into()));
        press(&mut g, Input { left: true, ..Input::default() });
        assert_eq!(g.exploring.focus, Some(Target::Spot("shelf".into())));
    }

    #[test]
    fn a_starting_state_sets_quests_hotspots_and_the_place_and_the_console_takes_them_too() {
        // --set quest.find=2: the quest done from the start, as the journal says
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        assert_eq!(g.set_preset(&[("quest.find".to_string(), 2), ("quest.nosuch".to_string(), 1)], None, &[], None).len(), 1);
        g.new_game();
        settle(&mut g);
        assert_eq!((g.vm.quest_status("find"), g.var("trust")), (2, 2), "its outcome follows from it");
        let lines: Vec<String> = g.quest_lines().into_iter().map(|l| l.1).collect();
        let done = lines.iter().position(|l| l == "COMPLETED").expect("a completed group");
        assert_eq!(lines[done + 1], "Find the brass key", "{:?}", lines);
        // --set quest.find=1 --time 19:00: its deadline (by 18:00) is the next one after the time
        // the run starts at, not after the story's own start, so it is not failed at once
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        assert!(g.set_preset(&[("quest.find".to_string(), 1)], Some("19:00"), &[], None).is_empty());
        g.new_game();
        settle(&mut g);
        assert_eq!((g.vm.quest_status("find"), g.vm.quest_due.get("find").copied()), (1, Some(24 * 60 + 18 * 60)));
        // and the other way: --time 06:00 makes it today's 18:00
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.set_preset(&[("quest.find".to_string(), 1)], Some("06:00"), &[], None);
        g.new_game();
        settle(&mut g);
        assert_eq!(g.vm.quest_due.get("find").copied(), Some(18 * 60));
        // Play with...: a quest done (or failed) and an objective of it ticked, in that order
        for end in [2, -1] {
            let mut g = game(include_str!("../assets/example_adventure.txt"));
            g.set_preset(&[("quest.find".to_string(), end), ("quest.find.search".to_string(), 1)], None, &[], None);
            g.new_game();
            settle(&mut g);
            assert_eq!((g.vm.quest_status("find"), g.var("quest.find.search")), (end, 1));
        }
        // --set spot.pantry.shelf=1: the shelf has been taken from already
        let mut g = game(ROOMS);
        assert!(g.set_preset(&[("spot.pantry.shelf".to_string(), 1)], None, &[], None).is_empty());
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        assert!(!g.explore_targets("pantry").iter().any(|t| t.0 == Target::Spot("shelf".into())));
        // --place: there from the start (until a scene goes somewhere)
        let mut g = game(STORY);
        assert_eq!(g.set_preset(&[], None, &[], Some("attic")).len(), 1);
        assert!(g.set_preset(&[], None, &[], Some("pantry")).is_empty());
        g.start_at("next");
        settle(&mut g);
        assert_eq!((g.bg.as_str(), g.vm.place.as_str()), ("pantry", "pantry"));
        // and every place the editor's Play with... offers: one with hotspots, though no scene
        // goes there, and a background the game paints itself
        let mut g = game("*start\nn: It is quiet.\nend Done | Done.\nspot cellar barrel | A barrel | 0.1 0.1 0.2 0.2 | look Old.\n");
        assert!(g.set_preset(&[], None, &[], Some("cellar")).is_empty());
        assert!(g.set_preset(&[], None, &[], Some("ballroom")).is_empty());
        assert_eq!(g.set_preset(&[], None, &[], Some("attic")).len(), 1);
        // the console's quest, meet, travel, craft and cutscene; set takes what --set takes
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.new_game();
        settle(&mut g);
        assert_eq!(g.run_console("quest find start"), ["The quest 'find' is taken up"]);
        assert_eq!(g.vm.quest_status("find"), 1);
        assert_eq!(g.run_console("quest find start"), ["The quest 'find' is under way already"]);
        assert_eq!(g.run_console("quest nosuch done"), ["The story has no quest called 'nosuch'"]);
        assert_eq!(g.run_console("meet find search"), ["Objective 'search' of 'find' met"]);
        assert!(g.vm.objective_met("find", "search"));
        assert_eq!(g.run_console("set visited.study 1"), ["visited.study is now 1"]);
        assert_eq!(g.run_console("set quest.nope 1"), ["The story has no property, event, goal, quest, objective, place, recipe, cutscene or hotspot called 'quest.nope'"]);
        let said = g.run_console("craft pie");
        assert!(said.len() == 1 && !said[0].starts_with("Made"), "the player has no flour: {:?}", said);
        assert_eq!(g.run_console("craft nosuch"), ["The story has no recipe called 'nosuch'"]);
        assert_eq!(g.run_console("quest find done"), ["The quest 'find' is completed"]);
        assert_eq!(g.vm.quest_status("find"), 2);
        assert!(g.decisions.iter().any(|d| d.kind == DecisionKind::Cheat && d.text == "quest find done") && g.stats.cheated);
        assert_eq!(g.run_console("cutscene bell"), ["Playing the cutscene 'bell'"]);
        assert!(g.vm.in_cutscene());
        assert_eq!(g.run_console("cutscene start"), ["The story has no cutscene called 'start'"]);
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.new_game();
        settle(&mut g);
        assert_eq!(g.run_console("travel study"), ["Gone to study"]);
        settle(&mut g);
        assert_eq!((g.vm.place.as_str(), g.var("visited.study")), ("study", 1));
        assert_eq!(g.run_console("travel moon"), ["The map has no place called 'moon'"]);
        // (in the study, with what a disguise takes, once it is known)
        g.run_console("set event.heard 1");
        assert_eq!(g.run_console("craft disguise"), ["Made: A disguise"]);
        assert_eq!(g.vm.has(&g.script, "p", "disguise"), 1);
    }

    const DEAD_END: &str = "title Dead end
clock 08:00 | 1
character p | Pip | #c8b4ff | p
character c | Cook | #ffb070 | c
player p
item rope | Rope | 0
holds p | rope 1
schedule c | 05:00 pantry
var trust | Trust | 1
spot pantry shelf | The shelf | 0.05 0.2 0.25 0.35 | look Jars.
spot pantry box | The box | 0.62 0.1 0.15 0.15 | look A box.
use pantry box | rope | say You tie it shut. | add trust -1
talk c | pantry | chat | when trust >= 1

*start
bg pantry
n: Look.
explore
n: Went on.
end Fell | .

*chat
end Chat | .
";

    #[test]
    fn a_change_made_away_from_the_place_plays_its_cutscene_before_going_on() {
        // the workbench makes a pie: the cook will not talk any more (the last way on), and a cutscene is due
        let story = "title Bench\nclock 08:00 | 1\ncharacter p | Pip | #c8b4ff | p\ncharacter c | Cook | #ffb070 | c\nplayer p\n\
            item flour | Flour\nitem pie | Pie\nholds p | flour 1\nschedule c | 05:00 pantry\nvar trust | Trust | 1\n\
            recipe pie | Pie | needs flour 1 | makes pie 1 | then add trust -1\n\
            spot pantry shelf | The shelf | 0.05 0.2 0.25 0.35 | look Jars.\ntalk c | pantry | chat | when trust >= 1\n\
            *start\nbg pantry\nn: Look.\nexplore\nn: Went on.\nend Fell | .\n*chat\nend Chat | .\n\
            *smell\ncutscene crafted.pie >= 1\nn: What a smell.\n";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        let player = g.script.player.clone();
        g.vm.craft(&g.script, &player, "pie").unwrap();
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("What a smell."));
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Went on."), "{}", g.kind());
    }

    #[test]
    fn a_way_on_that_takes_a_lever_pulled_twice_is_still_a_way_on() {
        let story = "title Lever\ncharacter p | Pip | #c8b4ff | p\nplayer p\nvar pulls | Pulls | 0\n\
            spot pantry lever | The lever | 0.1 0.1 0.2 0.2\nuse pantry lever |  | say Clunk. | add pulls 1\n\
            spot pantry gate | The gate | 0.5 0.1 0.2 0.2\nuse pantry gate |  | when pulls >= 3 | say Open. | goto cellar\n\
            *start\nbg pantry\nn: Look.\nexplore\nend Fell | .\n*cellar\nend Cellar | .\n";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        // (one pull, then another: still a way on, so the place stays open)
        for _ in 0..2 {
            g.explore_act("pantry", Target::Spot("lever".into()));
            settle(&mut g);
            g.update(&Input::default(), 0.1);
            assert_eq!(g.kind(), "explore", "{:?}", line(&g));
        }
        g.explore_act("pantry", Target::Spot("lever".into()));
        g.explore_act("pantry", Target::Spot("gate".into()));
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Open."));
    }

    #[test]
    fn an_explore_where_nothing_can_lead_on_goes_straight_on_then_or_later() {
        // nothing leads on to begin with (the cook will not talk): the story goes straight on, as played headless
        let mut g = game(&DEAD_END.replace("var trust | Trust | 1", "var trust | Trust | 0"));
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Went on."), "{}", g.kind());
        // something done there closes the last way on: what it said is read, then the story goes on
        let mut g = game(DEAD_END);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        g.exploring.held = Some("rope".into());
        g.explore_act("pantry", Target::Spot("box".into()));
        assert_eq!(line(&g).as_deref(), Some("You tie it shut."));
        settle(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Went on."));
        // ... and so does a change made elsewhere (the console, the workbench) while the place is open
        let mut g = game(DEAD_END);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        g.vm.vars.insert("trust".into(), 0);
        press(&mut g, Input::default());
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Went on."));
    }

    #[test]
    fn a_travel_map_with_no_place_open_any_more_goes_straight_on() {
        let story = "title Roads
var way | Way | 1
map Roads
map_place hall | The hall | 0.3 0.5 | scene hall | open way >= 1
map_place yard | The yard | 0.7 0.5 | scene yard | open way >= 2

*start
bg study
n: Pick.
travel
n: Went on.
end Done | .

*hall
end Hall | .

*yard
end Yard | .
";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "map");
        // (as making something on the map, or a cheat, might do)
        g.vm.vars.insert("way".into(), 0);
        press(&mut g, Input::default());
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Went on."));
    }

    #[test]
    fn a_save_made_exploring_an_edited_place_still_comes_back_to_the_explore() {
        let story = "title Hall
spot hall door | The door | 0.1 0.1 0.2 0.5 | look Out. | go out

*start
bg hall
n: hello
explore
n: past the explore
end Past | .

*out
end Out | .
";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        let text = g.save_text().unwrap();
        // the explore names its place now: the command is not the same, so the save finds its place by scene
        let edited = game(&story.replace("explore\n", "explore hall\n"));
        let (pc, note) = edited.resume_point(&save_pairs(&text)).unwrap();
        assert!(matches!(edited.script.cmds[pc], Cmd::Explore(_)), "{:?}", edited.script.cmds[pc]);
        assert!(note.is_some());
    }

    const NESTED: &str = "title Nested
var heat | Heat

*start
n: One.
add heat 1
n: Two.
n: Three.
n: Four.
end Done | .

*a
cutscene heat >= 1
n: A1.
event x
n: A2.
n: A3.
event x off

*b
cutscene event.x == 1
n: B.

*away
n: Away.
end Away | .
";

    #[test]
    fn a_skipped_cutscene_still_sets_off_the_cutscenes_it_would_have() {
        let mut g = game(NESTED);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A1."));
        g.update(&Input { back_held: true, ..Input::default() }, 0.5);
        g.update(&Input { back_held: true, ..Input::default() }, 0.6);
        assert_eq!(line(&g).as_deref(), Some("Three."));
        assert_eq!(g.vm.value(&g.script, "seen.b"), 1);
        let skipped: Vec<&str> = g.backlog.iter().map(|(_, t)| t.as_str()).collect();
        assert!(skipped.ends_with(&["A1.", "A2.", "B.", "A3.", "Three."]), "{:?}", skipped);
    }

    #[test]
    fn the_consoles_goto_leaves_a_cutscene_for_good() {
        let mut g = game(NESTED);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert!(g.vm.in_cutscene());
        g.console = Some(String::new());
        assert_eq!(g.run_console("goto away"), ["Gone to scene 'away'"]);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Away."));
        assert!(!g.vm.in_cutscene());
    }

    #[test]
    fn esc_alone_anywhere_in_a_cutscene_does_not_ask_about_the_title() {
        let story = "title Ask
var heat | Heat

*start
n: One.
add heat 1
n: Two.
end Done | .

*bell
cutscene heat >= 1
n: A.
choice
- Yes => yes
- No => yes

*yes
n: Yes.
";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A."));
        advance(&mut g);
        assert_eq!(g.kind(), "choice");
        assert!(g.vm.in_cutscene());
        g.dirty = true;
        press(&mut g, Input { back: true, back_held: true, ..Input::default() });
        assert!(g.confirm.is_none() && g.kind() == "choice");
    }

    #[test]
    fn a_save_keeps_the_bars_the_camera_and_the_veil() {
        let dir = temp("staging-save");
        let mut g = game(SKIPPED);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A."));
        press(&mut g, Input { save: true, ..Input::default() });
        g.new_game();
        settle(&mut g);
        quick_load(&mut g);
        assert_eq!(line(&g).as_deref(), Some("A."));
        assert!(g.vm.in_cutscene());
        assert_eq!((g.staging.bars.now(), g.staging.camera.each_ref().map(|e| e.now())), (1.0, [0.3, 0.4, 2.0]));
        // a veil a fade left down stays down
        let story = "title Dark\n\n*start\nbg hall\nn: Light.\nfade white\nn: Dark.\nend Done | .\n";
        let mut g = game(story);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!((line(&g).as_deref(), g.staging.veil.now()), (Some("Dark."), 1.0));
        press(&mut g, Input { save: true, ..Input::default() });
        g.new_game();
        settle(&mut g);
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!((line(&g).as_deref(), g.staging.veil.now(), g.staging.veil_col), (Some("Dark."), 1.0, WHITE));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_map_waits_out_a_pause_and_roaming_lifts_a_veil() {
        let story = "title Roam
map Roam | roam heat >= 0
var heat | Heat
map_place hall | The hall | 0.3 0.5 | scene hall

*start
bg study
n: one
wait 2
fade black
n: dark
end Done | .

*hall
n: in hall
end Hall | .
";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        press(&mut g, Input { advance: true, ..Input::default() });
        assert_eq!(g.kind(), "wait");
        press(&mut g, Input { map: true, ..Input::default() });
        assert!(g.menu.is_none(), "not during a pause");
        settle(&mut g);
        assert_eq!((line(&g).as_deref(), g.staging.veil.now()), (Some("dark"), 1.0));
        // roaming away from under the veil: the scene that would lift it is left for good
        press(&mut g, Input { map: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Map { .. })));
        advance(&mut g);
        assert_eq!((line(&g).as_deref(), g.staging.veil.now()), (Some("in hall"), 0.0));
    }

    #[test]
    fn more_items_than_fit_are_shown_a_page_at_a_time_and_any_two_go_together() {
        let story = "title Pockets
character p | Pip | #c8b4ff | p
player p
item a | A | 0
item b | B | 0
item c | C | 0
item d | D | 0
item e | E | 0
item f | F | 0
item g | G | 0
item h | H | 0
item gh | GH | 0
holds p | a 1 | b 1 | c 1 | d 1 | e 1 | f 1 | g 1 | h 1
recipe gh | GH | needs g 1, h 1 | makes gh 1
spot hall door | The door | 0.1 0.1 0.2 0.5 | look Out. | go out

*start
bg hall
n: hello
explore

*out
end Out | .
";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        let strip = |g: &Game| g.explore_targets("hall").into_iter().filter(|(t, _, _)| !matches!(t, Target::Spot(_))).collect::<Vec<_>>();
        // five items and a page turner in the last box (nothing is drawn over an item)
        let first = strip(&g);
        assert_eq!(first.len(), ITEMS_FIT);
        assert_eq!(first[5], (Target::More, item_rect(5), "More 1/2".to_string()));
        click_at(&mut g, item_at(5));
        let second: Vec<Target> = strip(&g).into_iter().map(|(t, _, _)| t).collect();
        assert_eq!(second, [Target::Item("f".into()), Target::Item("g".into()), Target::Item("h".into()), Target::More]);
        // the two past the sixth go together
        click_at(&mut g, item_at(1));
        click_at(&mut g, item_at(2));
        assert_eq!(said(&g).as_deref(), Some("Made: GH"));
        assert_eq!(g.vm.has(&g.script, "p", "gh"), 1);
        // I takes items in hand across pages, turning to the page each is on
        g.exploring.page = 0;
        for _ in 0..6 {
            press(&mut g, Input { ledger: true, ..Input::default() });
        }
        assert_eq!((g.exploring.held.as_deref(), g.exploring.page), (Some("f"), 1));
    }

    // ---- the decision log

    /// The decisions made, as (sort, what) pairs.
    fn decided(g: &Game) -> Vec<(DecisionKind, String)> {
        g.decisions.iter().map(|d| (d.kind, d.text.clone())).collect()
    }

    /// Play on as a headless run does, picking these options in turn (then the first), to an ending.
    fn play_through(g: &mut Game, picks: &[usize]) {
        let mut next = 0;
        for _ in 0..5000 {
            settle(g);
            match g.kind() {
                "ending" | "title" => return,
                "choice" => {
                    g.pick(picks.get(next).copied().unwrap_or(0));
                    next += 1;
                }
                "explore" => g.auto_explore(),
                _ => press(g, Input { advance: true, ..Input::default() }),
            }
        }
        panic!("never came to an ending");
    }

    #[test]
    fn each_choice_is_logged_with_what_was_asked_and_the_options_not_picked() {
        let dir = temp("decisions");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "choice");
        assert!(g.decisions.is_empty(), "nothing is logged until something is picked");
        g.pick(0);
        settle(&mut g);
        let d = g.decisions[0].clone();
        assert_eq!((d.kind, d.who.as_str(), d.asked.as_str(), d.text.as_str()), (DecisionKind::Choice, NARRATOR, "A second line.", "Go on"));
        assert_eq!((d.others.clone(), d.chapter.as_str(), d.scene.as_str(), d.clock), (vec!["Stop".to_string()], "One", "start", Some(g.vm.clock)));
        // a save holds the log; loading it puts it back as it was, never twice over
        press(&mut g, Input { save: true, ..Input::default() });
        advance(&mut g);
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("You went on."));
        assert_eq!(g.decisions, vec![d.clone()]);
        quick_load(&mut g);
        settle(&mut g);
        assert_eq!(g.decisions.len(), 1);
        // so the ending shows the whole run
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.ending_title(), Some("Done"));
        assert_eq!(g.decision_lines(), vec![format!("choice [start {}] \"A second line.\" -> Go on (not: Stop)", crate::script::time_text(d.clock.unwrap()))]);
        // the auto save made at the choice comes back to it with nothing yet logged, and picking again logs it once
        g.load_from(&dir.join("auto.sav"));
        settle(&mut g);
        assert_eq!((g.kind(), g.decisions.len()), ("choice", 0));
        g.pick(1);
        assert_eq!(decided(&g), [(DecisionKind::Choice, "Stop".to_string())]);
        // a new run starts a new log
        g.new_game();
        assert_eq!((g.decisions.len(), g.chapter.as_str()), (0, "One"), "(its first card is up already)");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_log_outlives_old_saves_and_edits_to_the_story() {
        let dir = temp("decisions-old");
        let mut g = game(STORY);
        g.set_save_dir(dir.clone(), None);
        begun(&mut g);
        advance(&mut g);
        advance(&mut g);
        g.pick(0);
        settle(&mut g);
        press(&mut g, Input { save: true, ..Input::default() });
        let text = std::fs::read_to_string(dir.join("quick.sav")).unwrap();
        assert!(text.contains("\ndecision=choice|One|start|") && text.contains("\nchapter=One\n"), "{}", text);
        // a save from before the log: it loads, with nothing logged
        let old: String = text.lines().filter(|l| !l.starts_with("decision=") && !l.starts_with("chapter=")).map(|l| format!("{}\n", l)).collect();
        std::fs::write(dir.join("slot1.sav"), old).unwrap();
        g.load_from(&dir.join("slot1.sav"));
        settle(&mut g);
        assert_eq!((line(&g).as_deref(), g.decisions.len()), (Some("You went on."), 0));
        // entries naming a scene and a speaker the story no longer has are shown as they were;
        // one of a sort this game does not know, or damaged, is let go
        let edited = format!("{}decision=choice|Gone|vanished|480|zz|Who goes there?|A friend|A foe\ndecision=wizardry|||||x|y\ndecision=choice|x\n", text);
        std::fs::write(dir.join("slot2.sav"), edited).unwrap();
        g.load_from(&dir.join("slot2.sav"));
        settle(&mut g);
        assert_eq!(g.decisions.len(), 2);
        assert_eq!((g.decisions[1].scene.as_str(), g.decisions[1].others.clone()), ("vanished", vec!["A foe".to_string()]));
        let rows = g.decision_rows();
        assert!(rows.iter().any(|r| r.name.as_ref().map_or(false, |(n, _)| n == "zz:") && r.text == "Who goes there?"));
        let mut c = Canvas::new(W, H);
        press(&mut g, Input { decisions: true, ..Input::default() });
        g.render(&mut c);
        // what a field holds comes back exactly, bars and backslashes too
        let d = Decision { kind: DecisionKind::Cheat, chapter: "A | B".into(), scene: "s".into(), clock: None, who: String::new(), asked: "a\\b".into(), text: "x\\/y|z".into(), others: vec!["".into(), "o|p".into()] };
        assert_eq!(Decision::from_save_text(&d.save_text()), Some(d));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn places_gone_to_things_made_quests_people_talked_to_and_cheats_are_logged_too() {
        // a place picked on the map at a travel block
        let mut g = adventure();
        advance(&mut g);
        assert_eq!(g.kind(), "map");
        let at = marker(&g, "study");
        press(&mut g, Input { mouse: at, mouse_moved: true, ..Input::default() });
        press(&mut g, Input { mouse: at, click: true, ..Input::default() });
        let log = decided(&g);
        assert_eq!(log.last(), Some(&(DecisionKind::Travel, "The study".to_string())));
        assert!(log.contains(&(DecisionKind::QuestTaken, "Find the brass key".to_string())), "{:?}", log);
        // something made at the workbench
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.set_preset(&[("event.heard".to_string(), 1)], None, &[], None);
        g.start_at("study_visit");
        settle(&mut g);
        press(&mut g, Input { craft: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        assert_eq!(decided(&g).iter().filter(|(k, _)| *k == DecisionKind::Made).collect::<Vec<_>>(), [&(DecisionKind::Made, "A disguise".to_string())], "a try that fails is not logged");
        // quests completed, over a whole run
        let mut g = game(include_str!("../assets/example_adventure.txt"));
        g.new_game();
        play_through(&mut g, &[]);
        assert!(decided(&g).contains(&(DecisionKind::QuestDone, "Go to the ball".to_string())), "{:?}", decided(&g));
        // two items put together, and someone talked to, in a place being explored
        let mut g = in_pantry();
        click_at(&mut g, SHELF);
        click_at(&mut g, item_at(2));
        click_at(&mut g, item_at(1));
        assert_eq!(said(&g).as_deref(), Some("Made: A sash"));
        click_at(&mut g, COOK);
        assert_eq!(decided(&g), [(DecisionKind::Made, "A sash".to_string()), (DecisionKind::Talk, "Cook".to_string())]);
        // cheat codes and console commands, but not help or what is not a command
        let mut g = game(CHEATS);
        g.new_game();
        settle(&mut g);
        press(&mut g, Input { console: true, ..Input::default() });
        type_in(&mut g, "help");
        type_in(&mut g, "nonsense");
        type_in(&mut g, "rosebud");
        type_in(&mut g, "give q key 1");
        assert_eq!(decided(&g), [(DecisionKind::Cheat, "rosebud (All the keys)".to_string()), (DecisionKind::Cheat, "give q key 1".to_string())]);
    }

    /// Chapters and scenes that open with a choice, said nothing to ask it.
    const ASKED: &str = "title Asked
*start
card One
n: First question?
choice
- Yes => two
- No => two

*two
card Two
choice
- Red => three
- Blue => three

*three
choice
- Up => four
- Down => four

*four
n: Last one?
choice
- A => done
- B => done

*done
end Done | Fine.
";

    /// Play ASKED to its ending picking the first option, loading the auto save at each card
    /// and choice first if `load`: what each choice was logged as asking.
    fn asked_through(load: bool) -> Vec<String> {
        let dir = temp(if load { "asked-load" } else { "asked" });
        let mut g = game(ASKED);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        let mut loaded = false;
        for _ in 0..200 {
            settle(&mut g);
            match g.kind() {
                "ending" => break,
                "card" | "choice" if load && !loaded => {
                    g.load_from(&dir.join("auto.sav"));
                    loaded = true;
                }
                "choice" => {
                    g.pick(0);
                    loaded = false;
                }
                _ => {
                    press(&mut g, Input { advance: true, ..Input::default() });
                    loaded = false;
                }
            }
        }
        assert!(g.ending_title().is_some());
        let _ = std::fs::remove_dir_all(dir);
        g.decisions.iter().map(|d| d.asked.clone()).collect()
    }

    #[test]
    fn a_choice_asks_only_what_was_said_since_the_last_card_or_choice_loaded_or_not() {
        // a chapter, and a scene gone to by a choice, that open with a choice ask nothing said before
        let straight = asked_through(false);
        assert_eq!(straight, ["First question?", "", "", "Last one?"]);
        // and loading the auto save at each card and choice first logs them all the same
        assert_eq!(asked_through(true), straight);
        // the way on from a place being explored asks nothing said before the place was explored
        let rooms = ROOMS.replace("*hall\nend Hall | .\n", "*hall\nchoice\n- On => opened\n- Back => opened\n");
        let mut g = game(&rooms);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(g.kind(), "explore");
        click_at(&mut g, DOOR);
        for _ in 0..5 {
            if g.kind() == "choice" {
                break;
            }
            advance(&mut g);
        }
        assert_eq!(g.kind(), "choice");
        g.pick(0);
        let d = g.decisions.iter().find(|d| d.kind == DecisionKind::Choice).unwrap();
        assert_eq!((d.asked.as_str(), d.text.as_str()), ("", "On"));
    }

    #[test]
    fn a_console_goto_is_logged_before_what_the_scene_gone_to_does_and_in_its_auto_save() {
        let dir = temp("goto-log");
        let story = CHEATS
            .replace("*start\nbg pantry\n", "*start\ncard One\nbg pantry\n")
            .replace("*other\n", "quest q2 | Second quest\nobjective q2 a | Do it\n\n*ch2\nquest start q2\ncard Two\nchoice\n- Go => other\n- Stay => other\n\n*other\n");
        let mut g = game(&story);
        g.set_save_dir(dir.clone(), None);
        g.new_game();
        settle(&mut g);
        advance(&mut g);
        assert_eq!(line(&g).as_deref(), Some("One."));
        press(&mut g, Input { console: true, ..Input::default() });
        type_in(&mut g, "goto ch2");
        assert_eq!(g.kind(), "card");
        // the goto first, then the quest the scene gone to started; both in the chapter it was typed in
        assert_eq!(decided(&g), [(DecisionKind::Cheat, "goto ch2".to_string()), (DecisionKind::QuestTaken, "Second quest".to_string())]);
        assert_eq!((g.decisions[0].chapter.as_str(), g.decisions[0].scene.as_str(), g.decisions[1].chapter.as_str()), ("One", "start", "One"));
        let headers: Vec<String> = g.decision_rows().into_iter().filter(|r| r.head).map(|r| r.text).collect();
        assert_eq!(headers, ["One"]);
        // the auto save made at the card it came to holds it, so loading that keeps it
        let auto = std::fs::read_to_string(dir.join("auto.sav")).unwrap();
        assert!(auto.contains("\ndecision=cheat|One|start|"), "{}", auto);
        g.load_from(&dir.join("auto.sav"));
        settle(&mut g);
        assert_eq!(decided(&g)[0], (DecisionKind::Cheat, "goto ch2".to_string()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn what_is_made_at_the_workbench_is_logged_before_the_quest_it_completes() {
        let story = "title Sew
character p | Pip | #ffb070 | p
player p
item cloth | Cloth | 0
item sash | Sash | 0
holds p | cloth 1
quest sew | Sew a sash
objective sew make | Make the sash | done crafted.sash >= 1
recipe sash | A sash | needs cloth 1 | makes sash 1

*start
bg pantry
quest start sew
n: Make it.
end Done | Fine.
";
        let mut g = game(story);
        g.new_game();
        settle(&mut g);
        assert_eq!(line(&g).as_deref(), Some("Make it."));
        press(&mut g, Input { craft: true, ..Input::default() });
        press(&mut g, Input { advance: true, ..Input::default() });
        assert_eq!(decided(&g), [(DecisionKind::QuestTaken, "Sew a sash".to_string()), (DecisionKind::Made, "A sash".to_string()), (DecisionKind::QuestDone, "Sew a sash".to_string())]);
    }

    #[test]
    fn a_long_ending_keeps_its_button_clear_of_its_words_and_press_enter() {
        let boxes_meet = |a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)| a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
        for n in 1..=18 {
            let (top, button) = ending_layout(n);
            let h = n as i32 * 30;
            let title = 40; // up to 40 letters at scale 4: wider than the screen's middle
            // what is drawn: the heading, the title, the rule, the words (up to the full width) and Press Enter
            let drawn = [
                (W / 2 - 13 * 8, top, 13 * 16, 16),
                ((W / 2 - title * 16).max(0), top + 40, (title * 32).min(W), 32),
                (W / 2 - 300, top + 92, 600, 2),
                (W / 2 - COLS as i32 * 8, top + 116, COLS as i32 * 16, h),
                (W / 2 - 11 * 8, top + 140 + h, 11 * 16, 16),
            ];
            for d in drawn {
                assert!(!boxes_meet(d, button), "{} lines: {:?} meets the button {:?}", n, d, button);
            }
            assert!(button.0 >= 0 && button.1 >= 0 && button.0 + button.2 <= W && button.1 + button.3 <= H, "{} lines", n);
        }
        // and a click on the button opens the page, wherever it is
        let long = "x ".repeat(60 * 16);
        let story = format!("title T\n*start\nend Long | {}\n", long.trim());
        let mut g = game(&story);
        g.new_game();
        settle(&mut g);
        assert_eq!(g.kind(), "ending");
        let (_, (bx, by, _, _)) = match &g.mode {
            Mode::Ending { lines, .. } => {
                assert!(lines.len() >= 15, "{}", lines.len());
                ending_layout(lines.len())
            }
            _ => unreachable!(),
        };
        press(&mut g, Input { mouse: (bx + 20, by + 10), click: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Decisions { .. })));
    }

    #[test]
    fn the_page_of_decisions_opens_at_an_ending_scrolls_and_closes_back_to_it() {
        let mut g = game(include_str!("../assets/story.txt"));
        g.new_game();
        play_through(&mut g, &[0, 1, 2, 1, 0, 2, 1]);
        assert!(g.ending_title().is_some());
        let n = g.decisions.len();
        assert!(n >= 7, "{:?}", decided(&g));
        // grouped under the chapter cards, a choice with what was asked, the pick on a band and the rest dimmed
        let rows = g.decision_rows();
        assert_eq!(rows[0].text, "Chapter One");
        assert!(rows.iter().any(|r| r.band) && rows.iter().all(|r| r.x + r.text.chars().count() as i32 * 16 <= DECISION_RIGHT), "nothing runs past the right edge");
        assert_eq!(g.decision_counts()[0], format!("{} choices", g.decisions.iter().filter(|d| d.kind == DecisionKind::Choice).count()));
        // not until the ending card has been up a moment
        g.update(&Input::default(), 2.0);
        press(&mut g, Input { decisions: true, ..Input::default() });
        let scroll = |g: &Game| match g.menu {
            Some(Menu::Decisions { scroll, .. }) => Some(scroll),
            _ => None,
        };
        assert_eq!(scroll(&g), Some(0));
        let (_, _, page) = g.decisions_layout();
        let most = rows.len() - page;
        press(&mut g, Input { down: true, ..Input::default() });
        assert_eq!(scroll(&g), Some(1));
        press(&mut g, Input { up: true, ..Input::default() });
        press(&mut g, Input { up: true, ..Input::default() });
        assert_eq!(scroll(&g), Some(0));
        press(&mut g, Input { page_down: true, down: true, ..Input::default() });
        assert_eq!(scroll(&g), Some(page - 1), "a page at a time, keeping a line in view");
        press(&mut g, Input { scroll: -1, ..Input::default() });
        assert_eq!(scroll(&g), Some((page + 2).min(most)));
        press(&mut g, Input { end: true, ..Input::default() });
        assert_eq!(scroll(&g), Some(most));
        press(&mut g, Input { down: true, ..Input::default() });
        assert_eq!(scroll(&g), Some(most), "no further than the bottom");
        press(&mut g, Input { page_up: true, scroll: 1, ..Input::default() });
        assert_eq!(scroll(&g), Some(most - (page - 1)));
        press(&mut g, Input { home: true, ..Input::default() });
        assert_eq!(scroll(&g), Some(0));
        // Esc closes it, back to the ending; the button opens it again, and Enter closes it
        press(&mut g, Input { back: true, ..Input::default() });
        assert_eq!((g.menu.is_none(), g.kind()), (true, "ending"));
        let (_, (bx, by, _, _)) = match &g.mode {
            Mode::Ending { lines, .. } => ending_layout(lines.len()),
            _ => unreachable!(),
        };
        press(&mut g, Input { mouse: (bx + 20, by + 10), click: true, ..Input::default() });
        assert_eq!(scroll(&g), Some(0));
        press(&mut g, Input { advance: true, ..Input::default() });
        assert_eq!((g.menu.is_none(), g.kind()), (true, "ending"));
        // and the ending goes on to the title as ever
        press(&mut g, Input { advance: true, ..Input::default() });
        assert_eq!(g.kind(), "title");
        // during play it is a page of the journal, and goes back there
        let mut g = adventure();
        press(&mut g, Input { journal: true, ..Input::default() });
        press(&mut g, Input { decisions: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Decisions { journal: Some(0), .. })));
        press(&mut g, Input { back: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Journal { tab: 0, .. })));
        let (jx, jy, _, _) = JOURNAL_DECISIONS;
        press(&mut g, Input { mouse: (jx + 10, jy + 10), click: true, ..Input::default() });
        assert!(matches!(g.menu, Some(Menu::Decisions { .. })));
        press(&mut g, Input { journal: true, ..Input::default() });
        assert!(g.menu.is_none(), "J closes the lot");
    }
}
