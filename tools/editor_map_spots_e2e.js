// End-to-end test of the editor's Map view and hotspot editor: places put on
// the map and dragged into position, paths drawn between them, hotspots drawn,
// moved and resized on a place's picture, their panels, the talks, undo,
// problems shown where they are, Find, and a save and reload round trip.
//
//   cargo build && node tools/editor_map_spots_e2e.js [screenshot-dir]
const { chromium } = require('playwright');
const { spawn, spawnSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'story-map-'));
const out = process.argv[2] || tmp;
const exe = path.join(root, 'target', 'debug', process.platform === 'win32' ? 'below-stairs.exe' : 'below-stairs');
const assert = (c, m) => { if (!c) { console.log('FAIL: ' + m); process.exitCode = 1; } else console.log('ok: ' + m); };
const near = (a, b, d = 0.02) => Math.abs(a - b) <= d;
const sleep = ms => new Promise(r => setTimeout(r, ms));
const procs = [];
let browser = null;

const STORY = `title The Map Room
character p | Peregrine | #c8b4ff | p
character q | Quince | #ffd27f | q
character c | Cook | #ffb070 | c
player p
item key | Brass key
item thread | Thread
holds p | key 1
clock 08:00 | 1
schedule c | 05:00 pantry
var trust | Trust | 0 | meter=3 good

*start
bg axis
n: The map of the house is yours.
travel

*pantry_visit
bg pantry
n: The pantry is dark.
explore

*found
if spot.pantry.spot == 1 goto study_visit
n: Through the door.

*study_visit
bg study
n: The study is warm.
end Done
`;

(async () => {
  fs.mkdirSync(path.join(tmp, 'assets'));
  const main = path.join(tmp, 'assets', 'story.txt');
  fs.writeFileSync(main, STORY);
  const PORT = 7957;
  procs.push(spawn(exe, ['--editor', '--story', main, '--stories', path.join(tmp, 'stories'), '--comfy-dir', path.join(root, 'comfyui'), '--port', String(PORT), '--no-browser'], { stdio: 'ignore' }));
  await sleep(800);
  const b = browser = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1600, height: 1000 } });
  p.setDefaultTimeout(15000);
  const errs = [];
  p.on('pageerror', e => errs.push('pageerror: ' + e.message));
  p.on('dialog', d => d.accept());
  await p.goto(`http://127.0.0.1:${PORT}/`);
  await p.waitForSelector('.node');
  const save = async () => { await p.keyboard.press('Control+s'); await p.waitForFunction(() => !dirty); return fs.readFileSync(main, 'utf8'); };
  const play = () => { const r = spawnSync(exe, ['--story', main, '--autoplay', '0'], { encoding: 'utf8' }); return (r.stdout + r.stderr).trim().split('\n'); };
  const problemsNow = () => p.evaluate(() => fetch('/api/validate', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(doc) }).then(r => r.json()).then(r => r.problems.map(x => x.level + ': ' + x.msg)));
  // (the checks run a moment after each change; wait for them before looking at what they found)
  const settle = () => sleep(900);
  const undo = () => p.keyboard.press('Control+z'), redo = () => p.keyboard.press('Control+Shift+z');
  const away = () => p.evaluate(() => document.activeElement.blur());
  const commit = async loc => { await loc.blur(); await sleep(60); };
  const map = () => p.evaluate(() => doc.map);
  const spots = () => p.evaluate(() => doc.spots);
  /** Drag with the mouse from one point of the frame (0..1 across and down) to another. */
  // (a click redraws the view; measure what is there once the redraw is over)
  // (and the checks' answer redraws it too, whenever it comes)
  const box = async loc => { for (let i = 0; ; i++) { await sleep(60); await p.locator(loc).waitFor(); const r = await p.locator(loc).boundingBox().catch(() => null); if (r || i > 20) return r; } };
  const frameXY = async (frame, fx, fy) => { const r = await box(frame); return [r.x + fx * r.width, r.y + fy * r.height]; };
  const centre = async loc => { const r = await box(loc); return [r.x + r.width / 2, r.y + r.height / 2]; };
  const drag = async (from, to) => { await p.mouse.move(...from); await p.mouse.down(); await p.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 }); await p.mouse.move(...to, { steps: 4 }); await p.mouse.up(); await sleep(80); };

  // ---- the Map view starts empty; a map is made, undone and redone
  assert((await problemsNow()).some(m => m.startsWith('error: ') && m.includes('map')), 'a Travel block with no map is a problem');
  await p.click('#mapBtn');
  assert(await p.locator('#mapView').isVisible() && await p.locator('#mapBtn.primary').count() === 1, 'the Map button opens the Map view');
  assert(await p.locator('#mapMake').isVisible(), 'a story with no map offers to make one');
  await p.screenshot({ path: path.join(out, 'map_empty.png') });
  await p.click('#mapMake');
  let m = await map();
  assert(m && m.title === 'The Map Room' && m.places.length === 0 && m.image === '' && m.roam === null, 'a new map takes the story title, with parchment and no places');
  await undo(); assert(await map() === null, 'making the map can be undone');
  await redo(); assert((await map()) !== null, 'and redone');

  // ---- places put on the map, and dragged into position
  await p.selectOption('#mapAdd', 'pantry');
  m = await map();
  assert(m.places.length === 1 && m.places[0].place === 'pantry' && m.places[0].label === 'Pantry' && m.places[0].scene === 'pantry_visit', 'a place put on the map gets a label and the scene that shows it');
  assert(await p.locator('#mapPlaceCard[data-place="pantry"]').isVisible(), 'the new place is picked, with its panel open');
  await drag(await centre('.mpin[data-place="pantry"] .mdot'), await frameXY('#mapFrame', 0.25, 0.7));
  m = await map();
  assert(near(m.places[0].x, 0.25) && near(m.places[0].y, 0.7), `dragging a place moves it on the map (${m.places[0].x}, ${m.places[0].y})`);
  assert(+(await p.locator('#mapPlaceCard [data-f="x"]').inputValue()) === m.places[0].x, 'the panel shows where it now is');
  const moved = m.places[0];
  await undo(); m = await map();
  assert(m.places[0].x === 0.5 && m.places[0].y === 0.5, 'the whole drag is one step to undo');
  await redo(); m = await map();
  assert(m.places[0].x === moved.x && m.places[0].y === moved.y, 'and to redo');
  await p.selectOption('#mapAdd', 'study');
  m = await map();
  assert(m.places.length === 2 && Math.hypot(m.places[1].x - m.places[0].x, m.places[1].y - m.places[0].y) > 0.05, 'another place is put where nothing else is');
  assert(!(await p.locator('#mapAdd option').allTextContents()).includes('pantry'), 'a place already on the map is not offered again');
  await drag(await centre('.mpin[data-place="study"] .mdot'), await frameXY('#mapFrame', 0.7, 0.35));

  // ---- a path, drawn from one place's handle to another
  await drag(await centre('.mpin[data-place="study"] .mknob'), await centre('.mpin[data-place="pantry"] .mdot'));
  m = await map();
  assert(m.paths.length === 1 && m.paths[0].join() === 'study,pantry', 'dragging from a handle to another place draws a path');
  assert(near(m.places[1].x, 0.7) && near(m.places[1].y, 0.35), 'drawing a path does not move the place');
  assert(await p.locator('#mapPaths line.road').count() === 1 && await p.locator('#mapPathCard').isVisible(), 'the path is drawn, and picked');
  await drag(await centre('.mpin[data-place="pantry"] .mknob'), await centre('.mpin[data-place="study"] .mdot'));
  assert((await map()).paths.length === 1, 'the same path is not drawn twice');
  // picked by clicking it, removed with Delete, back with undo
  await p.click('.mpin[data-place="pantry"] .mdot'); await p.mouse.click(...await frameXY('#mapFrame', 0.475, 0.525));
  assert(await p.locator('#mapPathCard').isVisible(), 'clicking a path picks it');
  await p.screenshot({ path: path.join(out, 'map_path.png') });
  const before = await p.evaluate(() => doc.scenes.map(s => s.items.length).join());
  await p.keyboard.press('Delete');
  assert((await map()).paths.length === 0, 'Delete removes the picked path');
  assert(await p.evaluate(() => doc.scenes.map(s => s.items.length).join()) === before, 'and nothing in the scenes behind the view');
  await undo(); assert((await map()).paths.length === 1, 'undo brings the path back');

  // ---- the place panel: label, scene, journey, conditions; problems shown on the pin and in the panel
  await p.click('.mpin[data-place="study"] .mdot');
  const card = p.locator('#mapPlaceCard');
  await card.locator('[data-f="label"]').fill('The study'); await commit(card.locator('[data-f="label"]'));
  assert(await p.locator('.mpin[data-place="study"] .mlabel').textContent() === 'The study', 'the label on the map follows the panel as it is typed');
  await card.locator('[data-f="scene"]').selectOption('');
  await settle();
  assert(await p.locator('.mpin[data-place="study"].error').count() === 1, 'a place leading to no scene is marked on the map');
  assert((await card.locator('.pmsg').allTextContents()).some(t => t.includes('goes to no scene')), 'and the problem is shown in its panel');
  await p.locator('#mapPlaceCard [data-f="scene"]').selectOption('study_visit');
  await p.locator('#mapPlaceCard [data-f="minutes"]').fill('15'); await commit(p.locator('#mapPlaceCard [data-f="minutes"]'));
  await p.locator('#mapPlaceCard [data-f="open"]').check();
  assert(await p.locator('#mapPlaceCard [data-cond="open"] select').count() > 0, 'ticking "can be gone to only while" shows a condition');
  assert((await p.locator('#mapPlaceCard [data-cond="open"] select').first().locator('option').allTextContents()).some(t => t.includes('times arrived at Pantry by the map')), 'conditions can ask how often a place on the map was arrived at');
  await p.locator('#mapPlaceCard [data-f="note"]').fill('Locked: find the key first.'); await commit(p.locator('#mapPlaceCard [data-f="note"]'));
  await settle();
  m = await map();
  const study = m.places.find(x => x.place === 'study');
  assert(study.label === 'The study' && study.scene === 'study_visit' && study.minutes === 15 && study.open && study.note.startsWith('Locked'), 'the panel sets label, scene, journey time, the open condition and the note');
  assert(await p.locator('.mpin[data-place="study"].error').count() === 0 && await p.locator('.mpin[data-place="study"].locked').count() === 1, 'the problem is gone, and the pin shows it can be locked');
  // the map as a whole
  await p.selectOption('#mapImage', 'vista');
  await p.locator('#mapSide [data-f="roam"]').check();
  m = await map();
  assert(m.image === 'vista' && m.roam && await p.locator('#mapFrame img.mapImg').count() === 1, 'the map can be drawn over a faded painting, and opened at any time while a condition holds');
  assert(!(await problemsNow()).some(x => x.includes('map')), `the map has no problems now: ${(await problemsNow()).filter(x => x.includes('map'))}`);
  await p.waitForFunction(() => { const i = document.querySelector('#mapFrame img.mapImg'); return i && i.complete && i.naturalWidth > 0; });
  await p.screenshot({ path: path.join(out, 'map_view.png') });

  // ---- hotspots: a box drawn on the pantry's picture
  await p.click('.mpin[data-place="pantry"] .mdot');
  await p.click('[data-spots-for="pantry"]');
  assert(await p.locator('#spotView').isVisible() && !(await p.locator('#mapView').isVisible()) && await p.inputValue('#spotPlace') === 'pantry', 'a map place opens the hotspot editor at that place');
  await drag(await frameXY('#spotFrame', 0.1, 0.2), await frameXY('#spotFrame', 0.3, 0.5));
  let s = await spots();
  assert(s.length === 1 && s[0].place === 'pantry' && s[0].id === 'spot' && near(s[0].x, 0.1) && near(s[0].y, 0.2) && near(s[0].w, 0.2) && near(s[0].h, 0.3), `dragging on the picture draws a hotspot (${s[0] && [s[0].x, s[0].y, s[0].w, s[0].h]})`);
  await settle();
  assert((await p.locator('#spotCard .pmsg').allTextContents()).some(t => t.includes('does nothing when it is clicked')), 'a hotspot that does nothing is a warning shown in its panel');
  assert(!(await problemsNow()).some(x => x.includes("names a spot that the story does not have")), 'the condition asking about spot.pantry.spot is satisfied once it is drawn');
  const sc = p.locator('#spotCard');
  await sc.locator('[data-f="label"]').fill('The shelf'); await commit(sc.locator('[data-f="label"]'));
  await sc.locator('[data-f="look"]').fill('Jars of jam, and a reel of thread.'); await commit(sc.locator('[data-f="look"]'));
  await sc.locator('[data-f="take"]').check();
  await p.locator('#spotCard [data-f="take-thing"]').selectOption('thread');
  await p.locator('#spotCard [data-f="id"]').fill('shelf'); await commit(p.locator('#spotCard [data-f="id"]'));
  s = await spots();
  assert(s[0].label === 'The shelf' && s[0].look.startsWith('Jars') && s[0].take && s[0].take.thing === 'thread' && s[0].take.n === 1 && s[0].id === 'shelf', 'the panel sets label, look, what is taken and the id');
  assert(await p.evaluate(() => doc.scenes.find(x => x.label === 'found').items[0].var) === 'spot.pantry.shelf', 'renaming a hotspot keeps the conditions that ask about it');
  assert(await p.evaluate(() => placeCondOpts().some(o => o.value === 'spot.pantry.shelf' && o.label.includes('The shelf (pantry) was taken'))), 'and conditions can ask whether it was taken');
  // moved by dragging it, resized by a handle: each one step to undo
  await drag(await frameXY('#spotFrame', 0.2, 0.35), await frameXY('#spotFrame', 0.3, 0.4));
  s = await spots();
  assert(near(s[0].x, 0.2) && near(s[0].y, 0.25) && near(s[0].w, 0.2) && near(s[0].h, 0.3), `dragging a hotspot moves it (${[s[0].x, s[0].y]})`);
  await drag(await centre('#spotFrame .hspot.on .hh.se'), await frameXY('#spotFrame', 0.5, 0.65));
  s = await spots();
  assert(near(s[0].x, 0.2) && near(s[0].y, 0.25) && near(s[0].w, 0.3) && near(s[0].h, 0.4), `dragging a corner handle resizes it (${[s[0].w, s[0].h]})`);
  await drag(await centre('#spotFrame .hspot.on .hh.w'), await frameXY('#spotFrame', -0.2, 0.4));
  s = await spots();
  assert(s[0].x === 0 && near(s[0].w, 0.5), 'a box cannot be pulled out of the picture');
  await undo(); s = await spots();
  assert(near(s[0].x, 0.2) && near(s[0].w, 0.3), 'undo takes back one resize');
  await undo(); await undo(); s = await spots();
  assert(near(s[0].x, 0.1) && near(s[0].w, 0.2), 'and then the move');
  await redo(); await redo(); s = await spots();
  assert(near(s[0].x, 0.2) && near(s[0].w, 0.3), 'redo brings them back');
  // arrows nudge the picked hotspot
  const x0 = (await spots())[0].x;
  await away(); await p.keyboard.press('Shift+ArrowRight');
  assert(near((await spots())[0].x, x0 + 0.05, 0.001), 'Shift+arrow nudges the picked hotspot');

  // ---- a second hotspot: a door, with a use of the key
  await drag(await frameXY('#spotFrame', 0.8, 0.1), await frameXY('#spotFrame', 0.95, 0.9));
  const dc = p.locator('#spotCard');
  await dc.locator('[data-f="label"]').fill('The door'); await commit(dc.locator('[data-f="label"]'));
  await p.locator('#spotCard [data-f="id"]').fill('door'); await commit(p.locator('#spotCard [data-f="id"]'));
  await p.locator('#spotCard [data-f="look"]').fill('It is locked.'); await commit(p.locator('#spotCard [data-f="look"]'));
  // a nudge, the label typed, and a nudge soon after: three steps to undo, not two run together
  const door0 = () => p.evaluate(() => { const d = doc.spots.find(x => x.id === 'door'); return { x: d.x, label: d.label }; });
  const d0 = await door0();
  await away(); await p.keyboard.press('ArrowRight');
  const d1 = await door0();
  await dc.locator('[data-f="label"]').fill('The new door'); await commit(dc.locator('[data-f="label"]'));
  await away(); await p.keyboard.press('ArrowRight');
  const d2 = await door0();
  assert(d1.x > d0.x && d2.x > d1.x && d2.label === 'The new door', `two nudges and a new label (${d0.x} ${d1.x} ${d2.x})`);
  await undo();
  let d = await door0();
  assert(near(d.x, d1.x, 1e-6) && d.label === 'The new door', `undo takes back the second nudge alone (${d.x}, ${d.label})`);
  await undo(); d = await door0();
  assert(near(d.x, d1.x, 1e-6) && d.label === 'The door', 'then the label');
  await undo(); d = await door0();
  assert(near(d.x, d0.x, 1e-6) && d.label === 'The door', 'then the first nudge');
  await p.click('#spotCard [data-add="use"]');
  const use = p.locator('#spotCard [data-use="0"]');
  assert(await use.locator('[data-f="thing"]').inputValue() === 'key', 'a new use starts with the first item');
  await use.locator('[data-f="say"]').fill('The key turns.'); await commit(use.locator('[data-f="say"]'));
  await p.locator('#spotCard [data-use="0"] [data-f="goto"]').selectOption('found');
  await p.locator('#spotCard [data-use="0"] [data-f="consume"]').check();
  await p.click('#spotCard [data-use="0"] [data-add="effect"]');
  await p.locator('#spotCard [data-use="0"] [data-act="effect:0"] [data-f="do"]').selectOption('grant');
  const whoOpts = await p.locator('#spotCard [data-use="0"] [data-act="effect:0"] [data-f="who"] option').allTextContents();
  assert(whoOpts[0].startsWith('the player'), `a grant from a hotspot can go to the player (${whoOpts})`);
  await p.locator('#spotCard [data-use="0"] [data-act="effect:0"] [data-f="who"]').selectOption('');
  await p.locator('#spotCard [data-use="0"] [data-act="effect:0"] [data-f="thing"]').selectOption('thread');
  s = await spots();
  const door = s.find(x => x.id === 'door');
  assert(door && door.uses.length === 1 && door.uses[0].thing === 'key' && door.uses[0].goto === 'found' && door.uses[0].consume && door.uses[0].say === 'The key turns.', 'a use: the item, what is said, where it leads and that the key is used up');
  assert(door.uses[0].effects.length === 1 && door.uses[0].effects[0].do === 'grant' && door.uses[0].effects[0].who === '' && door.uses[0].effects[0].thing === 'thread', 'and what else it does');
  // a click use, moved above the key's
  await p.click('#spotCard [data-add="use"]');
  await p.locator('#spotCard [data-use="1"] [data-f="thing"]').selectOption('');
  await p.locator('#spotCard [data-use="1"] [data-f="say"]').fill('Locked fast.'); await commit(p.locator('#spotCard [data-use="1"] [data-f="say"]'));
  await p.click('#spotCard [data-use="1"] button[title^="Move up"]');
  s = await spots();
  assert(s.find(x => x.id === 'door').uses.map(u => u.thing).join() === ',key', 'uses can be reordered');
  assert(await p.locator('#spotCard [data-use="0"] [data-f="consume"]').count() === 0, 'a plain click has nothing to use up');
  // a problem in a use shows under that use
  await p.locator('#spotCard [data-use="1"] [data-f="goto"]').selectOption('');
  await p.locator('#spotCard [data-use="1"] [data-f="say"]').fill(''); await commit(p.locator('#spotCard [data-use="1"] [data-f="say"]'));
  await p.locator('#spotCard [data-use="1"] [data-act="effect:0"] button[title="Remove"]').click();
  await p.locator('#spotCard [data-use="1"] [data-f="consume"]').uncheck();
  await settle();
  assert((await p.locator('#spotCard [data-use="1"] .pmsg').allTextContents()).some(t => t.includes('does nothing')), 'a use that does nothing is a warning shown under it');
  await undo(); await undo(); await undo(); await undo();
  s = await spots();
  assert(s.find(x => x.id === 'door').uses[1].goto === 'found', 'undo brings the use back as it was');

  // ---- who can be talked to
  await p.click('#spotSide [data-add="talk"]');
  let t = await p.evaluate(() => doc.talks);
  assert(t.length === 1 && t[0].who === 'q' && t[0].place === 'pantry', 'a new talk names someone other than the player, in the place being edited');
  assert(!(await p.locator('#spotSide [data-talk="0"] [data-f="who"] option').allTextContents()).includes('Peregrine'), 'the player is not offered to talk to');
  await settle();
  assert((await p.locator('#spotSide [data-talk="0"] .pmsg').allTextContents()).some(x => x.includes('keep no schedule')), 'someone who is never anywhere is a warning on the talk');
  await p.locator('#spotSide [data-talk="0"] [data-f="who"]').selectOption('c');
  await p.locator('#spotSide [data-talk="0"] [data-f="scene"]').selectOption('pantry_visit');
  await settle();
  t = await p.evaluate(() => doc.talks);
  assert(t[0].who === 'c' && t[0].scene === 'pantry_visit' && await p.locator('#spotSide [data-talk="0"] .pmsg').count() === 0, 'the talk is set, and its problem gone');
  assert((await p.locator('#spotStage .pvBar').textContent()).includes('Cook'), 'the picture says who can be talked to there');
  await p.locator('#spotSide [data-spot-row="shelf"]').click();
  await p.screenshot({ path: path.join(out, 'hotspots.png') });

  // ---- renames elsewhere keep what the map and the hotspots name
  await p.evaluate(() => change(() => { renameEverywhere('scene', 'found', 'found_it'); doc.scenes.find(x => x.label === 'found').label = 'found_it'; }));
  await p.evaluate(() => change(() => { renameEverywhere('thing', 'key', 'brass'); thingById('key').id = 'brass'; }));
  s = await spots();
  const door2 = s.find(x => x.id === 'door');
  assert(door2.uses[1].goto === 'found_it' && door2.uses[1].thing === 'brass', 'renaming a scene or a thing keeps the uses that name it');
  assert((await problemsNow()).filter(x => x.startsWith('error')).length === 0, `the story has no errors: ${(await problemsNow()).filter(x => x.startsWith('error'))}`);

  // ---- saved as the story file, played by the game
  const text = await save();
  assert(/^map The Map Room \| image vista \| roam /m.test(text), 'the map is saved with its title, picture and roam condition');
  assert(/^map_place study \| The study \| [\d.]+ [\d.]+ \| scene study_visit \| open .* \| minutes 15 \| note Locked: find the key first\.$/m.test(text), 'a map place is saved with its panel');
  assert(/^map_path study pantry$/m.test(text), 'the path is saved');
  assert(/^spot pantry shelf \| The shelf \| [\d.]+ [\d.]+ [\d.]+ [\d.]+ \| look Jars of jam, and a reel of thread\. \| take thread 1$/m.test(text), 'a hotspot is saved with its box, look and take');
  assert(/^use pantry door \| brass \| say The key turns\. \| goto found_it \| grant thread 1 \| consume$/m.test(text) || /^use pantry door \| brass \|.*goto found_it.*consume/m.test(text), 'a use is saved');
  assert(/^talk c \| pantry \| pantry_visit$/m.test(text), 'the talk is saved');
  const run = play();
  // (headless, it travels to the first open place, and the key opens the door: used up, and the thread granted)
  assert(run.some(l => /^exchanges: .*p thread \+1.*p brass -1/.test(l)) && run.some(l => /^ending: (\S+ \| )?Done/.test(l)), `the game travels by the map, uses the key on the door and goes on: ${run.slice(-3).join(' / ')}`);

  // ---- reloaded: the same story, and the views draw it again
  // (positions are kept as 32-bit numbers, so they come back as the nearest such number: compare them to a thousandth)
  const placesNow = () => p.evaluate(() => JSON.stringify({ map: doc.map, spots: doc.spots, talks: doc.talks }, (k, v) => typeof v === "number" && !Number.isInteger(v) ? Math.round(v * 1000) / 1000 : v));
  const saved = await placesNow();
  await p.reload(); await p.waitForSelector('.node');
  const loaded = await placesNow();
  const differ = [...saved].findIndex((ch, k) => loaded[k] !== ch);
  assert(loaded === saved, 'the map, the hotspots and the talks come back from the file as they were' + (loaded === saved ? '' : `: ${saved.slice(differ - 60, differ + 40)} / ${loaded.slice(differ - 60, differ + 40)}`));
  await p.click('#spotsBtn');
  assert(await p.inputValue('#spotPlace') === 'pantry' && await p.locator('#spotFrame .hspot').count() === 2, 'the hotspot editor opens at a place with hotspots');
  await p.click('#mapBtn');
  assert(await p.locator('#mapFrame .mpin').count() === 2 && !(await p.locator('#spotView').isVisible()), 'the Map view replaces it');

  // ---- problems lead to where they are; Find looks in the map and the hotspots
  await p.click('.mpin[data-place="pantry"] .mdot');
  await p.locator('#mapPlaceCard [data-f="label"]').fill(''); await commit(p.locator('#mapPlaceCard [data-f="label"]'));
  await p.click('#worldBtn').catch(() => {});
  assert(!(await p.locator('#mapView').isVisible()), 'opening World closes the Map view');
  await p.evaluate(() => closeWorld());
  await settle();
  await p.click('#probBtn');
  await p.locator('#probs .prow', { hasText: "map place 'pantry' has no label" }).click();
  assert(await p.locator('#mapView').isVisible() && await p.locator('#mapPlaceCard[data-place="pantry"]').isVisible(), 'clicking a map problem opens the map at that place');
  await undo();
  await p.keyboard.press('Control+f');
  await p.fill('#findQ', 'reel of thread');
  await sleep(100);
  assert((await p.locator('#find .hit').allTextContents()).some(x => x.startsWith('Hotspot pantry shelf, look')), 'Find finds what a hotspot says');
  await p.locator('#find .hit').first().click();
  assert(await p.locator('#spotView').isVisible() && await p.locator('#spotCard[data-spot="shelf"]').isVisible(), 'and going to it opens the hotspot');
  await p.fill('#findQ', 'Locked: find');
  await sleep(100);
  await p.locator('#find .hit').first().click();
  assert(await p.locator('#mapView').isVisible() && await p.locator('#mapPlaceCard[data-place="study"]').isVisible(), 'Find finds a map note and opens the map at it');
  await p.keyboard.press('Escape');

  // ---- Delete on the hotspot editor removes the picked hotspot, not a block in the graph
  await p.click('#spotsBtn');
  await p.locator('#spotSide [data-spot-row="door"]').click();
  await away(); await p.keyboard.press('Delete');
  assert((await spots()).length === 1, 'Delete removes the picked hotspot');
  await undo(); assert((await spots()).length === 2, 'and undo brings it back');
  await p.screenshot({ path: path.join(out, 'hotspots_reloaded.png') });

  // ---- removing the map takes it out of the file
  await p.click('#mapBtn'); await p.click('#mapRemove');
  assert(await map() === null && await p.locator('#mapMake').isVisible(), 'the map can be removed');
  await undo(); assert((await map()) !== null, 'and brought back');

  // ---- typing a title into an untitled map keeps the field (and its typing) going
  if (!(await p.locator('#mapView').isVisible())) await p.click('#mapBtn');
  await p.evaluate(() => change(() => { doc.map.title = ''; }));
  await p.waitForFunction(() => !document.querySelector('#mapFrame .mapTitle'));
  assert((await map()).title === '', 'the map can have no title');
  await p.click('#mapTitle');
  await p.keyboard.type('Hello');
  assert((await map()).title === 'Hello' && await p.evaluate(() => document.activeElement && document.activeElement.id) === 'mapTitle', `typing a title into an untitled map keeps every key in the field (${(await map()).title})`);
  assert(await p.locator('#mapFrame .mapTitle').textContent() === 'Hello', 'and the title shows on the map as it is typed');
  await away();

  // ---- a new grant on a use goes to the player (as one with nobody named does), whoever is first in the cast
  await p.click('#spotsBtn');
  await p.selectOption('#spotPlace', 'pantry');
  await p.locator('#spotSide [data-spot-row="door"]').click();
  const effects = () => p.evaluate(() => doc.spots.find(x => x.id === 'door').uses[0].effects);
  await p.click('#spotCard [data-use="0"] [data-add="effect"]');
  const fx = p.locator('#spotCard [data-use="0"] [data-act="effect:0"]');
  await fx.locator('[data-f="do"]').selectOption('grant');
  let e0 = (await effects())[0];
  assert(e0.do === 'grant' && e0.who === '' && await fx.locator('[data-f="who"]').inputValue() === '' && (await fx.locator('[data-f="who"] option').first().textContent()).startsWith('the player'), `a grant switched to on a use goes to the player (${e0.who})`);
  assert((await fx.locator('[data-f="who"] option').allTextContents()).filter(x => x.startsWith('the player')).length === 1, 'and the player is offered once');
  await p.locator('#spotCard [data-use="0"] [data-act="effect:0"] button[title="Remove"]').click();
  await p.evaluate(() => change(() => { doc.vars.length = 0; }));
  await p.click('#spotCard [data-use="0"] [data-add="effect"]');
  e0 = (await effects())[0];
  assert(e0.do === 'grant' && e0.who === '', `a new grant on a use goes to the player (${e0.do} ${e0.who})`);
  await away(); for (let i = 0; i < 5; i++) await undo();
  assert((await effects()).length === 0 && await p.evaluate(() => doc.vars.length === 1), 'and undo takes it all back');

  // ---- problems are shown under the use and the talk they name, not under one whose name only starts the same
  await p.evaluate(() => change(() => {
    const door = doc.spots.find(x => x.id === 'door');
    for (let i = 0; i < 9; i++) door.uses.push({ thing: '', when: { var: 'trust', op: '>=', val: i + 1 }, say: 'Use ' + (door.uses.length + 1), effects: [], goto: '', consume: false });
    door.uses[9].goto = 'nowhere';
    doc.characters.push({ id: 'cx', name: 'Cook\'s boy', color: '#ffffff', sprite: '', look: {}, goals: [], schedule: [], interrupts: [], holds: {} });
    doc.talks.push({ who: 'cx', place: 'pantry', scene: 'pantry_visit', when: null });
  }));
  await settle();
  assert((await p.locator('#spotCard [data-use="9"] .pmsg').allTextContents()).some(x => x.includes("goes to 'nowhere'")), 'the problem of use 10 is shown under use 10');
  assert(!(await p.locator('#spotCard [data-use="0"] .pmsg').allTextContents()).some(x => x.includes('nowhere')) && await p.locator('#spotCard [data-use="0"].error').count() === 0, 'and not under use 1');
  assert((await p.locator('#spotSide [data-talk="1"] .pmsg').allTextContents()).some(x => x.includes('no portrait')), "a talk with someone with no portrait says so");
  assert(await p.locator('#spotSide [data-talk="0"] .pmsg').count() === 0, "and the talk with c does not take on cx's problems");
  await away(); await undo();

  // ---- a talk with no scene yet is saved, and shown as an error on that talk
  await p.click('#spotSide [data-add="talk"]');
  await p.locator('#spotSide [data-talk="1"] [data-f="who"]').selectOption('c');
  await p.locator('#spotSide [data-talk="1"] [data-f="scene"]').selectOption('');
  await settle();
  let talks = await p.evaluate(() => doc.talks);
  assert(talks.length === 2 && talks[1].who === 'c' && talks[1].scene === '', 'a talk can be left with no scene yet');
  assert(await p.locator('#spotSide [data-talk="1"].error').count() === 1 && (await p.locator('#spotSide [data-talk="1"] .pmsg').allTextContents()).some(x => x.includes('goes to no scene')), 'a talk with no scene is an error shown on it');
  assert(await p.locator('#spotSide [data-talk="0"] .pmsg').count() === 0 && await p.locator('#spotSide [data-talk="0"].error').count() === 0, 'and not on the other talk with the same person, which has a scene');
  let saved2 = await save();
  assert(/^talk c \| pantry$/m.test(saved2) && /^talk c \| pantry \| pantry_visit$/m.test(saved2), 'the story saves, with the talk that has no scene yet');
  if (!(await p.locator('#probs').isVisible())) await p.click('#probBtn');
  await p.locator('#probs .prow', { hasText: 'talking to c goes to no scene' }).click();
  await sleep(100);
  assert(await p.locator('#spotSide [data-talk="1"].flash').count() === 1 && await p.locator('#spotSide [data-talk="0"].flash').count() === 0, 'clicking the problem leads to the talk with no scene');
  await p.locator('#spotSide [data-talk="1"] [data-f="scene"]').selectOption('study_visit');
  await settle();
  assert(await p.locator('#spotSide [data-talk="1"] .pmsg').count() === 0, 'once it has a scene the problem is gone');

  // ---- what the map, a hotspot or a talk still names cannot be deleted
  await p.evaluate(() => change(() => {
    doc.vars.push({ id: 'luck', label: 'Luck', initial: 0, meter: 0, good: true, character: '', hidden: false });
    doc.map.places.find(x => x.place === 'pantry').open = { var: 'luck', op: '>=', val: 1 };
    doc.characters.push({ id: 'g', name: 'Gardener', color: '#ffffff', sprite: 'q', look: {}, goals: [], schedule: [], interrupts: [], holds: {} });
    doc.talks.push({ who: 'g', place: 'pantry', scene: 'pantry_visit', when: null });
  }));
  assert(await p.evaluate(() => usesOfThing('thread').length > 0 && usesOfChar('g').includes('talking to g') && usesOfVar('luck').some(u => u.text.startsWith("map place 'pantry'"))), 'a hotspot take, a talk and a map condition count as uses');
  await p.click('.tabs button[data-tab="props"]');
  await p.locator('.card[data-id="luck"] button.danger').click();
  assert(await p.evaluate(() => doc.vars.some(v => v.id === 'luck')) && (await p.textContent('#toast')).includes('still used'), 'a property only a map place asks after cannot be deleted');
  await p.locator('#things .card[data-thing="thread"] button.danger').click();
  assert(await p.evaluate(() => doc.things.some(t => t.id === 'thread')) && (await p.textContent('#toast')).includes('still used'), 'a thing only a hotspot hands out cannot be deleted');
  await p.click('.tabs button[data-tab="cast"]');
  await p.evaluate(() => { openChar = 'g'; renderLeft(); });
  await p.locator('button.danger', { hasText: 'Delete character' }).click();
  assert(await p.evaluate(() => doc.characters.some(c => c.id === 'g')) && (await p.textContent('#toast')).includes('talking to g'), 'a character only a talk names cannot be deleted');

  assert(!errs.length, 'no page errors: ' + errs.join('; '));
})().catch(e => { console.log('FAIL: ' + (e.stack || e)); process.exitCode = 1; }).finally(async () => {
  if (browser) await browser.close().catch(() => {});
  for (const pr of procs) pr.kill();
  if (!process.argv[2]) fs.rmSync(tmp, { recursive: true, force: true });
});
