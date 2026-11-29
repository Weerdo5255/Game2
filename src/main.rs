//! Below Stairs, Above Stars - a sci-fi visual novel.
//!
//!   cargo run --release                    play
//!   cargo run --release -- --editor        open the visual story editor
//!   cargo run --release -- --help          every flag, grouped (the list is `FLAGS` below)
//!   cargo run -- --autoplay 0,1,2 --shots shots/
//!       headless playthrough, picking the listed option at each choice
//!       and saving screenshots (what it prints: see `headless`)

mod ai;
mod art;
mod brush;
mod audio;
mod comfy;
mod editor;
mod game;
mod gfx;
mod godot;
mod painting;
mod places;
mod script;
#[cfg(feature = "world3d")]
mod world3d;

use game::{Game, Input};
use gfx::{Canvas, H, W};
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::path::{Path, PathBuf};
use std::time::Instant;

const BUILT_IN_STORY: &str = include_str!("../assets/story.txt");

/// Every flag the game reads: (name, whether it takes a value, its group in
/// `--help`, and what it does: for a flag that takes a value, the value's
/// name first, then ": "). A flag not listed here is refused.
const FLAGS: &[(&str, bool, &str, &str)] = &[
    ("--story", true, "play", "FILE: the story to play (default assets/story.txt, else the one built in)"),
    ("--save-dir", true, "play", "DIR: keep saves in DIR (default: saves beside the story)"),
    ("--silent", false, "play", "no music or voices"),
    ("--window", true, "play", "WxH: the window's size to begin with, e.g. 800x450 (it can be resized)"),
    ("--screen", true, "play", "WxH: the screen's size, for fullscreen where it cannot be read"),
    ("--procedural", false, "play", "paint every picture, ignoring enhanced art"),
    ("--art-dir", true, "play", "DIR: load enhanced art from DIR"),
    ("--help", false, "play", "this list (also -h)"),
    ("--start", true, "starting state", "LABEL: begin at this scene"),
    ("--set", true, "starting state", "ID=N: begin with a property, event, goal, quest, place visited or hotspot used at N (repeatable)"),
    ("--time", true, "starting state", "HH:MM: begin at this time of day"),
    ("--has", true, "starting state", "WHO:THING=N: begin with someone holding N of a thing (repeatable)"),
    ("--place", true, "starting state", "NAME: begin in this place (on the map, one a scene goes to, one with hotspots, or a painted background)"),
    ("--autoplay", true, "headless & testing", "LIST: play with no window, taking these options (0,1,2...) at the choices, then 0"),
    ("--shots", true, "headless & testing", "DIR: with --autoplay, save screenshots into DIR"),
    ("--warnings", false, "headless & testing", "say the story's warnings as well as its errors (on stderr)"),
    ("--format-story", false, "headless & testing", "rewrite the story file in the editor's layout"),
    ("--editor", false, "editor", "open the story editor in the browser"),
    ("--port", true, "editor", "N: the editor's port (default 7878)"),
    ("--no-browser", false, "editor", "do not open a browser"),
    ("--stories", true, "editor", "DIR: the editor's library of stories (default stories)"),
    ("--comfy-dir", true, "editor", "DIR: the ComfyUI workflows (default comfyui)"),
    ("--job-timeout", true, "editor", "SECS: how long ComfyUI may take over one picture (default 1800)"),
    ("--export-godot", true, "export", "DIR: write the game as a Godot 4 project"),
    ("--godot-mode", true, "export", "MODE: 2d (all paintings), 3d (all 3D) or story (as the story says)"),
    ("--force", false, "export", "write the Godot project's scenes and pictures again"),
    ("--2d", false, "3D & VR", "show paintings even where the story asks for 3D"),
    ("--vr", false, "3D & VR", "the 3D world in a VR headset (a build with --features vr)"),
    ("--edit-world", false, "3D & VR", "[PLACE]: edit a place from inside it (a build with --features world3d)"),
    ("--render-painting", true, "art tools", "FILE: a painting file (paintings/NAME.json) as a picture"),
    ("--out", true, "art tools", "FILE: where --render-painting writes it (default painting.png)"),
    ("--style", true, "art tools", "NAME: the art style --render-painting paints it in"),
    ("--export-guides", true, "art tools", "DIR: write every painting as a PNG guide for the ComfyUI suite"),
    ("--playtest", false, "internal", "a run the editor starts: its saves are kept apart"),
    ("--ledger", false, "internal", "the \"who has what\" panel open from the start (for pictures)"),
    ("--world-shot", true, "internal", "FILE: a picture of the 3D world, then quit"),
    ("--world-shot-lines", true, "internal", "N: ... once this many lines have been shown (default 1)"),
];

/// The order `--help` gives the groups in.
const GROUPS: [&str; 8] = ["play", "starting state", "headless & testing", "editor", "export", "3D & VR", "art tools", "internal"];

/// How many letters must change to turn one word into the other.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (prev + (ca != *cb) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// The names nearest a misspelt one, nearest first (none that are far off).
fn nearest<'a>(word: &str, names: impl Iterator<Item = &'a str>, most: usize) -> Vec<&'a str> {
    let mut near: Vec<(usize, &str)> = names.map(|n| (edit_distance(word, n), n)).filter(|(d, n)| *d <= (n.len() / 3).max(2)).collect();
    near.sort();
    near.into_iter().take(most).map(|(_, n)| n).collect()
}

/// Check the command line against FLAGS: a flag not there, a value missing
/// (or a flag where the value should be). The first problem found, if any.
fn check_flags(args: &[String]) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        i += 1;
        if a == "-h" || !a.starts_with('-') || a.parse::<f64>().is_ok() {
            continue;
        }
        let Some((name, takes, _, help)) = FLAGS.iter().find(|f| f.0 == a) else {
            let near = nearest(a, FLAGS.iter().map(|f| f.0), 1);
            return Err(match near.first() {
                Some(n) => format!("unknown flag {} (did you mean {}?)", a, n),
                None => format!("unknown flag {} (--help lists them)", a),
            });
        };
        if *takes {
            match args.get(i) {
                Some(v) if !v.starts_with("--") => i += 1,
                _ => return Err(format!("{} needs a value: {} {}", name, name, help.split_once(':').map_or("", |(v, _)| v))),
            }
        } else if *name == "--edit-world" && args.get(i).map_or(false, |v| !v.starts_with('-')) {
            // (its place may be left out)
            i += 1;
        }
    }
    Ok(())
}

/// The `--help` text: every flag, by group.
fn help_text() -> String {
    let mut out = String::from("Below Stairs, Above Stars: a visual novel, and its story editor.\n\nusage: below-stairs [FLAGS]\n");
    for group in GROUPS {
        out += &format!("\n{}:\n", group);
        for (name, takes, _, help) in FLAGS.iter().filter(|f| f.2 == group) {
            // (a value's name, or an optional one in brackets, goes beside the flag)
            let (value, what) = match help.split_once(": ") {
                Some((v, w)) if *takes || v.starts_with('[') => (format!(" {}", v), w),
                _ => (String::new(), *help),
            };
            out += &format!("  {:<28}{}\n", format!("{}{}", name, value), what);
        }
    }
    out
}

/// A value read from the command line, or the program stops with a usage error (exit 2).
fn or_usage<T>(value: Option<T>, what: &str) -> T {
    value.unwrap_or_else(|| {
        eprintln!("{}", what);
        std::process::exit(2)
    })
}

/// `--window WxH`: a size at least 160x90.
fn parse_size(text: &str) -> Option<(usize, usize)> {
    let (w, h) = text.trim().split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?)).filter(|&(w, h): &(usize, usize)| w >= 160 && h >= 90)
}

/// `--autoplay 0,1,2`: the option to take at each choice (an empty list: always the first).
fn parse_picks(text: &str) -> Option<Vec<usize>> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect()
}

/// The story to play: the file named, else assets/story.txt (in the working
/// directory, then beside the executable), else the copy built in.
fn load_story(explicit: Option<PathBuf>) -> (String, String) {
    let mut candidates: Vec<PathBuf> = explicit.iter().cloned().collect();
    if explicit.is_none() {
        candidates.push(PathBuf::from("assets/story.txt"));
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
            candidates.push(dir.join("assets/story.txt"));
        }
    }
    for path in candidates {
        match std::fs::read_to_string(&path) {
            Ok(text) => return (text, path.display().to_string()),
            Err(e) if explicit.is_some() => {
                eprintln!("cannot read {}: {}", path.display(), e);
                std::process::exit(1);
            }
            Err(_) => {}
        }
    }
    (BUILT_IN_STORY.to_string(), "the built-in story".to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = check_flags(&args) {
        eprintln!("{}", e);
        std::process::exit(2);
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{}", help_text());
        return;
    }
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    // every value of a flag that may be given more than once
    let args_all = |name: &str| args.windows(2).filter(|w| w[0] == name).map(|w| w[1].clone()).collect::<Vec<String>>();
    let flag = |name: &str| args.iter().any(|a| a == name);

    if let Some(dir) = arg("--export-guides") {
        if let Err(e) = art::export_guides(Path::new(&dir)) {
            eprintln!("export failed: {}", e);
            std::process::exit(1);
        }
        return;
    }

    // a story's enhanced art lives beside it, in "enhanced"
    let beside_story = arg("--story").map(|s| comfy::enhanced_dir(Path::new(&s))).filter(|d| d.is_dir());
    let art_dir = if flag("--procedural") {
        None
    } else {
        arg("--art-dir").map(PathBuf::from).or(beside_story).or_else(|| if arg("--story").is_some() { None } else { art::find_enhanced_dir() })
    };

    if flag("--editor") {
        // the editor always works on a real file, created from the built-in story if need be
        let path = arg("--story").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("assets/story.txt"));
        if !path.exists() {
            let made = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, BUILT_IN_STORY));
            if let Err(e) = made {
                eprintln!("cannot create {}: {}", path.display(), e);
                std::process::exit(1);
            }
        }
        let options = editor::Options {
            story: path,
            stories: arg("--stories").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("stories")),
            comfy: arg("--comfy-dir").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("comfyui")),
            port: arg("--port").map_or(7878, |p| or_usage(p.parse().ok(), &format!("--port {}: not a port number", p))),
            procedural: flag("--procedural"),
            browser: !flag("--no-browser"),
            job_timeout: arg("--job-timeout").map_or(1800, |p| or_usage(p.parse().ok(), &format!("--job-timeout {}: not a number of seconds", p))),
        };
        if let Err(e) = editor::serve(options) {
            eprintln!("{}", e);
            std::process::exit(1);
        }
        return;
    }

    if let Some(file) = arg("--render-painting") {
        // a painting file (paintings/<name>.json) as a picture, to look at while editing it by hand
        let out = arg("--out").unwrap_or_else(|| "painting.png".into());
        let done = std::fs::read(&file).map_err(|e| e.to_string()).and_then(|bytes| {
            let mut p: painting::PaintingData = serde_json::from_slice(&bytes).map_err(|e| format!("not a painting: {}", e))?;
            if let Some(st) = arg("--style") {
                p.style = st;
            }
            p.clean();
            p.render().save_png(Path::new(&out), false)
        });
        match done {
            Ok(()) => println!("wrote {}", out),
            Err(e) => {
                eprintln!("{}: {}", file, e);
                std::process::exit(1);
            }
        }
        return;
    }
    let (text, source) = load_story(arg("--story").map(PathBuf::from));
    let (doc, errors) = script::Doc::parse(&text);
    if flag("--format-story") {
        // rewrite the story file in the editor's canonical layout
        let path = arg("--story").unwrap_or_else(|| "assets/story.txt".into());
        if !errors.is_empty() {
            eprintln!("not rewriting {}: it has lines that cannot be understood\n  {}", path, errors.join("\n  "));
            std::process::exit(1);
        }
        if let Err(e) = std::fs::write(&path, doc.to_text()) {
            eprintln!("cannot write {}: {}", path, e);
            std::process::exit(1);
        }
        println!("rewrote {}", path);
        return;
    }
    let mut errors: Vec<String> = errors;
    let story_path = arg("--story").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("assets/story.txt"));
    let bgs = painting::backgrounds_for(Some(&story_path));
    let bg_names: Vec<&str> = bgs.iter().map(String::as_str).collect();
    let problems = doc.problems(art::EXPRS, &bg_names, art::SPRITES);
    let said = |p: &script::Problem| if p.scene.is_empty() { p.msg.clone() } else { format!("scene '{}': {}", p.scene, p.msg) };
    errors.extend(problems.iter().filter(|p| p.level == "error").map(said));
    if !errors.is_empty() {
        eprintln!("problems in {}:\n  {}", source, errors.join("\n  "));
        eprintln!("open the editor to fix them:  below-stairs --editor --story {}", story_path.display());
        std::process::exit(1);
    }
    if flag("--warnings") {
        for p in problems.iter().filter(|p| p.level == "warning") {
            eprintln!("warning: {}", said(p));
        }
    }
    // (values that are wrong are said now, before anything starts, rather than quietly replaced)
    let size = arg("--window").map_or((W as usize, H as usize), |s| or_usage(parse_size(&s), &format!("--window {}: expected WxH, at least 160x90 (e.g. 800x450)", s)));
    let picks = arg("--autoplay").map(|list| or_usage(parse_picks(&list), &format!("--autoplay {}: expected the options to take, as numbers: 0,1,2", list)));
    let shot_lines = arg("--world-shot-lines").map_or(1, |n| or_usage(n.parse::<usize>().ok(), &format!("--world-shot-lines {}: not a number", n)));
    if let Some(dir) = arg("--export-godot") {
        // the game as a Godot project: its engine for showing the story, its editor for the pictures and places
        let story_file = arg("--story").map(PathBuf::from).or_else(|| Some(PathBuf::from("assets/story.txt")).filter(|p| p.is_file()));
        let Some(mode) = godot::Mode::parse(arg("--godot-mode").as_deref().unwrap_or("")) else {
            eprintln!("--godot-mode is 2d, 3d or story");
            std::process::exit(2);
        };
        match godot::export(Path::new(&dir), &doc, story_file.as_deref(), art_dir.as_deref(), flag("--force"), mode) {
            Ok(report) => {
                println!("{}: {} file(s) written, {} already there and left alone", dir, report.written.len(), report.kept.len());
                if !report.kept.is_empty() {
                    println!("  (kept as they are, since they may have been edited in Godot; --force writes them again)");
                }
                for note in &report.notes {
                    println!("  note: {}", note);
                }
                println!("open it with Godot 4.3 or later:  godot --path {} --editor     run it:  godot --path {}", dir, dir);
            }
            Err(e) => {
                eprintln!("export failed: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }
    let script = script::Script::compile(&doc);
    let start = arg("--start");
    if let Some(label) = &start {
        if !script.labels.contains_key(label) {
            let near = nearest(label, script.labels.keys().map(String::as_str), 3);
            match near.is_empty() {
                true => eprintln!("--start {}: the story has no scene called '{}'", label, label),
                false => eprintln!("--start {}: the story has no scene called '{}' (did you mean {}?)", label, label, near.join(", ")),
            }
            std::process::exit(2);
        }
    }

    // a story's own 3D places and models live in "world" beside it
    #[cfg(not(feature = "world3d"))]
    let _ = shot_lines;
    #[cfg_attr(not(feature = "world3d"), allow(unused_variables))]
    let world_dir = Some(places::world_dir(&arg("--story").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("assets/story.txt")))).filter(|d| d.is_dir()).map(|d| std::fs::canonicalize(&d).unwrap_or(d));
    if let Some(dir) = &art_dir {
        println!("enhanced art: {}", dir.display());
    }
    // sound lives beside the story, in "audio"; headless runs stay silent but log what would play
    // (a picture of a 3D place is a headless run too: it keeps no saves and reads no settings)
    let headless_run = arg("--autoplay").is_some() || arg("--world-shot").is_some();
    let story_file = arg("--story").map(PathBuf::from).or_else(|| Some(PathBuf::from("assets/story.txt")).filter(|p| p.is_file()));
    let sound = audio::Audio::new(story_file.map(|s| audio::audio_dir(&s)).filter(|_| !flag("--silent")), !headless_run);
    let mut game = Game::new(script, art_dir, sound);
    game.story_file = Some(story_path.clone());

    // a chosen starting state; what the story does not have is said and left out
    let (sets, has) = (parse_sets(&args_all("--set")), parse_has(&args_all("--has")));
    let mut unused: Vec<String> = sets.1.into_iter().chain(has.1).collect();
    unused.extend(game.set_preset(&sets.0, args_all("--time").last().map(String::as_str), &has.0, args_all("--place").last().map(String::as_str)));
    for problem in unused {
        eprintln!("ignored: {}", problem);
    }
    // saves and settings: a headless run keeps nothing unless told where
    // A run the editor starts to try a scene (--playtest) keeps its saves, and the lines it has
    // read, apart from the player's, so trying things out never replaces a real Auto save.
    let save_dir = arg("--save-dir").map(PathBuf::from).or_else(|| if headless_run { None } else { default_save_dir(&story_path).map(|d| if flag("--playtest") { d.join("playtest") } else { d }) });
    if let Some(dir) = save_dir {
        game.set_save_dir(dir, (!headless_run && !flag("--playtest")).then(|| PathBuf::from(game::LEGACY_SAVE)));
    }
    if !headless_run {
        if let Some(dir) = config_home() {
            game.set_settings_file(dir.join("below-stairs").join("settings.txt"));
        }
    }

    // (for pictures: the "who has what" panel open from the start)
    game.show_ledger(flag("--ledger"));
    if let Some(picks) = picks {
        // (the game is put away, its files written, before the exit code is given)
        let code = headless(game, picks, arg("--shots"), start.as_deref().unwrap_or("start"));
        std::process::exit(code);
    }
    if let Some(label) = &start {
        game.start_at(label);
    }
    // a story with places marked 3D is shown by the 3D engine, if this build has one
    if flag("--vr") {
        if !cfg!(feature = "vr") {
            eprintln!("--vr needs a build with the VR feature: cargo run --release --features vr -- --vr");
        } else if flag("--2d") {
            eprintln!("--2d and --vr were both given: showing the ordinary 2D window (leave out --2d for the headset)");
        }
    }
    // (in a headset every story is shown by the 3D engine: paintings hang on a panel)
    // --edit-world [PLACE]: edit a place from inside it (that one, or the first 3D place the story shows)
    let edit_world = flag("--edit-world").then(|| arg("--edit-world").filter(|p| !p.starts_with('-')));
    if let Some(Some(place)) = &edit_world {
        if !bg_names.contains(&place.as_str()) {
            eprintln!("--edit-world: there is no place called '{}' (places: {})", place, bg_names.join(", "));
            std::process::exit(1);
        }
    }
    if edit_world.is_some() && (!cfg!(feature = "world3d") || flag("--2d")) {
        eprintln!("--edit-world needs a build with the 3D engine (--features world3d) and no --2d");
        std::process::exit(2);
    }
    if (game.has_world() || (flag("--vr") && cfg!(feature = "vr")) || edit_world.is_some()) && !flag("--2d") {
        #[cfg(feature = "world3d")]
        {
            let shot = arg("--world-shot").map(|file| (file, shot_lines));
            if shot.is_some() && start.is_none() {
                game.new_game();
            }
            // (saved where the editor keeps the story's places, made if need be)
            let edit = edit_world.map(|place| world3d::Edit { place, save_to: places::world_dir(&story_path) });
            world3d::run(game, world3d::Options { title: "Below Stairs, Above Stars".into(), size, shot, vr: flag("--vr"), world_dir: world_dir.clone(), edit });
            return;
        }
        #[cfg(not(feature = "world3d"))]
        eprintln!("this story has places marked 3D, but this build has no 3D engine: showing their paintings (build with --features world3d)");
    }
    if arg("--world-shot").is_some() {
        // asked for a picture of the 3D world, which this run cannot show
        eprintln!("--world-shot needs a story with a place marked 3D, a build with --features world3d, and no --2d");
        std::process::exit(2);
    }
    if let Err(e) = windowed(game, size) {
        eprintln!("could not open a window: {}", e);
        std::process::exit(1);
    }
}

/// `--set ID=N` values: (id, n) pairs, and what could not be read.
fn parse_sets(values: &[String]) -> (Vec<(String, i32)>, Vec<String>) {
    let mut out = (Vec::new(), Vec::new());
    for v in values {
        match v.split_once('=').and_then(|(id, n)| Some((id.trim().to_string(), n.trim().parse::<i32>().ok()?))) {
            Some(pair) if !pair.0.is_empty() => out.0.push(pair),
            _ => out.1.push(format!("--set {}: expected ID=N with N a whole number", v)),
        }
    }
    out
}

/// `--has WHO:THING=N` values: (who, thing, n), and what could not be read.
fn parse_has(values: &[String]) -> (Vec<(String, String, i32)>, Vec<String>) {
    let mut out = (Vec::new(), Vec::new());
    for v in values {
        let parsed = v.split_once('=').and_then(|(k, n)| {
            let (who, thing) = k.split_once(':')?;
            Some((who.trim().to_string(), thing.trim().to_string(), n.trim().parse::<i32>().ok()?))
        });
        match parsed {
            Some(t) if !t.0.is_empty() && !t.1.is_empty() => out.0.push(t),
            _ => out.1.push(format!("--has {}: expected WHO:THING=N with N a whole number", v)),
        }
    }
    out
}

/// A folder from an XDG variable, else under the home folder.
fn user_dir(var: &str, under_home: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| PathBuf::from(h).join(under_home)))
}

fn config_home() -> Option<PathBuf> {
    user_dir("XDG_CONFIG_HOME", ".config")
}

/// Where a story keeps its saves: in "saves" beside the story file, so they
/// go where it goes (in "saves/<name>" for a story file not called story.txt,
/// so two stories in one folder keep apart). The built-in story, which has
/// no file, keeps them in the user's data folder.
fn default_save_dir(story: &Path) -> Option<PathBuf> {
    if !story.is_file() {
        return user_dir("XDG_DATA_HOME", ".local/share").map(|d| d.join("below-stairs").join("built-in"));
    }
    let dir = story.parent().unwrap_or(Path::new(".")).join("saves");
    let stem = story.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Some(if stem == "story" || stem.is_empty() { dir } else { dir.join(stem) })
}

/// The next free screenshot_NNNN.png in a folder.
fn next_screenshot(dir: &Path) -> PathBuf {
    (1..).map(|i| dir.join(format!("screenshot_{:04}.png", i))).find(|p| !p.exists()).unwrap()
}

/// The size of the screen, for a fullscreen window: minifb cannot say, so
/// ask the display driver (Linux), else assume an ordinary 1080p screen.
fn screen_size() -> (usize, usize) {
    // told, by --screen WxH or BELOW_STAIRS_SCREEN (the only way off Linux, where it cannot be read)
    let args: Vec<String> = std::env::args().collect();
    let given = args.iter().position(|a| a == "--screen").and_then(|i| args.get(i + 1)).cloned();
    let told = given.or_else(|| std::env::var("BELOW_STAIRS_SCREEN").ok()).and_then(|s| {
        let (w, h) = s.trim().split_once('x')?;
        Some((w.trim().parse::<usize>().ok()?, h.trim().parse::<usize>().ok()?))
    });
    if let Some((w, h)) = told.filter(|&(w, h)| (320..=16384).contains(&w) && (200..=16384).contains(&h)) {
        return (w, h);
    }
    let from_drm = || -> Option<(usize, usize)> {
        for e in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
            // a screen that is plugged in and switched on (a connected but disabled output is not the one in use)
            let connected = std::fs::read_to_string(e.path().join("status")).map_or(false, |s| s.trim() == "connected")
                && std::fs::read_to_string(e.path().join("enabled")).map_or(true, |s| s.trim() == "enabled");
            let modes = std::fs::read_to_string(e.path().join("modes")).unwrap_or_default();
            if let (true, Some((w, h))) = (connected, modes.lines().next().and_then(|m| m.split_once('x'))) {
                return Some((w.parse().ok()?, h.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?));
            }
        }
        None
    };
    from_drm().unwrap_or((1920, 1080))
}

/// A window: ordinary and resizable, or borderless over the whole screen.
fn open_window(size: (usize, usize), fullscreen: bool) -> Result<Window, minifb::Error> {
    let mut window = if fullscreen {
        let (w, h) = screen_size();
        let opts = WindowOptions { borderless: true, topmost: true, resize: false, ..WindowOptions::default() };
        let mut window = Window::new("Below Stairs, Above Stars", w, h, opts)?;
        window.set_position(0, 0);
        window
    } else {
        Window::new("Below Stairs, Above Stars", size.0, size.1, WindowOptions { resize: true, ..WindowOptions::default() })?
    };
    window.set_target_fps(60);
    Ok(window)
}

/// Where the frame sits inside a window of the given size: (scale, x offset, y offset).
fn letterbox(ww: usize, wh: usize) -> (f32, f32, f32) {
    let (fw, fh) = (W as f32, H as f32);
    let s = (ww as f32 / fw).min(wh as f32 / fh).max(0.01);
    (s, (ww as f32 - fw * s) / 2.0, (wh as f32 - fh * s) / 2.0)
}

/// Letters typed into the window, collected for the console between frames.
struct Typed(std::rc::Rc<std::cell::RefCell<String>>);

impl minifb::InputCallback for Typed {
    fn add_char(&mut self, ch: u32) {
        if let Some(ch) = char::from_u32(ch).filter(|c| !c.is_control()) {
            self.0.borrow_mut().push(ch);
        }
    }
}

/// Scale the frame into a window-sized buffer, keeping its aspect ratio.
/// (Done here rather than by minifb, whose aspect-preserving mode crashes.)
fn present(canvas: &Canvas, out: &mut Vec<u32>, ww: usize, wh: usize) {
    out.clear();
    out.resize(ww * wh, 0);
    let (s, ox, oy) = letterbox(ww, wh);
    let src_x: Vec<Option<usize>> = (0..ww)
        .map(|x| Some(((x as f32 + 0.5 - ox) / s).floor()).filter(|v| *v >= 0.0 && *v < W as f32).map(|v| v as usize))
        .collect();
    for y in 0..wh {
        let sy = ((y as f32 + 0.5 - oy) / s).floor();
        if sy < 0.0 || sy >= H as f32 {
            continue;
        }
        let row = &canvas.px[sy as usize * W as usize..][..W as usize];
        for (px, sx) in out[y * ww..][..ww].iter_mut().zip(&src_x) {
            if let Some(sx) = sx {
                *px = row[*sx];
            }
        }
    }
}

fn windowed(mut game: Game, size: (usize, usize)) -> Result<(), minifb::Error> {
    let (fw, fh) = (W as usize, H as usize);
    let mut fullscreen = game.settings.fullscreen;
    let mut window = open_window(size, fullscreen)?;
    let typed = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    window.set_input_callback(Box::new(Typed(typed.clone())));
    let mut scaled = Vec::new();
    let mut canvas = Canvas::new(W, H);
    let mut last = Instant::now();
    let (mut was_down, mut last_mouse) = (false, (0, 0));
    // (a right click hides the text box until the next one: the game keeps that; Tab hides it while held)
    let mut was_right = false;

    while window.is_open() && !game.quit {
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        let pressed = |keys: &[Key]| keys.iter().any(|k| window.is_key_pressed(*k, KeyRepeat::No));
        let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
        let down = window.get_mouse_down(MouseButton::Left);
        let right = window.get_mouse_down(MouseButton::Right);
        let right_click = right && !was_right;
        was_right = right;
        // map window coordinates to the letterboxed frame
        let (ww, wh) = window.get_size();
        let (ww, wh) = (ww.max(1), wh.max(1));
        let (s, ox, oy) = letterbox(ww, wh);
        let mouse = window
            .get_mouse_pos(MouseMode::Pass)
            .map(|(x, y)| (((x - ox) / s) as i32, ((y - oy) / s) as i32))
            .unwrap_or(last_mouse);
        let wheel = window.get_scroll_wheel().map_or(0.0, |(_, dy)| dy);
        let inp = Input {
            advance: pressed(&[Key::Space, Key::Enter, Key::Z]),
            up: pressed(&[Key::Up, Key::W]),
            down: pressed(&[Key::Down, Key::S, Key::PageDown]),
            left: pressed(&[Key::Left]),
            right: pressed(&[Key::Right]),
            skip: window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl),
            skip_toggle: pressed(&[Key::K]),
            // (F2 too, as in a 3D place, where A walks)
            auto_toggle: pressed(&[Key::A, Key::F2]),
            save: pressed(&[Key::F5]) && !shift,
            load: pressed(&[Key::F9]) && !shift,
            save_menu: pressed(&[Key::F5]) && shift,
            load_menu: pressed(&[Key::F9]) && shift,
            settings: pressed(&[Key::O]),
            fullscreen: pressed(&[Key::F11]),
            mute: pressed(&[Key::M]),
            ledger: pressed(&[Key::I]),
            history: pressed(&[Key::H]),
            // Page Up opens the history and goes back through it, as the wheel does
            scroll: if wheel > 0.0 || pressed(&[Key::PageUp]) { 1 } else if wheel < 0.0 { -1 } else { 0 },
            // (exploring a place, Tab picks the next hotspot instead)
            hide: window.is_key_down(Key::Tab) && !game.exploring(),
            console: pressed(&[Key::Backquote, Key::F8]),
            // (whatever was typed since the last frame; only the console reads it)
            text: std::mem::take(&mut *typed.borrow_mut()),
            submit: pressed(&[Key::Enter, Key::NumPadEnter]),
            erase: window.is_key_pressed(Key::Backspace, KeyRepeat::Yes),
            stats: pressed(&[Key::T]),
            journal: pressed(&[Key::J]),
            decisions: pressed(&[Key::L]),
            page_up: pressed(&[Key::PageUp]),
            page_down: pressed(&[Key::PageDown]),
            home: pressed(&[Key::Home]),
            end: pressed(&[Key::End]),
            craft: pressed(&[Key::C]),
            // (M is the map in a story that has one, the sound otherwise)
            map: pressed(&[Key::M]),
            yes: pressed(&[Key::Y]),
            no: pressed(&[Key::N]),
            back: pressed(&[Key::Escape]),
            back_held: window.is_key_down(Key::Escape),
            tab: pressed(&[Key::Tab]) && !shift,
            tab_back: pressed(&[Key::Tab]) && shift,
            right_click,
            // F1, or ? (Shift and the / key)
            help: pressed(&[Key::F1]) || (shift && pressed(&[Key::Slash])),
            // (the console, while it is open, takes Backspace as rubbing out instead)
            back_line: pressed(&[Key::Backspace]),
            delete: pressed(&[Key::Delete, Key::X]),
            click: down && !was_down,
            mouse,
            mouse_moved: mouse != last_mouse,
        };
        was_down = down;
        last_mouse = mouse;

        game.update(&inp, dt);
        game.render(&mut canvas);
        if pressed(&[Key::F12]) {
            // the frame as drawn, at its own size, whatever the window's
            let dir = Path::new("screenshots");
            let path = next_screenshot(dir);
            let msg = match std::fs::create_dir_all(dir).map_err(|e| e.to_string()).and_then(|_| canvas.save_png(&path, false)) {
                Ok(()) => format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()),
                Err(e) => format!("Screenshot failed: {}", e),
            };
            game.notify(&msg);
        }
        if game.settings.fullscreen != fullscreen {
            // minifb cannot change a window's mode: a new window takes its place
            fullscreen = game.settings.fullscreen;
            window = open_window(size, fullscreen)?;
            window.set_input_callback(Box::new(Typed(typed.clone())));
            continue;
        }
        if (ww, wh) == (fw, fh) {
            window.update_with_buffer(&canvas.px, fw, fh)?;
        } else {
            present(&canvas, &mut scaled, ww, wh);
            window.update_with_buffer(&scaled, ww, wh)?;
        }
    }
    Ok(())
}

/// How many steps a headless run takes before it gives up on coming to an ending.
const STEP_LIMIT: usize = 100_000;
/// How many steps in a row may go by with nothing moving before a run counts as stalled.
const STALL_STEPS: usize = 1_000;

/// Play the story with no window, optionally writing screenshots. It prints
/// `picked: <scene> <i> of <n>` at each choice; and at the ending
/// `ending: <title> | <scene>`, then `vars:`, `quests:`, `holdings:` and
/// `clock:` lines (see `Game::summary`), with `schedule:`, `exchanges:`,
/// `goals:` and `sound:` before it and a `decision:` line per decision after.
/// With no ending (back at the title, too many steps, nothing moving):
/// `no ending reached: <why> after N lines, last scene X`. The exit code: 0 for
/// an ending, 1 for none.
fn headless(mut game: Game, picks: Vec<usize>, shots: Option<String>, start: &str) -> i32 {
    let mut canvas = Canvas::new(W, H);
    let (mut next_pick, mut says, mut n) = (0, 0, 0);
    let shoot_to = |canvas: &Canvas, path: String| {
        if let Err(e) = canvas.save_png(Path::new(&path), false) {
            eprintln!("{}", e);
            std::process::exit(1);
        }
    };
    if let Some(dir) = &shots {
        if let Err(e) = std::fs::create_dir_all(dir) {
            eprintln!("--shots {}: cannot make the folder: {}", dir, e);
            return 1;
        }
        game.update(&Input::default(), 1.0);
        game.render(&mut canvas);
        shoot_to(&canvas, format!("{}/000_title.png", dir));
    }
    // (a headless run never goes back a line, so it keeps no points to go back to)
    game.keep_rollback = false;
    game.start_at(start);
    let no_ending = |game: &Game, why: &str| {
        println!("no ending reached: {} after {} lines, last scene {}", why, game.lines_begun, game.scene());
        1
    };
    let (mut last, mut still) = (None, 0);
    for _ in 0..STEP_LIMIT {
        // let fades and the typewriter finish
        game.update(&Input::default(), 5.0);
        game.update(&Input::default(), 5.0);
        let kind = game.kind();
        let shoot = match kind {
            "say" => {
                says += 1;
                says % 4 == 1
            }
            _ => true,
        };
        if let (Some(dir), true) = (&shots, shoot) {
            n += 1;
            game.render(&mut canvas);
            shoot_to(&canvas, format!("{}/{:03}_{}.png", dir, n, kind));
        }
        match kind {
            "choice" => {
                let options = game.options();
                let i = picks.get(next_pick).copied().unwrap_or(0).min(options.saturating_sub(1));
                println!("picked: {} {} of {}", game.scene(), i, options);
                game.pick(i);
                next_pick += 1;
            }
            "ending" => {
                if !game.moves.is_empty() {
                    println!("schedule: {}", game.moves.join("; "));
                }
                if !game.exchanges.is_empty() {
                    println!("exchanges: {}", game.exchanges.join("; "));
                }
                if !game.goal_log.is_empty() {
                    println!("goals: {}", game.goal_log.join("; "));
                }
                if !game.audio.log.is_empty() {
                    let voiced = game.audio.log.iter().filter(|l| l.starts_with("voice ")).count();
                    let music: Vec<&str> = game.audio.log.iter().filter(|l| l.starts_with("music ")).map(|l| &l[6..]).collect();
                    println!("sound: {} voiced line(s); music: {}", voiced, if music.is_empty() { "none".to_string() } else { music.join(", ") });
                }
                println!("ending: {} | {}", game.ending_title().unwrap_or("?"), game.scene());
                for line in game.summary() {
                    println!("{}", line);
                }
                // every decision the run made, in order, as the page at the end lists them
                for line in game.decision_lines() {
                    println!("decision: {}", line);
                }
                return 0;
            }
            "title" => return no_ending(&game, "returned to title"),
            // (a place to explore: the first thing there that leads on)
            "explore" => game.auto_explore(),
            _ => game.update(&Input { advance: true, ..Input::default() }, 0.0),
        }
        // (nothing moving: the same thing on screen, at the same point, with no new line)
        let now = (kind, game.progress());
        if last == Some(now) {
            still += 1;
            if still >= STALL_STEPS {
                return no_ending(&game, "stalled");
            }
        } else {
            (last, still) = (Some(now), 0);
        }
    }
    no_ending(&game, "step limit")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_values_are_read_and_bad_ones_reported() {
        let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (sets, bad) = parse_sets(&strs(&["heat=3", " peace = -2 ", "event.alarm=1", "trust", "favor=lots"]));
        assert_eq!(sets, vec![("heat".to_string(), 3), ("peace".to_string(), -2), ("event.alarm".to_string(), 1)]);
        assert_eq!(bad.len(), 2);
        let (has, bad) = parse_has(&strs(&["m:key=2", "q.key=1", ":key=1"]));
        assert_eq!(has, vec![("m".to_string(), "key".to_string(), 2)]);
        assert_eq!(bad.len(), 2);
    }

    #[test]
    fn every_flag_read_is_listed_and_others_are_refused() {
        // (every "--name" written in this file, outside its tests, is a flag the game reads)
        let source = include_str!("main.rs");
        let code = &source[..source.find("#[cfg(test)]").unwrap()];
        for part in code.split("\"--").skip(1) {
            let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            if name.is_empty() {
                continue;
            }
            assert!(FLAGS.iter().any(|f| f.0 == format!("--{}", name)), "--{} is read but not in FLAGS", name);
        }
        let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(check_flags(&strs(&["--autplay", "0"])), Err("unknown flag --autplay (did you mean --autoplay?)".to_string()));
        assert!(check_flags(&strs(&["--story"])).unwrap_err().contains("needs a value"));
        assert!(check_flags(&strs(&["--story", "--silent"])).unwrap_err().contains("needs a value"));
        assert_eq!(check_flags(&strs(&["--story", "s.txt", "--set", "heat=-2", "--edit-world", "yard", "--autoplay", "", "-h"])), Ok(()));
        assert!(check_flags(&strs(&["--frobnicate"])).unwrap_err().ends_with("(--help lists them)"));
        // the values that used to fall back quietly
        assert_eq!((parse_size("800x450"), parse_size("80x45"), parse_size("big")), (Some((800, 450)), None, None));
        assert_eq!((parse_picks("0, 2,1"), parse_picks(""), parse_picks("0,x")), (Some(vec![0, 2, 1]), Some(vec![]), None));
        // every group is in the help, and every flag
        let help = help_text();
        assert!(FLAGS.iter().all(|f| help.contains(f.0) && GROUPS.contains(&f.2)), "{}", help);
        assert_eq!(nearest("strat", ["start", "stop", "hall"].into_iter(), 3), ["start"]);
    }

    #[test]
    fn a_story_that_loops_reaches_the_step_limit_quickly() {
        // (each turn of the loop is a decision; were a whole save kept for going back at each
        // line, a headless run of it would take minutes to give up)
        let text = "*start\nbg pantry\nq: Round again.\nchoice\n- Again => start\n- Again => start\n";
        let (doc, errors) = script::Doc::parse(text);
        assert!(errors.is_empty(), "{:?}", errors);
        let game = Game::new(script::Script::compile(&doc), None, audio::Audio::new(None, false));
        let begun = Instant::now();
        assert_eq!(headless(game, vec![], None, "start"), 1);
        assert!(begun.elapsed().as_secs() < 20, "took {:?}", begun.elapsed());
    }

    #[test]
    fn saves_live_beside_the_story_and_screenshots_take_the_next_number() {
        let dir = std::env::temp_dir().join(format!("bsas-main-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("story.txt"), "").unwrap();
        std::fs::write(dir.join("other.txt"), "").unwrap();
        assert_eq!(default_save_dir(&dir.join("story.txt")), Some(dir.join("saves")));
        assert_eq!(default_save_dir(&dir.join("other.txt")), Some(dir.join("saves").join("other")));
        assert_eq!(next_screenshot(&dir), dir.join("screenshot_0001.png"));
        std::fs::write(dir.join("screenshot_0001.png"), "").unwrap();
        assert_eq!(next_screenshot(&dir), dir.join("screenshot_0002.png"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
