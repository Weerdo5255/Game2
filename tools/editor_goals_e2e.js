// End-to-end test of characters' goals and the story's cheat codes in the
// editor: made in a real browser, undone and redone, saved, played by the
// game, reloaded, checked and found.
//
//   cargo build && node tools/editor_goals_e2e.js [screenshot-dir]
const { chromium } = require('playwright');
const { spawn, spawnSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'story-goals-'));
const out = process.argv[2] || tmp;
const exe = path.join(root, 'target', 'debug', process.platform === 'win32' ? 'below-stairs.exe' : 'below-stairs');
const assert = (c, m) => { if (!c) { console.log('FAIL: ' + m); process.exitCode = 1; } else console.log('ok: ' + m); };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const procs = [];
let browser = null;

const STORY = `title The Cellar Key
character m | Marlowe | #96e6a0 | -
character p | Peregrine | #c8b4ff | p
character q | Quince | #ffd27f | q
character c | Cook | #ffb070 | c
item key | Cellar key
holds c | key 1
clock 08:00 | 5
schedule c | 05:00 pantry
var trust | Trust | 0 | meter=3 good

*start
bg pantry
n: Eight o'clock in the pantry.
m: Quince was in here a moment ago.
m: Cook looks cross.
n: The kettle sings.
end Done
`;

(async () => {
  fs.mkdirSync(path.join(tmp, 'assets'));
  const main = path.join(tmp, 'assets', 'story.txt');
  fs.writeFileSync(main, STORY);
  const PORT = 7955;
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
  const problemsNow = () => p.evaluate(() => fetch('/api/validate', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(doc) }).then(r => r.json()).then(r => r.problems.filter(x => x.level === 'error').map(x => x.msg)));
  const commit = async loc => { await loc.blur(); await sleep(50); };
  const quince = () => p.evaluate(() => doc.characters.find(c => c.id === 'q'));
  const undo = () => p.keyboard.press('Control+z');
  // (keyboard shortcuts are for the page, not for a field being typed in)
  const away = () => p.evaluate(() => document.activeElement.blur());

  // ---- a goal for Quince, made in the Cast tab
  await p.click('.tabs button[data-tab="cast"]');
  await p.locator('#leftBody .card .head', { hasText: 'Quince' }).click();
  await p.click('[data-add="goal"]');
  let q = await quince();
  assert(q.goals.length === 1 && q.goals[0].id === 'goal' && q.goals[0].steps.length === 1 && q.goals[0].steps[0].do === 'wait', 'a new goal starts with an id, a label and one step');
  const goal = k => p.locator(`[data-goal="q:${k}"]`);
  await goal(0).locator('[data-f="id"]').fill('find_key'); await commit(goal(0).locator('[data-f="id"]'));
  await goal(0).locator('[data-f="label"]').fill('Find the cellar key'); await commit(goal(0).locator('[data-f="label"]'));
  // the first step: go to the pantry
  const step = (k, s) => goal(k).locator(`[data-act="step:${s}"]`);
  await step(0, 0).locator('[data-f="do"]').selectOption('go');
  assert(await step(0, 0).locator('[data-f="place"]').count() === 1 && await step(0, 0).locator('[data-f="n"]').count() === 0, 'a step shows only the fields of its action (go: a place)');
  assert((await step(0, 0).locator('[data-f="place"] option').allTextContents()).some(t => t.startsWith('away')), 'a go step can send them away');
  await step(0, 0).locator('[data-f="place"]').selectOption('pantry');
  // then take the key from Cook
  await goal(0).locator('[data-add="step"]').click();
  await step(0, 1).locator('[data-f="do"]').selectOption('take');
  const whoOpts = await step(0, 1).locator('[data-f="who"] option').allTextContents();
  assert(!whoOpts.includes('Quince') && whoOpts.includes('Cook'), 'take offers everyone but the goal\'s own character');
  await step(0, 1).locator('[data-f="who"]').selectOption('c');
  await step(0, 1).locator('[data-f="thing"]').selectOption('key');
  // and a rumour, first
  await goal(0).locator('[data-add="step"]').click();
  await step(0, 2).locator('[data-f="do"]').selectOption('note');
  await step(0, 2).locator('[data-f="text"]').fill('Quince is asking after the cellar key.'); await commit(step(0, 2).locator('[data-f="text"]'));
  await step(0, 2).locator('button[title="Move up"]').click();
  await step(0, 1).locator('button[title="Move up"]').click();
  q = await quince();
  assert(JSON.stringify(q.goals[0].steps.map(a => a.do)) === '["note","go","take"]' && q.goals[0].steps[2].who === 'c' && q.goals[0].steps[2].n === 1, 'steps are added, filled in and put in order: ' + JSON.stringify(q.goals[0].steps.map(a => a.do)));
  // succeeds when Quince has the key, by noon
  await goal(0).locator('[data-add="done"]').click();
  const done0 = goal(0).locator('.cond').first();
  await done0.locator('select').first().selectOption('\u0000has');
  await done0.locator('select').first().selectOption('q');
  await done0.locator('select').nth(1).selectOption('key');
  await goal(0).locator('[data-f="by"]').check();
  await goal(0).locator('input[type=time]').fill('12:00'); await commit(goal(0).locator('input[type=time]'));
  // when it succeeds: trust, and an event
  await goal(0).locator('[data-add="ondone"]').click();
  await goal(0).locator('[data-add="ondone"]').click();
  const onDone = s => goal(0).locator(`[data-act="ondone:${s}"]`);
  assert((await onDone(0).locator('[data-f="do"] option').allTextContents()).every(t => !/Go to|Wait/.test(t)), 'what follows a goal\'s end cannot go anywhere or wait');
  await onDone(1).locator('[data-f="do"]').selectOption('event');
  await onDone(1).locator('[data-f="var"]').fill('key_found'); await commit(onDone(1).locator('[data-f="var"]'));
  q = await quince();
  const g0 = q.goals[0];
  assert(g0.done.length === 1 && g0.done[0].var === 'q.key' && g0.done[0].op === '>=' && g0.done[0].val === 1 && g0.by === 720, 'success and a deadline are set with the usual condition and time fields');
  assert(g0.on_done[0].do === 'add' && g0.on_done[0].var === 'trust' && g0.on_done[1].do === 'event' && g0.on_done[1].var === 'key_found' && g0.on_done[1].on, 'what follows success is set');

  // ---- a second goal that waits on the first, kept from the player
  await p.click('[data-add="goal"]');
  await goal(1).locator('[data-f="id"]').fill('deliver'); await commit(goal(1).locator('[data-f="id"]'));
  await goal(1).locator('[data-f="label"]').fill('Bring the key to the Young Master'); await commit(goal(1).locator('[data-f="label"]'));
  await goal(1).locator('[data-f="hidden"]').check();
  await goal(1).locator('[data-f="when"]').check();
  const when1 = goal(1).locator('.cond').first();
  assert((await when1.locator('select').first().locator('option').allTextContents()).some(t => t.includes('Quince: Find the cellar key')), 'conditions can ask how a goal went');
  await when1.locator('select').first().selectOption('goal.q.find_key');
  assert((await when1.locator('select').nth(1).locator('option').allTextContents()).join('|') === 'has succeeded|has failed|is not over yet|is over', 'a goal has succeeded, failed, is not over, or is over');
  await step(1, 0).locator('[data-f="do"]').selectOption('give');
  await step(1, 0).locator('[data-f="who"]').selectOption('p');
  q = await quince();
  assert(q.goals[1].hidden && q.goals[1].when.var === 'goal.q.find_key' && q.goals[1].when.op === '==' && q.goals[1].when.val === 1 && q.goals[1].steps[0].do === 'give' && q.goals[1].steps[0].thing === 'key', 'the second goal is hidden, waits on the first and hands the key over');
  // the day table says where a goal can take someone
  assert((await p.locator('#dayTable .goalgo').textContent()).includes('Quince → pantry'), "the day table notes that a goal's go step takes Quince to the pantry");
  if (out) await goal(0).screenshot({ path: path.join(out, 'goal_card.png') });
  if (out) await p.locator('#left').screenshot({ path: path.join(out, 'cast_goals.png') });

  // ---- undo and redo
  await away();
  await goal(1).locator('button[title="Move up (goals are worked on in order)"]').click();
  assert((await quince()).goals[0].id === 'deliver', 'goals can be reordered');
  await undo();
  assert((await quince()).goals[0].id === 'find_key', 'undo puts them back');
  await step(0, 0).locator('button[title="Remove"]').click();
  assert((await quince()).goals[0].steps.length === 2, 'a step can be removed');
  await away(); await undo();
  assert((await quince()).goals[0].steps[0].text === 'Quince is asking after the cellar key.', 'undo brings the step back');
  await p.keyboard.press('Control+Shift+z'); await undo();
  assert((await quince()).goals[0].steps.length === 3, 'redo and undo again');

  // ---- cheat codes, in Scenes > This story
  await p.click('.tabs button[data-tab="scenes"]');
  await p.click('[data-add="cheat"]');
  const cheat = k => p.locator(`[data-cheat="${k}"]`);
  await cheat(0).locator('[data-f="code"]').fill('ROSEBUD'); await commit(cheat(0).locator('[data-f="code"]'));
  await cheat(0).locator('[data-f="label"]').fill('Every key in the house'); await commit(cheat(0).locator('[data-f="label"]'));
  const effect = (k, s) => cheat(k).locator(`[data-act="effect:${s}"]`);
  assert((await effect(0, 0).locator('[data-f="do"] option').allTextContents()).join('|') === 'Grant|Change property|Set property|Event|Tell the player|Clock on|Make', 'a cheat code can grant, add, set, start an event, tell, move the clock or make something');
  await cheat(0).locator('[data-add="effect"]').click();
  await effect(0, 1).locator('[data-f="do"]').selectOption('grant');
  assert(await effect(0, 1).locator('[data-f="who"] option', { hasText: 'themselves' }).count() === 0, 'a cheat code names who gets something');
  await effect(0, 1).locator('[data-f="who"]').selectOption('m');
  await effect(0, 1).locator('[data-f="n"]').fill('5'); await commit(effect(0, 1).locator('[data-f="n"]'));
  await cheat(0).locator('[data-add="effect"]').click();
  await effect(0, 2).locator('[data-f="do"]').selectOption('time');
  assert(await p.evaluate(() => JSON.stringify(doc.cheats[0].effects.map(a => [a.do, a.var || a.who, a.n]))) === '[["add","trust",1],["grant","m",5],["time","",60]]', 'the cheat code\'s effects are set: ' + await p.evaluate(() => JSON.stringify(doc.cheats[0].effects)));
  if (out) await p.locator('#leftBody .card').first().screenshot({ path: path.join(out, 'cheats.png') });

  // ---- saved as text, played, and reloaded
  let text = await save();
  const want = [
    /^goal q find_key \| Find the cellar key .*\| done q\.key >= 1/m, /^goal q find_key .*\| by 12:00/m,
    /^step q find_key \| note Quince is asking after the cellar key\.$/m, /^step q find_key \| go pantry$/m, /^step q find_key \| take key 1 from c$/m,
    /^on q find_key done \| add trust 1 \| event key_found on$/m,
    /^goal q deliver \| Bring the key to the Young Master .*when goal\.q\.find_key == 1/m, /^goal q deliver .*\| hidden/m, /^step q deliver \| give key 1 to p$/m,
    /^cheat ROSEBUD \| Every key in the house \| add trust 1 \| grant key 5 to m \| time 60$/m,
  ];
  want.forEach(re => assert(re.test(text), 'saved as ' + re));
  const goals = play().find(l => l.startsWith('goals:')) || '';
  assert(goals.includes('q find_key done') && goals.includes('q deliver taken'), 'the game plays the goals made in the editor: ' + goals);
  await p.reload({ waitUntil: 'commit' }); await p.waitForSelector('.node');
  q = await quince();
  assert(q.goals.length === 2 && q.goals[0].steps.length === 3 && q.goals[0].by === 720 && q.goals[1].hidden && await p.evaluate(() => doc.cheats.length === 1 && doc.cheats[0].effects.length === 3), 'goals and cheat codes come back as saved');

  // ---- problems: shown on the goal, and the problem leads to it
  await p.evaluate(() => change(() => doc.characters.find(c => c.id === 'q').goals[1].steps.push({ do: 'give', who: 'zed', thing: 'key', n: 1 })));
  await p.click('.tabs button[data-tab="cast"]');
  if (!(await p.locator('[data-goal="q:1"]').count())) await p.locator('#leftBody .card .head', { hasText: 'Quince' }).click();
  await p.waitForSelector('[data-goal="q:1"].error');
  assert((await p.locator('[data-goal="q:1"] .pmsg').allTextContents()).some(t => t.includes("unknown character 'zed'")), 'a step naming nobody is shown as a problem on its goal');
  await p.click('.tabs button[data-tab="scenes"]');
  await p.click('#probBtn');
  await p.locator('#probs .prow', { hasText: "unknown character 'zed'" }).click();
  await p.waitForSelector('[data-goal="q:1"].flash');
  assert(await p.evaluate(() => tab === 'cast' && openChar === 'q'), 'clicking the problem opens the goal it is about');
  await away(); await undo();
  // a deadline needs a clock
  await p.evaluate(() => change(() => { doc.clock = null; }));
  await p.waitForSelector('[data-goal="q:0"].error');
  assert((await p.locator('[data-goal="q:0"]').textContent()).includes('but the story keeps no clock') && (await problemsNow()).some(m => m.includes('deadline')), 'a deadline without a clock is pointed out');
  await undo();
  // two codes that are the same
  await p.click('.tabs button[data-tab="scenes"]');
  await p.click('[data-add="cheat"]');
  await cheat(1).locator('[data-f="code"]').fill('rose bud'); await commit(cheat(1).locator('[data-f="code"]'));
  await p.waitForSelector('[data-cheat="1"].error');
  assert((await cheat(1).locator('.pmsg').allTextContents()).some(t => t.includes('two cheat codes are the same')), 'a code that is another in different case and spacing is pointed out');
  await away(); await undo(); await undo();
  assert(await p.evaluate(() => doc.cheats.length === 1), 'and undone');
  // typed slowly, the same code is pointed out on its card once the field is left
  await p.click('[data-add="cheat"]');
  await cheat(1).locator('[data-f="code"]').click();
  await p.keyboard.press('Control+a');
  await p.keyboard.type('Rosebud', { delay: 50 });
  await sleep(900);
  await away();
  await p.waitForSelector('[data-cheat="1"].error', { timeout: 5000 }).catch(() => {});
  assert(await cheat(1).evaluate(e => e.classList.contains('error')), 'a problem found while typing shows on the card once the typing is done');
  // a code with spaces at its ends: its problems are still found on its card
  await p.evaluate(() => change(() => { doc.cheats[1].code = 'TULIP '; doc.cheats[1].effects = [{ do: 'add', var: 'nope', n: 1 }]; }));
  await p.waitForSelector('[data-cheat="1"].error', { timeout: 5000 }).catch(() => {});
  assert((await cheat(1).locator('.pmsg').allTextContents()).some(t => t.includes("'nope'")), "a code typed with a space at the end still shows its problems");
  await p.evaluate(() => change(() => doc.cheats.splice(1)));
  // a fresh effect in a story with nothing to change starts as words, so the story still saves
  const fresh = await p.evaluate(() => freshAction('note', ''));
  assert(fresh.text.trim().length > 0, 'a new "tell the player" effect starts with some words');

  // ---- Find looks in goals, rumours and cheat codes
  await p.keyboard.press('Control+f');
  await p.fill('#findQ', 'cellar key');
  const hits = await p.locator('#find .hit').allTextContents();
  assert(hits.some(t => t.startsWith("Quince's goal: Find the cellar key")) && hits.some(t => t.includes('rumour') && t.includes('asking after the cellar key')), 'Find finds goal labels and rumours: ' + JSON.stringify(hits));
  await p.locator('#find .hit', { hasText: "Quince's goal:" }).click();
  await p.waitForSelector('[data-goal="q:0"].flash');
  assert(await p.evaluate(() => tab === 'cast' && openChar === 'q'), 'a hit in a goal opens it');
  await p.fill('#findQ', 'every key');
  assert((await p.locator('#find .hit').allTextContents()).some(t => t.startsWith('cheat code ROSEBUD')), 'Find finds cheat code labels');
  await p.keyboard.press('Escape');

  // ---- play from here with a goal already settled
  await p.evaluate(() => select(sceneIndex('start'), -1, true));
  await p.click('#playWithBtn');
  await p.locator('#playWith select[data-goal="q.find_key"]').selectOption('-1');
  assert(await p.evaluate(() => presetOf(playWith.vals).set['goal.q.find_key'] === -1), 'play from here can start with a goal failed');
  await p.keyboard.press('Escape');

  // ---- renaming keeps what asks after it
  await p.evaluate(() => change(() => { const g = doc.characters.find(c => c.id === 'q').goals[0]; renameEverywhere('goal', 'q.find_key', 'q.hunt'); g.id = 'hunt'; }));
  assert((await quince()).goals[1].when.var === 'goal.q.hunt', "renaming a goal changes the conditions that ask after it");
  await p.evaluate(() => change(() => { renameEverywhere('char', 'c', 'cook'); doc.characters.find(c => c.id === 'c').id = 'cook'; }));
  assert((await quince()).goals[0].steps[2].who === 'cook', 'renaming a character changes the steps that name them');
  assert(await p.evaluate(() => usesOfChar('p').length > 0 && usesOfThing('key').length > 0 && usesOfVar('trust').length > 0), 'a character, thing or property a goal or cheat code uses counts as used');
  // pasting a block that asks after a goal the story has: nothing is said to be missing
  assert(await p.evaluate(() => missingFrom([{ t: 'if', var: 'goal.q.hunt', op: '==', val: 1, target: 'start' }]).length === 0), 'a pasted condition on one of the story\'s goals is not called missing');
  assert(await p.evaluate(() => missingFrom([{ t: 'if', var: 'goal.q.nothing', op: '==', val: 1, target: 'start' }]).join(' ').includes("goal 'q.nothing'")), 'and one on a goal it lacks is called a missing goal');

  console.log('page errors:', JSON.stringify(errs));
  if (errs.length) process.exitCode = 1;
  await b.close();
})().catch(e => { console.log('CRASH', e.message); process.exitCode = 1; }).finally(async () => { if (browser) await browser.close().catch(() => {}); procs.forEach(c => c.kill()); fs.rmSync(tmp, { recursive: true, force: true }); });
