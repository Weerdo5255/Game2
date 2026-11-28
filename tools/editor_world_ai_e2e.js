// End-to-end test of the World view's grid and of making objects for a 3D
// place with a language model, in a real browser (WebGL included), against
// the stand-in for the Claude API and Ollama (tools/mock_ai_server.py: no
// key, no network, no GPU).
//
//   cargo build && node tools/editor_world_ai_e2e.js [screenshot-dir]
//
// Needs Node with Playwright and Chromium, and Python 3. Everything happens
// in a temporary folder; the repository's stories are not touched.
const { chromium } = require('playwright');
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'story-wai-'));
const out = process.argv[2] || null;
const exe = path.join(root, 'target', 'debug', process.platform === 'win32' ? 'below-stairs.exe' : 'below-stairs');
const assert = (c, m) => { if (!c) { console.log('FAIL: ' + m); process.exitCode = 1; } else console.log('ok: ' + m); };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const procs = [];
let browser = null;

(async () => {
  fs.mkdirSync(path.join(tmp, 'assets'));
  const main = path.join(tmp, 'assets', 'story.txt');
  fs.copyFileSync(path.join(root, 'assets', 'story.txt'), main);
  const log = path.join(tmp, 'ai.json');
  const mock = spawn('python3', [path.join(root, 'tools', 'mock_ai_server.py'), log], { stdio: ['ignore', 'pipe', 'inherit'] });
  procs.push(mock);
  const mockUrl = await new Promise(r => mock.stdout.once('data', d => r(String(d).trim())));
  const PORT = 7949;
  const env = { ...process.env, ANTHROPIC_BASE_URL: mockUrl, ANTHROPIC_API_KEY: 'test-key-not-real', OLLAMA_HOST: mockUrl };
  delete env.ANTHROPIC_AUTH_TOKEN;
  procs.push(spawn(exe, ['--editor', '--story', main, '--stories', path.join(tmp, 'stories'), '--port', String(PORT), '--no-browser'], { stdio: 'ignore', env }));
  await sleep(800);
  const sent = () => JSON.parse(fs.readFileSync(log, 'utf8'));

  const b = browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] });
  const p = await b.newPage({ viewport: { width: 1600, height: 1000 } });
  p.setDefaultTimeout(15000);
  const errs = [];
  p.on('pageerror', e => errs.push('pageerror: ' + e.message));
  p.on('dialog', d => d.accept());
  await p.goto(`http://127.0.0.1:${PORT}/`);
  await p.waitForSelector('.node');
  // where a point of the world is on the page, by the editor's own camera
  const onScreen = at => p.evaluate(at => { const m = world.vp, c = document.querySelector('#worldCanvas').getBoundingClientRect(); const x = m[0] * at[0] + m[4] * at[1] + m[8] * at[2] + m[12], y = m[1] * at[0] + m[5] * at[1] + m[9] * at[2] + m[13], w = m[3] * at[0] + m[7] * at[1] + m[11] * at[2] + m[15]; return [c.left + (x / w + 1) / 2 * c.width, c.top + (1 - y / w) / 2 * c.height]; }, at);
  // the whole view's pixels, to tell what drawing something changes
  const pixels = () => p.evaluate(() => { drawWorld(); const g = world.gl.gl, w = g.canvas.width, h = g.canvas.height, px = new Uint8Array(w * h * 4); g.readPixels(0, 0, w, h, g.RGBA, g.UNSIGNED_BYTE, px); return Array.from(px); });
  const differ = (a, b) => { let n = 0; for (let i = 0; i < a.length; i += 4) if (Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]) > 6) n++; return n; };
  const onGrid = (v, step) => Math.abs(v / step - Math.round(v / step)) < 1e-6;
  const field = axis => p.locator(`#worldRight input[data-axis="${axis}"]`);
  const blur = () => p.evaluate(() => document.activeElement && document.activeElement.blur());

  // ---- the grid: on by default, shown in the toolbar and on the floor
  await p.click('#worldBtn');
  await p.waitForFunction(() => world.data && world.gl);
  await p.locator('#worldLeft button', { hasText: 'An empty room' }).click();
  await p.waitForFunction(() => world.data.parts.length === 1);
  assert(await p.evaluate(() => world.snap.on && world.snap.step === 0.5 && world.snap.turn === 15) && await p.isChecked('#worldSnap') && await p.inputValue('#worldSnapStep') === '0.5' && await p.inputValue('#worldSnapTurn') === '15', 'snapping is on by default: 0.5 m and 15 degrees, shown in the toolbar');
  assert(/G turns snapping/.test(await p.textContent('#worldSnapNote')), 'the toolbar says how to toggle it and suspend it');
  // the rule itself, as the game has it too: nearest multiple from the origin, halves away from zero
  assert(await p.evaluate(() => snapTo(0.74, 0.5) === 0.5 && snapTo(0.76, 0.5) === 1 && snapTo(-0.25, 0.5) === -0.5 && snapTo(0.25, 0.5) === 0.5 && snapTo(1.04, 0.1) === 1 && snapTo(-7.6, 15) === -15 && snapTo(52, 45) === 45 && snapTo(3.3, 0) === 3.3), 'snapTo: the nearest multiple of the step, halves away from zero, as Rust rounds');
  const withGrid = await pixels();
  await p.evaluate(() => { world.snap.on = false; });
  const without = await pixels();
  await p.evaluate(() => { world.snap.on = true; world.snap.step = 0.25; });
  const finer = await pixels();
  await p.evaluate(() => { world.snap.step = 0.5; drawWorld(); });
  const lines = differ(withGrid, without), finerLines = differ(finer, without);
  assert(lines > 500 && finerLines > lines, `a faint grid is drawn on the floor at the step while snapping (${lines} pixels at 0.5 m, ${finerLines} at 0.25 m)`);
  if (out) { fs.mkdirSync(out, { recursive: true }); await p.screenshot({ path: path.join(out, 'world_grid.png') }); }

  // ---- adding and dragging keep to the grid
  await p.evaluate(() => { world.cam.target = [0.37, 1, -0.61]; });
  await p.click('[data-add-part="box"]');
  let box = await p.evaluate(() => world.data.parts[1].at);
  assert(onGrid(box[0], 0.5) && onGrid(box[2], 0.5) && box[0] === 0.5 && box[2] === -0.5, 'a part added where the view looks is put on the grid: ' + box);
  await p.evaluate(() => { world.cam.target = [0, 1, 0]; drawWorld(); });
  let from = await onScreen(box), to = await onScreen([2.4, box[1], 0.9]);
  await p.mouse.move(from[0], from[1]); await p.mouse.down(); await p.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 }); await p.mouse.move(to[0], to[1], { steps: 4 }); await p.mouse.up();
  box = await p.evaluate(() => world.data.parts[1].at);
  assert(box[0] === 2.5 && box[2] === 1 && box[1] === 0.5, 'dragging moves it across the floor from grid line to grid line: ' + box);
  // Alt held: free
  from = await onScreen(box); to = await onScreen([-1.3, box[1], 1.7]);
  await p.mouse.move(from[0], from[1]); await p.mouse.down(); await p.keyboard.down('Alt');
  await p.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 }); await p.mouse.move(to[0], to[1], { steps: 4 });
  const altNote = await p.textContent('#worldSnapNote');
  await p.mouse.up(); await p.keyboard.up('Alt');
  box = await p.evaluate(() => world.data.parts[1].at);
  assert(Math.abs(box[0] + 1.3) < 0.1 && Math.abs(box[2] - 1.7) < 0.1 && !onGrid(box[0], 0.5) && /suspended while Alt/.test(altNote), 'holding Alt while dragging places it freely (and the toolbar says so): ' + box);
  assert(/G turns/.test(await p.textContent('#worldSnapNote')) && await p.evaluate(() => !world.alt), 'letting go of Alt brings snapping back');
  // Alt held first, then pressing on the part (the natural order): it is still the part that moves, freely
  const keep = box.slice();
  await p.evaluate(() => { world.data.parts[1].at = [2, world.data.parts[1].at[1], -1]; drawWorld(); });
  box = await p.evaluate(() => world.data.parts[1].at);
  const camBefore = await p.evaluate(() => JSON.stringify(world.cam));
  from = await onScreen(box); to = await onScreen([2.9, box[1], -2.2]);
  await p.keyboard.down('Alt'); await p.mouse.move(from[0], from[1]);
  await p.mouse.down();
  await p.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 }); await p.mouse.move(to[0], to[1], { steps: 4 });
  await p.mouse.up(); await p.keyboard.up('Alt');
  box = await p.evaluate(() => world.data.parts[1].at);
  assert(Math.abs(box[0] - 2.9) < 0.1 && Math.abs(box[2] + 2.2) < 0.1 && await p.evaluate(() => JSON.stringify(world.cam)) === camBefore, 'Alt held before pressing on a part drags the part freely, not the view: ' + box);
  await p.keyboard.press('Control+z');
  await p.evaluate(k => { world.data.parts[1].at = k; world.sel = { kind: 'part', i: 1 }; renderWorldPanels(); drawWorld(); }, keep);
  box = await p.evaluate(() => world.data.parts[1].at);
  // Shift: up and down, on the grid too (one step of a drag, by the page's own function)
  const up = await p.evaluate(() => { const s = worldSelected(), g = { y: 500, y0: s.at[1], start: s.at.slice(), group: [] }; dragTo(g, s, { shiftKey: true, altKey: false, clientY: 500 - 61 }); const snapped = s.at[1]; dragTo(g, s, { shiftKey: true, altKey: true, clientY: 500 - 61 }); return [snapped, s.at[1], g.y0]; });
  assert(onGrid(up[0], 0.5) && up[0] > up[2] && !onGrid(up[1], 0.5), `Shift-dragging moves it up on the grid (${up[0]}), or freely with Alt (${up[1]})`);
  await p.keyboard.press('Control+z');

  // ---- a copy never lands on its original, even on a coarse grid; long object names stay groupable
  const dup = await p.evaluate(() => {
    world.snap.step = 1; const s = world.data.parts[1]; const before = world.data.parts.length;
    s.at[0] = 0; s.size[0] = 0.2; world.sel = { kind: 'part', i: 1 }; renderWorldPanels();
    document.getElementById('partDup').click();
    const c = world.data.parts[world.data.parts.length - 1];
    world.snap.step = 0.5; return [world.data.parts.length - before, c.at[0]];
  });
  assert(dup[0] === 1 && dup[1] !== 0, 'Duplicate on a 1 m grid puts the copy beside a thin part, not inside it: ' + dup);
  await p.keyboard.press('Control+z');
  const longName = await p.evaluate(() => {
    const long = 'Grandfather clock with brass pendulum ab'; world.data.parts.push({ ...JSON.parse(JSON.stringify(world.data.parts[1])), name: long + ': case' });
    const fresh = freshObjectName(long + 'cdef'), out = [fresh.length, objectOf(fresh + ': case') === fresh];
    world.data.parts.pop(); return out;
  });
  assert(longName[0] <= 40 && longName[1], 'a numbered copy of a 40-letter object name is still a name its parts group under: ' + longName);

  // ---- the arrows of the position and turn fields step along the grid; typed numbers are kept
  await p.evaluate(() => { world.sel = { kind: 'part', i: 1 }; renderWorldPanels(); });
  assert(await field('x').getAttribute('step') === '0.5' && await field('ry').getAttribute('step') === '15' && await field('w').getAttribute('step') === '0.1', 'the position fields step by the grid, the turn fields by the turn step, the size fields as before');
  await field('x').fill('0.3'); await field('x').blur();
  assert(await p.evaluate(() => world.data.parts[1].at[0] === 0.3), 'a number typed in is kept as typed');
  await field('x').focus(); await p.keyboard.press('ArrowUp'); await field('x').blur();
  const x1 = await p.evaluate(() => world.data.parts[1].at[0]);
  await field('x').focus(); await p.keyboard.press('ArrowUp'); await field('x').blur();
  const x2 = await p.evaluate(() => world.data.parts[1].at[0]);
  await field('ry').fill('10'); await field('ry').blur();
  await field('ry').focus(); await p.keyboard.press('ArrowUp'); await p.keyboard.press('ArrowUp'); await field('ry').blur();
  const ry = await p.evaluate(() => world.data.parts[1].rot[1]);
  assert(x1 === 0.5 && x2 === 1 && ry === 30, `the arrow keys go to the next grid line (0.3 -> ${x1} -> ${x2}) and the next turn step (10 -> ${ry})`);

  // ---- G toggles, the step can be chosen, and the choice is remembered
  await blur(); await p.keyboard.press('g');
  assert(await p.evaluate(() => !world.snap.on) && !(await p.isChecked('#worldSnap')) && await field('x').getAttribute('step') === '0.1', 'G turns snapping off (the toolbar and the fields follow)');
  await p.evaluate(() => { world.cam.target = [0.37, 1, -0.61]; });
  await p.click('[data-add-part="sphere"]');
  assert(await p.evaluate(() => world.data.parts[2].at[0] === 0.37), 'with snapping off, a part is added exactly where the view looks');
  await p.keyboard.press('Control+z');
  await blur(); await p.keyboard.press('g');
  assert(await p.evaluate(() => world.snap.on) && await p.isChecked('#worldSnap'), 'and G turns it on again');
  await p.evaluate(() => { world.sel = { kind: 'part', i: 1 }; renderWorldPanels(); });
  await field('x').focus(); await p.keyboard.type('g');
  assert(await p.evaluate(() => world.snap.on), 'typing g in a field does not toggle it');
  await blur();
  await p.selectOption('#worldSnapStep', '0.25'); await p.selectOption('#worldSnapTurn', '45');
  assert(await p.evaluate(() => world.snap.step === 0.25 && world.snap.turn === 45 && JSON.parse(localStorage.getItem('story-editor:worldSnap')).step === 0.25), 'the step and the turn step can be chosen, and are remembered');
  await p.selectOption('#worldSnapStep', '0.5'); await p.selectOption('#worldSnapTurn', '15');

  // ---- making an object with AI
  await p.evaluate(() => { world.data.parts[0].name = 'flagstones'; world.sel = null; world.cam.target = [-1.2, 1, 2.2]; world.cam.yaw = 0.6; world.cam.pitch = 0.55; renderWorldPanels(); drawWorld(); });
  const partsBefore = await p.evaluate(() => world.data.parts.length), lightsBefore = await p.evaluate(() => world.data.lights.length);
  await p.click('#worldAiBtn');
  await p.waitForSelector('#aiDlg.show.side #aiBrief');
  await p.waitForFunction(() => ai.status);
  assert(await p.inputValue('#aiProvider') === 'claude' && await p.locator('#aiStyle').count() === 0 && /A new object for 'pantry'/.test(await p.textContent('#aiBody h2')), 'the dialog asks for an object for this place, with the same choice of provider and model, and no art style');
  assert(await p.evaluate(() => { const r = document.querySelector('#aiDlg > div').getBoundingClientRect(), c = document.querySelector('#worldCanvas').getBoundingClientRect(); return r.right <= c.left + 1 && getComputedStyle(document.querySelector('#aiDlg')).backgroundColor === 'rgba(0, 0, 0, 0)'; }), 'it stands beside the view, which stays in sight');
  await p.fill('#aiBrief', 'a small table with a candle on it');
  await p.click('#aiGo');
  await p.waitForSelector('#aiMade #aiAdd');
  const req = sent().filter(r => r.path === '/v1/messages').pop();
  const user = req.body.messages[0].content, schema = req.body.output_config.format.schema;
  assert(/^You build objects/.test(req.body.system) && /base/.test(req.body.system), 'Claude is given the instructions for building an object');
  assert(schema.properties.parts && schema.properties.lights && schema.properties.parts.items.properties.turn.properties.x && !schema.properties.layers, 'and asked for JSON of the object\'s shape: parts with at, size and turn, and lights');
  assert(user.includes('Below Stairs') && user.includes("place 'pantry'") && user.includes('walkable floor runs from x -6.0 to 6.0') && user.includes('flagstones') && user.includes('Make this: a small table with a candle on it'), 'with the story, the place as it is in the view (not yet saved), its size and what is in it');
  // the preview: highlighted where the middle of the view meets the floor, on the grid
  let shown = await p.evaluate(() => { const m = aiObjectPlaced(); return m && { at: world.aiSpot.at, n: m.parts.length, l: m.lights.length, top: m.parts[0].at, name: ai.made.name }; });
  assert(shown && shown.n === 7 && shown.l === 1 && shown.name === 'candle table' && onGrid(shown.at[0], 0.5) && onGrid(shown.at[2], 0.5) && shown.at[1] === 0, 'the object is previewed on the floor where the view looks, on the grid: ' + JSON.stringify(shown && shown.at));
  assert(Math.abs(shown.top[0] - shown.at[0]) < 1e-6 && Math.abs(shown.top[1] - 0.74) < 1e-6, 'its parts stand about its base');
  const previewed = await pixels();
  await p.evaluate(() => { const keep = ai.pick; ai.pick = -1; drawWorld(); window.__keep = keep; });
  const unpreviewed = await pixels();
  await p.evaluate(() => { ai.pick = window.__keep; drawWorld(); });
  assert(differ(previewed, unpreviewed) > 200, 'and drawn highlighted in the view (' + differ(previewed, unpreviewed) + ' pixels)');
  if (out) await p.screenshot({ path: path.join(out, 'world_ai_preview.png') });
  // on a selected part, and turned
  await p.evaluate(() => { world.sel = { kind: 'part', i: 1 }; world.data.parts[1].name = 'crate'; });
  await p.click('#aiObjHere');
  shown = await p.evaluate(() => world.aiSpot);
  const crate = await p.evaluate(() => world.data.parts[1]);
  assert(shown.on === 'crate' && shown.at[1] === crate.at[1] + crate.size[1] / 2 && /on the crate/.test(await p.textContent('#aiObjSpot')), 'with a part selected it stands on top of it');
  await p.evaluate(() => { world.sel = null; });
  await p.click('#aiObjHere');
  await p.click('#aiObjTurn');
  shown = await p.evaluate(() => { const m = aiObjectPlaced(); return { spot: world.aiSpot, rot: m.parts[0].rot[1], leg: m.parts[1].at, base: ai.made.parts[1].at }; });
  assert(shown.spot.on === '' && shown.spot.turn === 15 && shown.rot === 15 && Math.abs(Math.hypot(shown.leg[0] - shown.spot.at[0], shown.leg[2] - shown.spot.at[2]) - Math.hypot(shown.base[0], shown.base[2])) < 1e-3, 'it can be placed again on the floor, and turned about its base by the turn step');
  // another try is kept
  await p.click('#aiGo');
  await p.waitForFunction(() => ai.tries.length === 2 && !ai.busy);
  assert(await p.locator('#aiTries button').count() === 2, 'trying again keeps the earlier try');
  // add: one step to undo
  const undoBefore = await p.evaluate(() => world.undo.length);
  await p.click('#aiAdd');
  const added = await p.evaluate(() => ({ parts: world.data.parts.length, lights: world.data.lights.length, names: world.data.parts.slice(-7).map(q => q.name), undo: world.undo.length, open: document.querySelector('#aiDlg').classList.contains('show'), preview: aiObjectPlaced(), rot: world.data.parts[world.data.parts.length - 7].rot[1], dirty: world.dirty }));
  assert(added.parts === partsBefore + 7 && added.lights === lightsBefore + 1 && added.names.every(n => n.startsWith('candle table: ')) && added.names[0] === 'candle table: top' && added.rot === 15, 'Add puts the parts (named after the object) and its light into the place, as placed: ' + added.names.slice(0, 3).join(', '));
  assert(added.undo === undoBefore + 1 && !added.open && !added.preview && added.dirty, 'as one step to undo, and the dialog closes');
  assert((await p.locator('#worldList .srow', { hasText: 'candle table: ' }).count()) === 7, 'the list shows them together by their names');
  await blur(); await p.keyboard.press('Control+z');
  assert(await p.evaluate(([n, l]) => world.data.parts.length === n && world.data.lights.length === l, [partsBefore, lightsBefore]), 'one Undo takes the whole object away');

  // ---- two objects, and moving one as a whole
  for (let k = 0; k < 2; k++) {
    await p.click('#worldAiBtn');
    await p.waitForSelector('#aiDlg.show #aiBrief');
    await p.fill('#aiBrief', 'a small table with a candle on it');
    await p.click('#aiGo'); await p.waitForSelector('#aiMade #aiAdd');
    await p.click('#aiAdd');
  }
  const names = await p.evaluate(() => [...new Set(world.data.parts.map(q => objectOf(q.name)).filter(Boolean))]);
  assert(names.length === 2 && names.includes('candle table') && names.includes('candle table 2'), 'each object gets a name of its own: ' + names.join(' | '));
  const first = await p.evaluate(() => world.data.parts.findIndex(q => q.name === 'candle table: top'));
  await p.evaluate(i => { world.sel = { kind: 'part', i }; renderWorldPanels(); }, first);
  assert(await p.isChecked('#partGroup') && /7 parts of .candle table/.test(await p.textContent('#worldRight')), "a part of an object offers to move the whole object");
  const atOf = () => p.evaluate(() => world.data.parts.map(q => [objectOf(q.name), q.at.slice()]));
  const before = await atOf();
  const x0 = before[first][1][0];
  await field('x').fill(String(x0 + 1)); await field('x').blur();
  let after = await atOf();
  assert(after.every(([o, at], i) => o === 'candle table' ? Math.abs(at[0] - before[i][1][0] - 1) < 1e-6 : at[0] === before[i][1][0]), 'changing its position moves the whole object, and nothing else');
  // dragging too (seen from above, where nothing else stands in front of it)
  await p.evaluate(at => { world.cam.target = at.slice(); world.cam.pitch = 1.4; world.cam.dist = 6; drawWorld(); }, after[first][1]);
  from = await onScreen(after[first][1]); to = await onScreen([after[first][1][0] - 1, after[first][1][1], after[first][1][2] + 1]);
  await p.mouse.move(from[0], from[1]); await p.mouse.down(); await p.mouse.move(to[0], to[1], { steps: 6 }); await p.mouse.up();
  const dragged = await atOf();
  const sel = await p.evaluate(() => world.sel.i);
  const moved = [dragged[sel][1][0] - after[sel][1][0], dragged[sel][1][2] - after[sel][1][2]];
  assert(dragged.every(([o, at], i) => o === dragged[sel][0] ? Math.abs(at[0] - after[i][1][0] - moved[0]) < 1e-6 && Math.abs(at[2] - after[i][1][2] - moved[1]) < 1e-6 : at[0] === after[i][1][0]) && (moved[0] !== 0 || moved[1] !== 0), 'dragging a part moves its whole object with it: by ' + moved);
  await p.evaluate(i => { world.sel = { kind: 'part', i }; renderWorldPanels(); }, first);
  await p.uncheck('#partGroup');
  after = await atOf();
  await field('x').fill(String(after[first][1][0] + 1)); await field('x').blur();
  const alone = await atOf();
  assert(alone.filter((q, i) => q[1][0] !== after[i][1][0]).length === 1, 'unless "move the whole object" is turned off');
  await p.check('#partGroup');

  // ---- from Ollama, Stop, Escape, and what the server refuses
  await p.click('#worldAiBtn');
  await p.waitForSelector('#aiDlg.show #aiBrief');
  await p.selectOption('#aiProvider', 'ollama');
  await p.fill('#aiBrief', 'a lamp');
  await p.click('#aiGo'); await p.waitForSelector('#aiMade #aiAdd');
  const chat = sent().filter(r => r.path === '/api/chat').pop();
  assert(chat && chat.body.format.properties.parts && /^You build objects/.test(chat.body.messages[0].content), 'Ollama is asked the same way, with the object schema as its format');
  await p.selectOption('#aiProvider', 'claude');
  await p.fill('#aiBrief', 'a busy market stall');
  await p.click('#aiGo');
  await p.waitForSelector('#aiStop');
  await p.click('#aiStop');
  await p.waitForSelector('#aiError');
  assert(/Stopped/.test(await p.textContent('#aiError')), 'a request can be stopped');
  await p.keyboard.press('Escape');
  assert(await p.evaluate(() => !document.querySelector('#aiDlg').classList.contains('show') && !aiObjectPlaced()), 'Escape closes the dialog and the preview goes with it');
  const post = body => p.evaluate(b => fetch('/api/ai/object', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) }).then(async r => [r.status, await r.json()]), body);
  let [code, r] = await post({ story: 'main', place: 'nowhere', provider: 'claude', brief: 'a chair' });
  assert(code === 400 && /no place called/.test(r.error), 'an object for a place the story does not have is refused');
  [code, r] = await post({ story: 'main', place: 'study', provider: 'claude', brief: '  ' });
  assert(code === 400 && /say what to make/.test(r.error), 'and so is an empty description');
  [code, r] = await post({ story: 'main', place: 'study', provider: 'claude', brief: 'a chair' });
  assert(code === 200 && r.parts.length === 7 && r.lights[0].kind === 'point' && sent().filter(x => x.path === '/v1/messages').pop().body.messages[0].content.includes("place 'study'"), "without the page's version of the place, the saved one is described");

  // ---- saved with the place
  await p.keyboard.press('Control+s');
  await p.waitForFunction(() => !world.dirty && world.custom);
  const saved = JSON.parse(fs.readFileSync(path.join(tmp, 'assets', 'world', 'pantry.json'), 'utf8'));
  assert(saved.parts.filter(q => (q.name || '').startsWith('candle table: ')).length === 7 && saved.lights.length === lightsBefore + 2, 'the objects are saved with the place');
  if (out) await p.screenshot({ path: path.join(out, 'world_ai_added.png') });

  console.log('page errors:', JSON.stringify(errs));
  if (errs.length) process.exitCode = 1;
  await b.close();
})().catch(e => { console.log('CRASH', e.message); process.exitCode = 1; }).finally(async () => { if (browser) await browser.close().catch(() => {}); procs.forEach(c => c.kill()); fs.rmSync(tmp, { recursive: true, force: true }); });
