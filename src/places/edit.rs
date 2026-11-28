//! Editing a place from inside it: what you are pointing at, carrying a
//! part about, the grid, undo and saving. It is plain arithmetic on the
//! place's own description, the same whether the pointer is a mouse or a
//! hand in a headset, so it is tested here with neither: the 3D presenter
//! only feeds it rays and hands, and builds again what it changes.

use std::path::{Path, PathBuf};

use super::{save, snap, snap_turn, turning, Light, Part, PlaceData, GRID_DEFAULT, GRID_STEPS, MAX_LIGHTS, MAX_PARTS, TURN_STEPS};

/// The shapes that can be added from inside a place, in the order they are offered.
pub const PALETTE: [&str; 4] = ["box", "cylinder", "sphere", "capsule"];
/// How far off something can be pointed at, in metres.
pub const REACH: f32 = 60.0;
/// A lamp is shown in edit mode as a small glowing ball this wide, and pointed at by it.
pub const LAMP: f32 = 0.3;
/// How many changes can be undone.
const UNDO_DEPTH: usize = 100;
/// Something you stand inside that is bigger than this (a room's shell,
/// a sky) is not what you are pointing at.
const ROOM_SIZED: f32 = 3.0;

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// One thing in a place that can be picked up: a part, or a light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Part(usize),
    Light(usize),
}

/// A line from an eye or a hand, the way it points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: [f32; 3],
    /// Of length one.
    pub dir: [f32; 3],
}

impl Ray {
    pub fn new(from: [f32; 3], dir: [f32; 3]) -> Ray {
        let len = dot(dir, dir).sqrt();
        let dir = if len > 1e-9 { dir.map(|v| v / len) } else { [0.0, 0.0, -1.0] };
        Ray { from, dir }
    }

    /// The point this far along it.
    pub fn at(&self, t: f32) -> [f32; 3] {
        add(self.from, self.dir.map(|v| v * t))
    }
}

/// The box a part is pointed at by (and shown highlighted by): as wide,
/// high and deep as it is, except that a capsule is as deep as it is wide
/// and a model is half its scale each way, as the browser's World view has it.
pub fn pick_size(p: &Part) -> [f32; 3] {
    match p.shape.as_str() {
        "model" => p.size.map(|v| v * 0.5),
        "capsule" => [p.size[0], p.size[1], p.size[0]],
        _ => p.size,
    }
}

/// How far along a ray it meets a box, given the box's middle, size and
/// turn (0 if the ray starts inside it), or None if it misses.
pub fn hit_box(ray: &Ray, at: [f32; 3], size: [f32; 3], rot: [f32; 3]) -> Option<f32> {
    let rows = turning(rot);
    // into the box's own axes (the turn's transpose undoes it)
    let local = |v: [f32; 3]| [0, 1, 2].map(|k| (0..3).map(|i| rows[i][k] * v[i]).sum::<f32>());
    let (o, d) = (local(sub(ray.from, at)), local(ray.dir));
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    for k in 0..3 {
        let half = size[k] / 2.0;
        if d[k].abs() < 1e-9 {
            // running parallel to these two faces: in between them or never
            if o[k].abs() > half {
                return None;
            }
            continue;
        }
        let (a, b) = ((-half - o[k]) / d[k], (half - o[k]) / d[k]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far && far >= 0.0).then(|| near.max(0.0))
}

/// How far along a ray it meets a ball (0 if it starts inside), or None.
pub fn hit_ball(ray: &Ray, at: [f32; 3], radius: f32) -> Option<f32> {
    let o = sub(ray.from, at);
    let (b, c) = (dot(o, ray.dir), dot(o, o) - radius * radius);
    if c <= 0.0 {
        return Some(0.0);
    }
    let disc = b * b - c;
    let t = -b - disc.max(0.0).sqrt();
    (disc >= 0.0 && t >= 0.0).then_some(t)
}

/// The nearest part or light a ray points at, within reach, and how far off it is.
/// Lamps count as small balls; a room-sized part you are standing inside does not count.
pub fn pick(place: &PlaceData, ray: &Ray) -> Option<(Target, f32)> {
    let mut best: Option<(Target, f32, f32)> = None;
    let mut consider = |target: Target, t: f32, volume: f32| {
        // nearest first; of things the ray starts inside, the smallest
        let better = best.map_or(true, |(_, bt, bv)| t < bt - 1e-4 || ((t - bt).abs() <= 1e-4 && volume < bv));
        if t <= REACH && better {
            best = Some((target, t, volume));
        }
    };
    for (i, p) in place.parts.iter().enumerate() {
        let size = pick_size(p);
        if let Some(t) = hit_box(ray, p.at, size, p.rot) {
            if t == 0.0 && size.iter().any(|s| *s > ROOM_SIZED) {
                continue;
            }
            consider(Target::Part(i), t, size[0] * size[1] * size[2]);
        }
    }
    for (i, l) in place.lights.iter().enumerate() {
        if let Some(t) = hit_ball(ray, l.at, LAMP) {
            consider(Target::Light(i), t, 0.0);
        }
    }
    best.map(|(target, t, _)| (target, t))
}

/// A part or light being carried: it keeps where it was from the hand, and
/// turns as the hand turns about the upright.
#[derive(Clone, Debug, PartialEq)]
pub struct Grab {
    pub target: Target,
    /// Where it was, and its turn about the upright in degrees, when picked up.
    from: [f32; 3],
    from_turn: f32,
    /// Where the hand was then, and which way it faced (radians, left positive).
    hand: [f32; 3],
    yaw: f32,
    /// Turned further by the mouse wheel, in degrees.
    pub turn: f32,
    /// Anything has changed since it was picked up (else there is nothing to undo).
    changed: bool,
}

/// A turn in degrees, as a number from -180 up to 180.
fn wrap_turn(deg: f32) -> f32 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

impl Grab {
    /// Where it should be, and its turn about the upright, with the hand
    /// here and facing `yaw`; on the grid (metres, degrees) if there is one.
    /// Across the floor it snaps at once; up and down only once it has
    /// really been lifted or lowered, so a part carried across a room
    /// stays at the height it was.
    pub fn held(&self, hand: [f32; 3], yaw: f32, grid: Option<(f32, f32)>) -> ([f32; 3], f32) {
        let (s, c) = (yaw - self.yaw).sin_cos();
        let off = sub(self.from, self.hand);
        // (the same turn about y as the engine's, positive turning -z towards -x)
        let mut at = add(hand, [off[0] * c + off[2] * s, off[1], -off[0] * s + off[2] * c]);
        let mut turn = self.from_turn + (yaw - self.yaw).to_degrees() + self.turn;
        if let Some((step, turn_step)) = grid {
            at[0] = snap(at[0], step);
            at[2] = snap(at[2], step);
            at[1] = if (at[1] - self.from[1]).abs() >= step / 2.0 { snap(at[1], step) } else { self.from[1] };
            // (the turn snaps only if it is being turned: carrying a part about leaves its
            // turn as it was, as the browser editor does)
            if (yaw - self.yaw).abs() > 1e-4 || self.turn != 0.0 {
                turn = snap_turn(turn, turn_step);
            }
        }
        (at, wrap_turn(turn))
    }

    /// The hand has not moved or turned, and nothing has been turned by the wheel.
    fn at_rest(&self, hand: [f32; 3], yaw: f32) -> bool {
        let d = sub(hand, self.hand);
        dot(d, d) < 1e-6 && (yaw - self.yaw).abs() < 1e-4 && self.turn == 0.0
    }
}

/// A part of this shape, as a place gets it when it is added (the browser
/// World view's defaults), standing with its middle at `at`.
pub fn new_part(shape: &str, at: [f32; 3]) -> Part {
    let size = match shape {
        "cylinder" => [0.6, 1.2, 0.6],
        "capsule" => [0.5, 1.6, 0.5],
        _ => [1.0, 1.0, 1.0],
    };
    let shape = if PALETTE.contains(&shape) { shape } else { "box" };
    Part { shape: shape.into(), at, rot: [0.0; 3], size, color: "#b8b0a0".into(), glow: 0.0, rough: 0.8, metal: 0.0, shadow: true, solid: true, file: String::new(), name: String::new() }
}

/// A button that does one thing when tapped and another when held down.
#[derive(Default, Debug)]
pub struct Press {
    held: Option<f32>,
    fired: bool,
}

#[derive(Debug, PartialEq)]
pub enum Pressed {
    Tap,
    Hold,
}

impl Press {
    /// Is it down this frame; `dt` seconds since the last; held for `hold` seconds counts as held.
    /// A tap is told when it is let go; a hold as soon as it has been held long enough.
    pub fn update(&mut self, down: bool, dt: f32, hold: f32) -> Option<Pressed> {
        match (&mut self.held, down) {
            (Some(t), true) => {
                *t += dt;
                if !self.fired && *t >= hold {
                    self.fired = true;
                    return Some(Pressed::Hold);
                }
                None
            }
            (None, true) => {
                self.held = Some(0.0);
                None
            }
            (Some(_), false) => {
                self.held = None;
                let tapped = !std::mem::replace(&mut self.fired, false);
                tapped.then_some(Pressed::Tap)
            }
            (None, false) => None,
        }
    }
}

/// A place being edited, and everything about the editing.
pub struct Editor {
    /// The place's name: it is saved as `world/<name>.json`.
    pub name: String,
    pub place: PlaceData,
    /// Snapping to the grid is on (it is to begin with).
    pub snap: bool,
    /// Which of GRID_STEPS and TURN_STEPS.
    pub step: usize,
    pub turn_step: usize,
    /// Which of PALETTE a hand adds.
    pub shape: usize,
    pub selected: Option<Target>,
    pub grab: Option<Grab>,
    undo: Vec<PlaceData>,
    /// Changed since it was last saved.
    pub dirty: bool,
    /// Counts every change that means the place must be built again
    /// (anything but carrying one thing about, which moves only that).
    pub version: u64,
    /// A word about what has just happened ("Saved ..."), for the status line.
    pub note: Option<String>,
    /// The story's own file for this place could not be read, so the game's own was opened
    /// instead: before the first save it is set aside (renamed), never written over.
    pub unreadable: bool,
}

impl Editor {
    pub fn new(name: &str, place: PlaceData) -> Editor {
        Editor { name: name.to_string(), place, snap: true, step: GRID_DEFAULT, turn_step: 0, shape: 0, selected: None, grab: None, undo: Vec::new(), dirty: false, version: 0, note: None, unreadable: false }
    }

    /// The grid as (metres, degrees), while snapping is on.
    pub fn grid(&self) -> Option<(f32, f32)> {
        self.snap.then(|| (GRID_STEPS[self.step], TURN_STEPS[self.turn_step]))
    }

    /// Keep the place as it is now, to come back to.
    fn remember(&mut self) {
        if self.undo.len() >= UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.undo.push(self.place.clone());
    }

    /// Something other than carrying has changed the place: it must be built again.
    fn rebuilt(&mut self) {
        self.dirty = true;
        self.version += 1;
    }

    fn exists(&self, target: Target) -> bool {
        match target {
            Target::Part(i) => i < self.place.parts.len(),
            Target::Light(i) => i < self.place.lights.len(),
        }
    }

    /// What a ray points at.
    pub fn pick(&self, ray: &Ray) -> Option<(Target, f32)> {
        pick(&self.place, ray)
    }

    /// Where a target is now.
    pub fn position(&self, target: Target) -> Option<[f32; 3]> {
        match target {
            Target::Part(i) => self.place.parts.get(i).map(|p| p.at),
            Target::Light(i) => self.place.lights.get(i).map(|l| l.at),
        }
    }

    /// Pick something up with a hand here, facing `yaw` (radians, left positive).
    pub fn grab(&mut self, target: Target, hand: [f32; 3], yaw: f32) {
        let Some(from) = self.position(target).filter(|_| self.grab.is_none()) else { return };
        let from_turn = match target {
            Target::Part(i) => self.place.parts[i].rot[1],
            Target::Light(_) => 0.0,
        };
        self.remember();
        self.grab = Some(Grab { target, from, from_turn, hand, yaw, turn: 0.0, changed: false });
        self.selected = Some(target);
    }

    /// The hand holding something has moved: move it too. True if it moved.
    pub fn drag(&mut self, hand: [f32; 3], yaw: f32) -> bool {
        let grid = self.grid();
        let Some(grab) = &mut self.grab else { return false };
        if grab.at_rest(hand, yaw) {
            return false;
        }
        let (at, turn) = grab.held(hand, yaw, grid);
        let moved = match grab.target {
            Target::Part(i) => {
                let p = &mut self.place.parts[i];
                let moved = p.at != at || p.rot[1] != turn;
                p.at = at;
                p.rot[1] = turn;
                moved
            }
            Target::Light(i) => {
                let l = &mut self.place.lights[i];
                std::mem::replace(&mut l.at, at) != at
            }
        };
        if moved {
            grab.changed = true;
            self.dirty = true;
        }
        moved
    }

    /// Turn what is held a notch or more about the upright (the mouse wheel):
    /// a grid turn at a time while snapping, else 5 degrees.
    pub fn turn_held(&mut self, notches: i32) {
        let by = if self.snap { TURN_STEPS[self.turn_step] } else { 5.0 };
        if let Some(grab) = &mut self.grab {
            grab.turn += notches as f32 * by;
        }
    }

    /// Let go of what is held.
    pub fn release(&mut self) {
        if let Some(grab) = self.grab.take() {
            // picked up and put down again where it was: nothing to undo
            if !grab.changed {
                self.undo.pop();
            }
        }
    }

    /// Make a part a tenth bigger, or smaller, every way (its size is not snapped).
    pub fn resize(&mut self, target: Target, bigger: bool) {
        let Target::Part(i) = target else {
            self.note = Some("A light has no size".into());
            return;
        };
        if i >= self.place.parts.len() {
            return;
        }
        self.remember();
        let p = &mut self.place.parts[i];
        let by = if bigger { 1.1 } else { 1.0 / 1.1 };
        p.size = p.size.map(|s| (s * by).clamp(0.005, 10_000.0));
        if p.shape == "capsule" {
            p.size[2] = p.size[0];
        }
        if let Some(grab) = &mut self.grab {
            grab.changed = true;
        }
        self.rebuilt();
    }

    /// Copy a part or light. One being carried leaves its copy where it is
    /// now (and is still carried); otherwise the copy stands a grid step
    /// along and is the one selected. The copy, if one was made.
    pub fn duplicate(&mut self, target: Target) -> Option<Target> {
        if !self.exists(target) {
            return None;
        }
        let carried = self.grab.as_ref().map_or(false, |g| g.target == target);
        let along = if carried { 0.0 } else { self.grid().map_or(0.5, |(step, _)| step.max(0.25)) };
        let copy = match target {
            Target::Part(i) if self.place.parts.len() < MAX_PARTS => {
                self.remember();
                let mut p = self.place.parts[i].clone();
                p.at[0] += along;
                self.place.parts.push(p);
                Target::Part(self.place.parts.len() - 1)
            }
            Target::Light(i) if self.place.lights.len() < MAX_LIGHTS => {
                self.remember();
                let mut l = self.place.lights[i].clone();
                l.at[0] += along;
                self.place.lights.push(l);
                Target::Light(self.place.lights.len() - 1)
            }
            _ => {
                self.note = Some("This place has as many of those as it can".into());
                return None;
            }
        };
        if carried {
            if let Some(grab) = &mut self.grab {
                grab.changed = true;
            }
        } else {
            self.selected = Some(copy);
        }
        self.note = Some(format!("Copied {}", self.describe(target)));
        self.rebuilt();
        Some(copy)
    }

    /// Take a part or light away (letting go of it first if it is held).
    pub fn delete(&mut self, target: Target) {
        if !self.exists(target) {
            return;
        }
        let what = self.describe(target);
        if self.grab.as_ref().map_or(false, |g| g.target == target) {
            // (what it was before it was picked up stays in the undo list)
            self.grab = None;
        }
        self.remember();
        let shift = |t: Target| match (t, target) {
            (Target::Part(j), Target::Part(i)) if j == i => None,
            (Target::Part(j), Target::Part(i)) if j > i => Some(Target::Part(j - 1)),
            (Target::Light(j), Target::Light(i)) if j == i => None,
            (Target::Light(j), Target::Light(i)) if j > i => Some(Target::Light(j - 1)),
            (t, _) => Some(t),
        };
        match target {
            Target::Part(i) => drop(self.place.parts.remove(i)),
            Target::Light(i) => drop(self.place.lights.remove(i)),
        }
        self.selected = self.selected.and_then(shift);
        if let Some(grab) = &mut self.grab {
            match shift(grab.target) {
                Some(t) => grab.target = t,
                None => self.grab = None,
            }
        }
        self.note = Some(format!("Deleted {}", what));
        self.rebuilt();
    }

    /// Add a part from the palette with its middle at `at`, or standing on
    /// `at` if `standing`; across the floor on the grid while snapping.
    pub fn add(&mut self, shape: &str, at: [f32; 3], standing: bool) -> Option<Target> {
        if self.place.parts.len() >= MAX_PARTS {
            self.note = Some("This place has as many parts as it can".into());
            return None;
        }
        let mut part = new_part(shape, at);
        if standing {
            part.at[1] += part.size[1] / 2.0;
        }
        if let Some((step, _)) = self.grid() {
            part.at[0] = snap(part.at[0], step);
            part.at[2] = snap(part.at[2], step);
        }
        self.remember();
        self.note = Some(format!("Added a {}", part.shape));
        self.place.parts.push(part);
        let added = Target::Part(self.place.parts.len() - 1);
        self.selected = Some(added);
        self.rebuilt();
        Some(added)
    }

    /// Add a part where a ray from the eye points: standing on top of what
    /// it meets if it meets a top; else on the floor there, drawn back
    /// towards you out of the wall or side it met; else on the floor ahead.
    pub fn add_at(&mut self, shape: &str, ray: &Ray) -> Option<Target> {
        let floor = self.place.spawn[1];
        let width = new_part(shape, [0.0; 3]).size[0];
        let on_floor = |p: [f32; 3]| [p[0], floor, p[2]];
        let rest = match self.pick(ray) {
            Some((Target::Part(i), t)) => {
                let (p, hit) = (&self.place.parts[i], ray.at(t));
                // how far the part reaches up from its middle, as turned
                let size = pick_size(p);
                let up = turning(p.rot)[1].iter().zip(size).map(|(r, s)| r.abs() * s / 2.0).sum::<f32>();
                if (hit[1] - (p.at[1] + up)).abs() < 0.02 {
                    hit
                } else {
                    on_floor(ray.at((t - width * 0.75).max(0.0)))
                }
            }
            Some((Target::Light(_), t)) => on_floor(ray.at(t)),
            None => {
                let down = (ray.dir[1] < -0.05).then(|| (floor - ray.from[1]) / ray.dir[1]).filter(|t| *t > 0.0 && *t < 30.0);
                on_floor(ray.at(down.unwrap_or(3.0)))
            }
        };
        self.add(shape, rest, true)
    }

    /// Back to how it was before the last change.
    pub fn undo(&mut self) -> bool {
        self.grab = None;
        let Some(before) = self.undo.pop() else {
            self.note = Some("Nothing to undo".into());
            return false;
        };
        self.place = before;
        self.selected = self.selected.filter(|t| self.exists(*t));
        self.note = Some("Undone".into());
        self.rebuilt();
        true
    }

    pub fn toggle_snap(&mut self) {
        self.snap = !self.snap;
        self.note = Some(if self.snap { "Snapping to the grid" } else { "Snapping off" }.into());
    }

    /// A finer or coarser grid (staying at the ends).
    pub fn change_step(&mut self, coarser: bool) {
        self.step = if coarser { (self.step + 1).min(GRID_STEPS.len() - 1) } else { self.step.saturating_sub(1) };
        self.snap = true;
        self.note = Some(format!("Grid {} m", GRID_STEPS[self.step]));
    }

    /// The next grid step (and back to the first after the last).
    pub fn next_step(&mut self) {
        self.step = (self.step + 1) % GRID_STEPS.len();
        self.snap = true;
        self.note = Some(format!("Grid {} m", GRID_STEPS[self.step]));
    }

    pub fn next_turn_step(&mut self) {
        self.turn_step = (self.turn_step + 1) % TURN_STEPS.len();
        self.snap = true;
        self.note = Some(format!("Turns snap to {} degrees", TURN_STEPS[self.turn_step]));
    }

    pub fn next_shape(&mut self) {
        self.shape = (self.shape + 1) % PALETTE.len();
        self.note = Some(format!("Adding a {}", PALETTE[self.shape]));
    }

    /// Write the place as the story's own (`world/<name>.json`, as the browser editor does).
    pub fn save(&mut self, world: &Path) -> Result<PathBuf, String> {
        if self.unreadable {
            // keep what could not be read beside it, under a name of its own
            let file = world.join(format!("{}.json", self.name));
            let mut n = 1;
            let mut aside = world.join(format!("{}.json.unreadable", self.name));
            while aside.exists() {
                n += 1;
                aside = world.join(format!("{}.json.unreadable{}", self.name, n));
            }
            if file.exists() {
                if let Err(e) = std::fs::rename(&file, &aside) {
                    self.note = Some(format!("Not saved: the story's file could not be set aside ({})", e));
                    return Err(e.to_string());
                }
            }
            self.unreadable = false;
        }
        let saved = save(world, &self.name, &self.place);
        match &saved {
            Ok(file) => {
                // what is shown is what was written
                let before = self.place.clone();
                self.place.clean();
                if self.place != before {
                    self.version += 1;
                }
                self.dirty = false;
                self.note = Some(format!("Saved {}", file.display()));
            }
            Err(e) => self.note = Some(format!("Not saved: {}", e)),
        }
        saved
    }

    /// A few words for a part or light: `box "table" (part 4)`.
    pub fn describe(&self, target: Target) -> String {
        match target {
            Target::Part(i) => self.place.parts.get(i).map_or(String::new(), |p| {
                let what = if p.shape == "model" { format!("model {}", p.file) } else { p.shape.clone() };
                if p.name.is_empty() {
                    format!("{} (part {})", what, i + 1)
                } else {
                    format!("{} \"{}\" (part {})", what, p.name, i + 1)
                }
            }),
            Target::Light(i) => self.place.lights.get(i).map_or(String::new(), |l: &Light| format!("{} (light {})", if l.kind == "sun" { "sun" } else { "lamp" }, i + 1)),
        }
    }

    /// The status lines: the mode and grid, what is pointed at or held, and the latest note.
    pub fn status(&self, pointing: Option<Target>) -> Vec<String> {
        let grid = match self.grid() {
            Some((step, turn)) => format!("snap {} m, {} deg", step, turn),
            None => "snap off".to_string(),
        };
        let mut lines = vec![format!("EDITING {}   {}{}", self.name, grid, if self.dirty { "   (unsaved changes)" } else { "" })];
        if let Some(grab) = &self.grab {
            lines.push(format!("holding {}", self.describe(grab.target)));
        } else if let Some(t) = pointing {
            lines.push(format!("pointing at {}", self.describe(t)));
        } else if let Some(t) = self.selected {
            lines.push(format!("selected {}", self.describe(t)));
        }
        if let Some(note) = &self.note {
            lines.push(note.clone());
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    /// An empty room with one table in it (part 1, the floor being part 0).
    fn room() -> PlaceData {
        let mut place = PlaceData::blank();
        place.parts.push(Part { name: "table".into(), size: [2.0, 0.8, 1.0], at: [0.0, 0.4, -3.0], ..new_part("box", [0.0; 3]) });
        place.lights = vec![Light { kind: "point".into(), at: [3.0, 2.5, -3.0], color: "#ffffff".into(), power: 1000.0, range: 0.0, shadows: false }];
        place
    }

    #[test]
    fn a_ray_finds_turned_boxes_balls_and_the_nearest_thing() {
        // a long thin plank turned a quarter about the upright lies along z
        let plank = ([0.0, 1.0, -5.0], [4.0, 0.2, 0.2], [0.0, 90.0, 0.0]);
        let across_where_it_was = Ray::new([1.5, 1.0, 0.0], [0.0, 0.0, -1.0]);
        assert_eq!(hit_box(&across_where_it_was, plank.0, plank.1, plank.2), None);
        let along = Ray::new([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]);
        assert!((hit_box(&along, plank.0, plank.1, plank.2).unwrap() - 3.0).abs() < 1e-4);
        // stood on its end (90 about z): 4 m tall, from 1 m below the floor to 3 m up, and thin
        let post = ([0.0, 1.0, -5.0], [4.0, 0.2, 0.2], [0.0, 0.0, 90.0]);
        let high = Ray::new([0.0, 2.9, 0.0], [0.0, 0.0, -1.0]);
        assert!(hit_box(&high, post.0, post.1, post.2).is_some());
        assert_eq!(hit_box(&Ray::new([0.5, 1.0, 0.0], [0.0, 0.0, -1.0]), post.0, post.1, post.2), None);
        // pointing away, and from inside
        assert_eq!(hit_box(&Ray::new([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]), plank.0, plank.1, plank.2), None);
        assert_eq!(hit_box(&Ray::new([0.0, 1.0, -5.0], [1.0, 0.0, 0.0]), plank.0, plank.1, plank.2), Some(0.0));
        assert!((hit_ball(&Ray::new([0.0; 3], [1.0, 0.0, 0.0]), [5.0, 0.0, 0.0], 1.0).unwrap() - 4.0).abs() < 1e-4);
        assert_eq!(hit_ball(&Ray::new([0.0; 3], [1.0, 0.0, 0.0]), [5.0, 2.0, 0.0], 1.0), None);
        assert_eq!(hit_ball(&Ray::new([0.0; 3], [-1.0, 0.0, 0.0]), [5.0, 0.0, 0.0], 1.0), None);

        let place = room();
        // from where you start, looking ahead at table height: the table, not the floor under it
        let eye = Ray::new([0.0, 0.6, 3.0], [0.0, 0.0, -1.0]);
        let (target, t) = pick(&place, &eye).unwrap();
        assert_eq!(target, Target::Part(1));
        assert!((t - 5.5).abs() < 1e-4);
        // looking down: the floor; at the lamp: the lamp
        assert_eq!(pick(&place, &Ray::new([0.0, 1.6, 3.0], [0.0, -1.0, -0.2])).unwrap().0, Target::Part(0));
        assert_eq!(pick(&place, &Ray::new([3.0, 2.5, 0.0], [0.0, 0.0, -1.0])).unwrap().0, Target::Light(0));
        // standing inside something room-sized, it is not what you point at
        let mut shell = room();
        shell.parts.push(Part { size: [20.0, 6.0, 20.0], at: [0.0, 3.0, 0.0], ..new_part("box", [0.0; 3]) });
        assert_eq!(pick(&shell, &Ray::new([0.0, 1.6, 3.0], [0.0, 1.0, 0.0])), None);
        // but a hand inside a small part has hold of it
        assert_eq!(pick(&place, &Ray::new([0.0, 0.4, -3.0], [0.0, 1.0, 0.0])).unwrap(), (Target::Part(1), 0.0));
        // a model is pointed at by half its scale (as the browser shows it)
        let model = Part { shape: "model".into(), file: "urn.glb".into(), size: [2.0, 2.0, 2.0], ..new_part("box", [0.0; 3]) };
        assert_eq!(pick_size(&model), [1.0, 1.0, 1.0]);
        // out of reach
        assert_eq!(pick(&place, &Ray::new([0.0, 0.6, 100.0], [0.0, 0.0, -1.0])), None);
    }

    #[test]
    fn a_carried_part_keeps_its_offset_snaps_and_turns_with_the_hand() {
        let mut ed = Editor::new("pantry", room());
        // picked up from 2 m in front of a hand at the origin, facing -z
        ed.place.parts[1].at = [0.1, 0.4, -2.0];
        ed.grab(Target::Part(1), [0.0, 0.4, 0.0], 0.0);
        assert_eq!(ed.selected, Some(Target::Part(1)));
        // still: nothing changes, not even snapping
        assert!(!ed.drag([0.0, 0.4, 0.0], 0.0));
        assert_eq!(ed.place.parts[1].at, [0.1, 0.4, -2.0]);
        // moved 1.13 m right: it moves as far, onto the half-metre grid
        assert!(ed.drag([1.13, 0.4, 0.0], 0.0));
        assert!(close(ed.place.parts[1].at, [1.0, 0.4, -2.0]), "{:?}", ed.place.parts[1].at);
        // a little lift is not a move up and down; a real one snaps
        ed.drag([1.13, 0.6, 0.0], 0.0);
        assert!((ed.place.parts[1].at[1] - 0.4).abs() < 1e-5);
        ed.drag([1.13, 1.0, 0.0], 0.0);
        assert!((ed.place.parts[1].at[1] - 1.0).abs() < 1e-5);
        // the hand turns a quarter to the left: the part swings round to its left and turns with it
        ed.drag([0.0, 0.4, 0.0], std::f32::consts::FRAC_PI_2);
        assert!(close(ed.place.parts[1].at, [-2.0, 0.4, -0.0]), "{:?}", ed.place.parts[1].at);
        assert!((ed.place.parts[1].rot[1] - 90.0).abs() < 1e-3);
        // a small turn of the hand snaps to the nearest 15 degrees
        ed.drag([0.0, 0.4, 0.0], 0.1);
        assert_eq!(ed.place.parts[1].rot[1], 0.0);
        ed.drag([0.0, 0.4, 0.0], 0.2);
        assert_eq!(ed.place.parts[1].rot[1], 15.0);
        // the wheel turns by a grid turn
        ed.turn_held(2);
        ed.drag([0.0, 0.4, 0.0], 0.2);
        assert_eq!(ed.place.parts[1].rot[1], 45.0);
        // with snapping off it goes exactly where the hand puts it
        ed.toggle_snap();
        ed.drag([0.37, 0.43, 0.0], 0.0);
        let p = &ed.place.parts[1];
        assert!(close(p.at, [0.47, 0.43, -2.0]) && (p.rot[1] - 30.0).abs() < 1e-3, "{:?} {:?}", p.at, p.rot);
        ed.release();
        assert!(ed.dirty && ed.grab.is_none());
        // one undo puts it back where it was picked up
        assert!(ed.undo());
        assert_eq!(ed.place.parts[1].at, [0.1, 0.4, -2.0]);
        // turns past half a circle come back round, within what a file allows
        let mut g = Grab { target: Target::Part(1), from: [0.0; 3], from_turn: 170.0, hand: [0.0; 3], yaw: 0.0, turn: 0.0, changed: false };
        assert_eq!(g.held([0.0; 3], 30f32.to_radians(), Some((0.5, 15.0))).1, -165.0);
        g.turn = -720.0;
        assert!((g.held([0.0; 3], 0.0, None).1 - 170.0).abs() < 1e-3);
    }

    #[test]
    fn picking_up_and_putting_down_leaves_nothing_to_undo_and_lights_move_too() {
        let mut ed = Editor::new("pantry", room());
        ed.grab(Target::Light(0), [3.0, 2.5, 0.0], 0.0);
        ed.release();
        assert!(!ed.dirty);
        assert!(!ed.undo(), "nothing was changed");
        ed.grab(Target::Light(0), [3.0, 2.5, 0.0], 0.0);
        assert!(ed.drag([0.9, 2.5, 0.0], 0.0));
        assert!(close(ed.place.lights[0].at, [1.0, 2.5, -3.0]));
        // a light has no size to change
        ed.resize(Target::Light(0), true);
        assert_eq!(ed.note.as_deref(), Some("A light has no size"));
        ed.release();
        // nothing but the one light moved: no rebuilding of the place was needed
        assert_eq!(ed.version, 0);
    }

    #[test]
    fn copying_deleting_adding_resizing_and_undoing() {
        let mut ed = Editor::new("pantry", room());
        // a copy of something not held stands a grid step along, and is selected
        let copy = ed.duplicate(Target::Part(1)).unwrap();
        assert_eq!(copy, Target::Part(2));
        assert_eq!(ed.selected, Some(copy));
        assert!(close(ed.place.parts[2].at, [0.5, 0.4, -3.0]));
        // carrying the table and copying it leaves a copy behind; the table is still carried
        ed.grab(Target::Part(1), [0.0, 0.4, 0.0], 0.0);
        ed.drag([2.0, 0.4, 0.0], 0.0);
        let left = ed.duplicate(Target::Part(1)).unwrap();
        assert_eq!(ed.place.parts[3].at, ed.place.parts[1].at);
        ed.drag([4.0, 0.4, 0.0], 0.0);
        assert!(close(ed.place.parts[1].at, [4.0, 0.4, -3.0]) && close(ed.place.parts[3].at, [2.0, 0.4, -3.0]));
        assert_eq!(ed.grab.as_ref().unwrap().target, Target::Part(1));
        // bigger and smaller by a tenth; not snapped; a capsule stays round
        ed.resize(Target::Part(1), true);
        assert!(close(ed.place.parts[1].size, [2.2, 0.88, 1.1]));
        ed.release();
        // deleting something before the selection keeps the selection on the same part
        ed.selected = Some(left);
        ed.delete(Target::Part(2));
        assert_eq!(ed.selected, Some(Target::Part(2)));
        assert_eq!(ed.place.parts.len(), 3);
        ed.delete(Target::Part(2));
        assert_eq!(ed.selected, None);
        // deleting what is held lets go of it
        ed.grab(Target::Part(1), [0.0; 3], 0.0);
        ed.delete(Target::Part(1));
        assert!(ed.grab.is_none() && ed.place.parts.len() == 1);
        // adding: standing on the point, across the floor on the grid
        let t = ed.add("cylinder", [1.13, 0.0, -2.2], true).unwrap();
        let Target::Part(i) = t else { panic!() };
        assert!(close(ed.place.parts[i].at, [1.0, 0.6, -2.0]));
        assert_eq!(ed.place.parts[i].shape, "cylinder");
        ed.add("capsule", [0.0, 1.0, 0.0], false);
        ed.resize(Target::Part(2), false);
        let s = ed.place.parts[2].size;
        assert!(s[2] == s[0] && (s[1] - 1.6 / 1.1).abs() < 1e-4);
        // and back, step by step, to how it started
        while ed.undo() {}
        assert_eq!(ed.place, room());
        assert!(ed.version > 0);
    }

    #[test]
    fn a_part_added_where_you_aim_stands_on_a_top_or_on_the_floor() {
        let mut ed = Editor::new("pantry", room());
        // looking down at the table's top (0.8 m up): it stands on the table
        let down = Ray::new([0.0, 1.6, -1.0], [0.0, -0.8, -1.8]);
        let Some(Target::Part(i)) = ed.add_at("box", &down) else { panic!() };
        let p = &ed.place.parts[i];
        assert!((p.at[1] - 1.3).abs() < 1e-4 && p.at[0] == 0.0 && p.at[2] == -3.0, "{:?}", p.at);
        // straight at the table's front, from eye height: on the floor in front of it, not inside it
        let ahead = Ray::new([0.0, 0.6, 3.0], [0.0, 0.0, -1.0]);
        let Some(Target::Part(i)) = ed.add_at("cylinder", &ahead) else { panic!() };
        let p = &ed.place.parts[i];
        assert!((p.at[1] - 0.6).abs() < 1e-4 && p.at[2] >= -2.0, "{:?}", p.at);
        // at nothing at all (up at the sky): on the floor a few steps ahead
        let mut empty = Editor::new("x", PlaceData { parts: vec![], lights: vec![], ..PlaceData::blank() });
        let Some(Target::Part(i)) = empty.add_at("sphere", &Ray::new([0.0, 1.6, 0.0], [0.0, 0.3, -1.0])) else { panic!() };
        assert!((empty.place.parts[i].at[1] - 0.5).abs() < 1e-4 && empty.place.parts[i].at[2] < -2.0);
    }

    #[test]
    fn the_undo_list_is_bounded() {
        let mut ed = Editor::new("pantry", room());
        for _ in 0..UNDO_DEPTH + 20 {
            ed.resize(Target::Part(1), true);
        }
        let mut n = 0;
        while ed.undo() {
            n += 1;
        }
        assert_eq!(n, UNDO_DEPTH);
    }

    #[test]
    fn saving_from_inside_writes_the_story_world_file() {
        let dir = std::env::temp_dir().join(format!("bsas_edit_save_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut ed = Editor::new("pantry", room());
        ed.add("sphere", [0.26, 0.0, 0.0], true);
        assert!(ed.dirty);
        let file = ed.save(&dir).unwrap();
        assert!(!ed.dirty && ed.note.as_deref().unwrap().starts_with("Saved"));
        assert_eq!(crate::places::custom(&dir, "pantry").unwrap().unwrap(), ed.place);
        assert_eq!(file, dir.join("pantry.json"));
        // a name that is not a place's is refused, and said so
        let mut odd = Editor::new("../x", room());
        assert!(odd.save(&dir).is_err() && odd.note.as_deref().unwrap().starts_with("Not saved"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn carrying_without_turning_leaves_the_turn_alone() {
        // a part saved at 10 degrees, carried across the room: still 10 degrees, as in the browser
        let mut ed = Editor::new("pantry", room());
        ed.place.parts[1].rot = [0.0, 10.0, 0.0];
        ed.grab(Target::Part(1), [0.0, 0.4, 0.0], 0.0);
        ed.drag([1.3, 0.4, 0.0], 0.0);
        assert_eq!(ed.place.parts[1].rot[1], 10.0);
        // turning it snaps it
        ed.turn_held(1);
        ed.drag([1.3, 0.4, 0.0], 0.0);
        assert_eq!(ed.place.parts[1].rot[1], 30.0);
    }

    #[test]
    fn a_story_file_that_could_not_be_read_is_set_aside_not_written_over() {
        let dir = std::env::temp_dir().join(format!("bsas_edit_unreadable_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pantry.json"), "{ a hand edit with a typo").unwrap();
        let mut ed = Editor::new("pantry", room());
        ed.unreadable = true;
        ed.add("box", [0.0, 0.0, 0.0], true);
        ed.save(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("pantry.json.unreadable")).unwrap(), "{ a hand edit with a typo");
        assert!(crate::places::custom(&dir, "pantry").unwrap().is_ok());
        // only the first save sets it aside
        ed.save(&dir).unwrap();
        assert!(!dir.join("pantry.json.unreadable2").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_button_is_tapped_or_held_never_both() {
        let mut b = Press::default();
        let frames = |b: &mut Press, downs: &[bool]| downs.iter().map(|d| b.update(*d, 0.25, 1.0)).collect::<Vec<_>>();
        // down for half a second and let go: a tap, told on letting go
        assert_eq!(frames(&mut b, &[true, true, true, false]), [None, None, None, Some(Pressed::Tap)]);
        // held: told once, as soon as it is long enough, and no tap after
        assert_eq!(frames(&mut b, &[true, true, true, true, true, true, false, false]), [None, None, None, None, Some(Pressed::Hold), None, None, None]);
    }

    #[test]
    fn the_status_says_the_mode_grid_and_what_is_pointed_at() {
        let mut ed = Editor::new("pantry", room());
        let lines = ed.status(Some(Target::Part(1)));
        assert_eq!(lines[0], "EDITING pantry   snap 0.5 m, 15 deg");
        assert_eq!(lines[1], "pointing at box \"table\" (part 2)");
        ed.toggle_snap();
        ed.grab(Target::Light(0), [0.0; 3], 0.0);
        ed.drag([1.0, 0.0, 0.0], 0.0);
        let lines = ed.status(None);
        assert!(lines[0].contains("snap off") && lines[0].contains("unsaved"));
        assert_eq!(lines[1], "holding lamp (light 1)");
        ed.next_step();
        assert!(ed.snap && ed.grid() == Some((1.0, 15.0)));
        ed.next_step();
        assert_eq!(ed.grid(), Some((0.1, 15.0)), "round to the finest again");
        ed.change_step(false);
        assert_eq!(ed.grid(), Some((0.1, 15.0)), "no finer than the finest");
        ed.change_step(true);
        ed.next_turn_step();
        assert_eq!(ed.grid(), Some((0.25, 45.0)));
        ed.next_shape();
        assert_eq!(PALETTE[ed.shape], "cylinder");
    }
}
