//! Below Stairs, Above Stars - a sci-fi visual novel.
//!
//!   cargo run --release                    play
//!   cargo run --release -- --editor        open the visual story editor
//!       (--port N, --no-browser, --stories DIR, --comfy-dir DIR)
//!   cargo run --release -- --story FILE    use another story file
//!   cargo run --release -- --start LABEL   begin at a scene
//!   cargo run --release -- --silent        no music or voices
//!   cargo run --release -- --start LABEL --set ID=N --time HH:MM --has WHO:THING=N
//!       begin in a chosen state (each repeatable; the editor's "play from here with...")
//!   cargo run --release -- --save-dir DIR  keep saves in DIR (default: "saves" beside the story)
//!   cargo run --release -- --export-godot godot   write the game as a Godot 4 project (--force to overwrite scenes and pictures;
//!                                                 --godot-mode 2d or 3d for a game that is all paintings, or all 3D)
//!   cargo run --release --features world3d   places marked 3D become a world to walk through
//!   cargo run --release --features world3d -- --edit-world [PLACE]
//!       edit a place from inside it (with --vr: in a headset), saved as the story's world/PLACE.json
//!   cargo run --release -- --2d            show paintings even where the story asks for 3D
//!   cargo run --release --features vr -- --vr   the same world in a VR headset (OpenXR)
//!   cargo run --release -- --format-story  tidy the story file's layout
//!   cargo run --release -- --procedural    ignore assets/enhanced
//!   cargo run --release -- --art-dir DIR   load enhanced art from DIR
//!   cargo run --release -- --window 800x450  initial window size (resizable)
//!   cargo run --release -- --export-guides DIR
//!       write every painting as a PNG guide for the ComfyUI suite
//!   cargo run -- --autoplay 0,1,2 --shots shots/
//!       headless playthrough, picking the listed option at each choice
//!       and saving screenshots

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
            port: arg("--port").and_then(|p| p.parse().ok()).unwrap_or(7878),
            procedural: flag("--procedural"),
            browser: !flag("--no-browser"),
            job_timeout: arg("--job-timeout").and_then(|p| p.parse().ok()).unwrap_or(1800),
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
    errors.extend(
        doc.problems(art::EXPRS, &bg_names, art::SPRITES)
            .into_iter()
            .filter(|p| p.level == "error")
            .map(|p| if p.scene.is_empty() { p.msg } else { format!("scene '{}': {}", p.scene, p.msg) }),
    );
    if !errors.is_empty() {
        eprintln!("problems in {}:\n  {}", source, errors.join("\n  "));
        eprintln!("open the editor to fix them:  --editor");
        std::process::exit(1);
    }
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
            eprintln!("no scene called '{}'", label);
            std::process::exit(1);
        }
    }

    // a story's own 3D places and models live in "world" beside it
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
    unused.extend(game.set_preset(&sets.0, args_all("--time").last().map(String::as_str), &has.0));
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
    if let Some(list) = arg("--autoplay") {
        let picks = list.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        headless(game, picks, arg("--shots"), start.as_deref().unwrap_or("start"));
        return;
    }
    let size = arg("--window")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .filter(|&(w, h): &(usize, usize)| w >= 160 && h >= 90)
        .unwrap_or((W as usize, H as usize));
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
            let shot = arg("--world-shot").map(|file| (file, arg("--world-shot-lines").and_then(|n| n.parse().ok()).unwrap_or(1)));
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
    // right click hides the text box until the next right click (Tab hides it while held)
    let (mut was_right, mut hidden) = (false, false);

    while window.is_open() && !game.quit {
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        let pressed = |keys: &[Key]| keys.iter().any(|k| window.is_key_pressed(*k, KeyRepeat::No));
        let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
        let down = window.get_mouse_down(MouseButton::Left);
        let right = window.get_mouse_down(MouseButton::Right);
        let right_click = right && !was_right;
        // (only while a scene is playing: a click on the title or a menu does not hide the next scene)
        // (exploring a place, a right click puts away the item in hand instead)
        if right && !was_right && !matches!(game.kind(), "title" | "map") && !game.menu_open() && !game.exploring() {
            hidden = !hidden;
        }
        // (nor does a place being explored stay hidden: its hotspots are what the player needs to see;
        // nor a map the story stops at, which a right click there could not show again)
        if matches!(game.kind(), "title" | "map") || game.exploring() {
            hidden = false;
        }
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
            auto_toggle: pressed(&[Key::A]),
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
            hide: (window.is_key_down(Key::Tab) && !game.exploring()) || hidden,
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
            tab: pressed(&[Key::Tab]),
            right_click,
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

/// Play the story with no window, optionally writing screenshots.
fn headless(mut game: Game, picks: Vec<usize>, shots: Option<String>, start: &str) {
    let mut canvas = Canvas::new(W, H);
    let (mut next_pick, mut says, mut n) = (0, 0, 0);
    let shoot_to = |canvas: &Canvas, path: String| {
        if let Err(e) = canvas.save_png(Path::new(&path), false) {
            eprintln!("{}", e);
            std::process::exit(1);
        }
    };
    if let Some(dir) = &shots {
        std::fs::create_dir_all(dir).expect("create screenshot directory");
        game.update(&Input::default(), 1.0);
        game.render(&mut canvas);
        shoot_to(&canvas, format!("{}/000_title.png", dir));
    }
    game.start_at(start);
    for _ in 0..100_000 {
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
                game.pick(picks.get(next_pick).copied().unwrap_or(0));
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
                println!(
                    "ending: {} (peace {}, heat {}, favor {}, trust {})",
                    game.ending_title().unwrap_or("?"),
                    game.var("peace"),
                    game.var("heat"),
                    game.var("favor"),
                    game.var("trust")
                );
                // every decision the run made, in order, as the page at the end lists them
                for line in game.decision_lines() {
                    println!("decision: {}", line);
                }
                return;
            }
            "title" => return,
            // (a place to explore: the first thing there that leads on)
            "explore" => game.auto_explore(),
            _ => game.update(&Input { advance: true, ..Input::default() }, 0.0),
        }
    }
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
