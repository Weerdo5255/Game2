// End-to-end test of the editor's adventure parts: the player character,
// the player's quests, recipes, the scene blocks that act on quests, stop for
// the map or for exploring, and stage cutscenes, and a scene's cutscene
// settings. Each is made in a real browser, undone and redone, saved as text,
// read back, played, checked for problems, found and renamed. Then a recipe
// is duplicated, Play with… and Play here are asked for quest, place and
// hotspot state, and Find finds and replaces what things are called.
//
//   cargo build && node tools/editor_adventure_e2e.js [screenshot-dir]
const { chromium } = require('playwright');
const { spawn, spawnSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'story-adventure-'));
const out = process.argv[2] || '';
const exe = path.join(root, 'target', 'debug', process.platform === 'win32' ? 'below-stairs.exe' : 'below-stairs');
const assert = (c, m) => { if (!c) { console.log('FAIL: ' + m); process.exitCode = 1; } else console.log('ok: ' + m); };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const procs = [];
let browser = null;

const STORY = `title The Brass Key
character p | Peregrine | #c8b4ff | p
character q | Quince | #ffd27f | q
character c | Cook | #ffb070 | c
item key | Brass key
item cloth | Cloth
item thread | Thread
item needle | Needle
item disguise | Disguise
holds p | cloth 2 | thread 1 | needle 1
clock 08:00 | 2
var trust | Trust | 0 | meter=3 good

map Below Stairs
map_place pantry | The pantry | 0.3 0.6 | scene pantry_visit
map_place study | The study | 0.7 0.4 | scene study_visit
spot pantry door | The door to the study | 0.8 0.1 0.15 0.8 | look The study is beyond. | go study_visit

*start
bg axis
show q worried center
q: I have lost the brass key.
n: Where will you look?

*pantry_visit
bg pantry
n: The pantry is cold.
grant p key 1
n: Something glints in the flour: the key!

*study_visit
bg study
n: The study is warm.
end Done | The key is found.

*bell
n: Somewhere a bell rings.
`;

(async () => {
  fs.mkdirSync(path.join(tmp, 'assets'));
  const main = path.join(tmp, 'assets', 'story.txt');
  fs.writeFileSync(main, STORY);
  const PORT = 7961;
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
  const problemsNow = () => p.evaluate(() => fetch('/api/validate', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(doc) }).then(r => r.json()).then(r => r.problems));
  const commit = async loc => { await loc.blur(); await sleep(50); };
  const fill = async (loc, text) => { await loc.fill(text); await commit(loc); };
  const undo = () => p.keyboard.press('Control+z');
  const redo = () => p.keyboard.press('Control+Shift+z');
  const away = () => p.evaluate(() => document.activeElement.blur());
  const docNow = () => p.evaluate(() => JSON.parse(JSON.stringify(doc)));
  const shot = async (loc, name) => { if (out) await loc.screenshot({ path: path.join(out, name) }); };
  const scene = label => p.evaluate(l => select(sceneIndex(l), -1, true), label);
  // (a quest's or recipe's card opens on a click on its head)
  const opened = async card => { if (!(await card.locator('[data-f="id"]').count())) await card.locator('.head').click(); return card; };

  // ---- the player character, under Scenes > This story
  await p.click('.tabs button[data-tab="scenes"]');
  assert(await p.locator('#playerSel').inputValue() === '', 'a story starts with no player character');
  await p.locator('#playerSel').selectOption('p');
  assert((await docNow()).player === 'p', 'the player character is chosen');
  await away(); await undo();
  assert((await docNow()).player === '', 'undo takes the choice back');
  await redo();
  assert((await docNow()).player === 'p' && await p.locator('#playerSel').inputValue() === 'p', 'and redo makes it again');

  // ---- a quest, in the Quests tab
  await p.click('.tabs button[data-tab="quests"]');
  await p.click('[data-add="quest"]');
  const quest = k => p.locator(`[data-quest="${k}"]`);
  assert(await quest(0).locator('[data-f="title"]').count() === 1, 'a new quest opens with its fields');
  await fill(quest(0).locator('[data-f="title"]'), 'Find the brass key');
  await fill(quest(0).locator('[data-f="id"]').first(), 'find');
  await fill(quest(0).locator('[data-f="about"]'), 'Quince lost it somewhere below stairs.');
  // taken up when an event is on
  await quest(0).locator('[data-f="when"]').check();
  const qWhen = quest(0).locator('.cond').first();
  await qWhen.locator('select').first().selectOption('clock');
  await qWhen.locator('input[type=time]').fill('09:00'); await commit(qWhen.locator('input[type=time]'));
  // objectives: the first is met by a scene, the second when the player has the key, the third is optional
  const obj = (k, i) => quest(k).locator(`[data-obj="${i}"]`);
  await fill(obj(0, 0).locator('[data-f="text"]'), 'Ask Quince where it was');
  await fill(obj(0, 0).locator('[data-f="id"]'), 'ask');
  await quest(0).locator('[data-add="objective"]').click();
  await fill(obj(0, 1).locator('[data-f="text"]'), 'Find the key in the pantry');
  await fill(obj(0, 1).locator('[data-f="id"]'), 'get_key');
  await obj(0, 1).locator('[data-f="after"]').check();
  await obj(0, 1).locator('[data-f="done"]').check();
  const keyCond = obj(0, 1).locator('.cond');
  await keyCond.locator('select').first().selectOption('\u0000has');
  await keyCond.locator('select').first().selectOption('p');
  await keyCond.locator('select').nth(1).selectOption('key');
  await quest(0).locator('[data-add="objective"]').click();
  await fill(obj(0, 2).locator('[data-f="text"]'), 'Sew a disguise');
  await fill(obj(0, 2).locator('[data-f="id"]'), 'dress');
  await obj(0, 2).locator('[data-f="optional"]').check();
  // reorder and back
  await obj(0, 2).locator('button[title="Move up"]').click();
  assert((await docNow()).quests[0].objectives.map(o => o.id).join() === 'ask,dress,get_key', 'objectives can be reordered');
  await obj(0, 2).locator('button[title="Move up"]').click();
  let d = await docNow(), q0 = d.quests[0];
  assert(q0.id === 'find' && q0.title === 'Find the brass key' && q0.about.startsWith('Quince lost') && q0.when.var === 'clock' && q0.when.val === 540, 'the quest has an id, a title, a description and when it is taken up');
  assert(q0.objectives.map(o => o.id).join() === 'ask,get_key,dress' && q0.objectives[1].after && q0.objectives[1].done.var === 'p.key' && q0.objectives[1].done.op === '>=' && q0.objectives[2].optional && !q0.objectives[0].done, 'its objectives: met by a scene, by a condition after the one before, and optional');
  // success also needs trust, then that is taken back out; it fails when trust falls, or at 18:00
  await quest(0).locator('[data-add="qdone"]').click();
  assert((await docNow()).quests[0].done.length === 1, 'success can need more conditions');
  await quest(0).locator('.cond', { has: p.locator('select') }).last().locator('button[title="Remove this condition"]').click();
  await quest(0).locator('[data-f="fail"]').check();
  const failCond = quest(0).locator('.cond').last();
  await failCond.locator('select').nth(1).selectOption('<');
  await failCond.locator('input[type=number]').fill('0'); await commit(failCond.locator('input[type=number]'));
  await quest(0).locator('[data-f="by"]').check();
  const by = quest(0).locator('input[type=time]').last();
  await by.fill('18:00'); await commit(by);
  // what follows: trust and a note; on failure, a grant (to the player when nobody is named)
  const act = (k, list, i) => quest(k).locator(`[data-act="${list}:${i}"]`);
  await quest(0).locator('[data-add="qondone"]').click();
  await quest(0).locator('[data-add="qondone"]').click();
  assert((await act(0, 'qondone', 0).locator('[data-f="do"] option').allTextContents()).join('|') === 'Grant|Change property|Set property|Event|Tell the player|Make', "a quest's outcome can grant, change a property, start an event, tell the player or make something");
  await act(0, 'qondone', 1).locator('[data-f="do"]').selectOption('note');
  await fill(act(0, 'qondone', 1).locator('[data-f="text"]'), 'Quince will be pleased with the brass key.');
  await quest(0).locator('[data-add="qonfail"]').click();
  await act(0, 'qonfail', 0).locator('[data-f="do"]').selectOption('grant');
  assert((await act(0, 'qonfail', 0).locator('[data-f="who"] option').allTextContents())[0] === 'the player', 'a grant with nobody named goes to the player');
  d = await docNow(); q0 = d.quests[0];
  assert(q0.done.length === 0 && q0.fail.var === 'trust' && q0.fail.op === '<' && q0.fail.val === 0 && q0.by === 1080, 'it fails when trust falls below 0, or if not done by 18:00');
  assert(q0.on_done.map(a => a.do).join() === 'add,note' && q0.on_fail[0].do === 'grant' && q0.on_fail[0].who === '', 'what follows success and failure is set');
  await shot(quest(0), 'quest_card.png');
  // a second quest, hidden, taken up by a scene
  await p.click('[data-add="quest"]');
  await fill(quest(1).locator('[data-f="title"]').first(), 'Go to the ball');
  await fill(quest(1).locator('[data-f="id"]').first(), 'ball');
  await quest(1).locator('[data-f="hidden"]').check();
  await fill(obj(1, 0).locator('[data-f="text"]'), 'Dance');
  await fill(obj(1, 0).locator('[data-f="id"]'), 'dance');
  // conditions can ask how a quest and an objective stand
  await quest(1).locator('[data-f="when"]').check();
  const ballWhen = quest(1).locator('.cond').first();
  assert((await ballWhen.locator('select').first().locator('option').allTextContents()).some(t => t.includes('quest: Find the brass key')), 'conditions can ask how a quest stands');
  await ballWhen.locator('select').first().selectOption('quest.find');
  assert((await ballWhen.locator('[data-f="state"] option').allTextContents()).join('|') === 'has succeeded|has failed|is under way|is not taken up yet|has been taken up', 'a quest has succeeded, failed, is under way, is not taken up, or has been');
  await ballWhen.locator('select').first().selectOption('quest.find.get_key');
  assert((await ballWhen.locator('[data-f="state"] option').allTextContents()).join('|') === 'is met|is not met yet', 'an objective is met or not');
  await ballWhen.locator('select').first().selectOption('quest.find');
  await ballWhen.locator('[data-f="state"]').selectOption('== 1');
  d = await docNow();
  assert(d.quests[1].hidden && d.quests[1].when.var === 'quest.find' && d.quests[1].when.op === '==' && d.quests[1].when.val === 1, "the second quest is hidden and taken up once the first is under way");
  await quest(1).locator('[data-f="when"]').uncheck();
  // undo and redo
  await quest(1).locator('button[title="Move up"]').first().click();
  assert((await docNow()).quests[0].id === 'ball', 'quests can be reordered');
  await away(); await undo();
  assert((await docNow()).quests[0].id === 'find', 'undo puts them back');
  await redo(); await undo();

  // ---- a recipe
  await p.click('[data-add="recipe"]');
  const recipe = k => p.locator(`[data-recipe="${k}"]`);
  await fill(recipe(0).locator('[data-f="label"]'), 'A disguise');
  await fill(recipe(0).locator('[data-f="id"]').first(), 'disguise');
  const amt = (k, key, i) => recipe(k).locator(`[data-amt="${key}:${i}"]`);
  await amt(0, 'rin', 0).locator('[data-f="thing"]').selectOption('cloth');
  await fill(amt(0, 'rin', 0).locator('[data-f="n"]'), '2');
  await recipe(0).locator('[data-add="rin"]').click();
  await amt(0, 'rin', 1).locator('[data-f="thing"]').selectOption('thread');
  await recipe(0).locator('[data-add="rtool"]').click();
  await recipe(0).locator('[data-tool="0"] [data-f="thing"]').selectOption('needle');
  await amt(0, 'rout', 0).locator('[data-f="thing"]').selectOption('disguise');
  await recipe(0).locator('[data-f="place"]').selectOption('study');
  await fill(recipe(0).locator('[data-f="minutes"]'), '30');
  await recipe(0).locator('[data-f="known"]').check();
  const known = recipe(0).locator('.cond').first();
  await known.locator('select').first().selectOption('quest.find');
  await recipe(0).locator('[data-add="reffect"]').click();
  assert((await recipe(0).locator('[data-act="reffect:0"] [data-f="do"] option').allTextContents()).join('|') === 'Grant|Change property|Set property|Event|Tell the player', 'making something can also grant, change a property, start an event or tell the player');
  assert((await recipe(0).locator('[data-act="reffect:0"] [data-f="do"]').inputValue()) === 'add', 'a new effect changes a property');
  d = await docNow();
  const r0 = d.recipes[0];
  assert(r0.id === 'disguise' && r0.label === 'A disguise' && JSON.stringify(r0.inputs) === '[{"thing":"cloth","n":2},{"thing":"thread","n":1}]' && r0.tools.join() === 'needle' && JSON.stringify(r0.outputs) === '[{"thing":"disguise","n":1}]', 'the recipe uses up cloth and thread, needs a needle and makes a disguise: ' + JSON.stringify(r0));
  assert(r0.place === 'study' && r0.minutes === 30 && r0.known.var === 'quest.find' && r0.known.op === '==' && r0.known.val === 2 && r0.effects[0].do === 'add', "it is made in the study in 30 minutes, once the quest has succeeded, and adds to a property");
  await shot(recipe(0), 'recipe_card.png');
  await shot(p.locator('#left'), 'quests_tab.png');
  // an objective met by making it, and Quince making one as a goal step, and a cheat code that does
  await obj(0, 2).locator('[data-f="done"]').check();
  await obj(0, 2).locator('.cond select').first().selectOption('crafted.disguise');
  d = await docNow();
  assert(d.quests[0].objectives[2].done.var === 'crafted.disguise' && d.quests[0].objectives[2].done.op === '>=' && d.quests[0].objectives[2].done.val === 1, 'conditions can ask how many times something was made');
  await p.click('.tabs button[data-tab="cast"]');
  await p.locator('#leftBody .card .head', { hasText: 'Quince' }).click();
  await p.click('[data-add="goal"]');
  const step = p.locator('[data-goal="q:0"] [data-act="step:0"]');
  assert((await step.locator('[data-f="do"] option').allTextContents()).includes('Make'), "a goal's step can make something");
  await step.locator('[data-f="do"]').selectOption('craft');
  assert((await docNow()).characters.find(c => c.id === 'q').goals[0].steps[0].thing === 'disguise', 'a make step names a recipe');
  await p.click('.tabs button[data-tab="scenes"]');
  await p.click('[data-add="cheat"]');
  await fill(p.locator('[data-cheat="0"] [data-f="code"]'), 'TAILOR');
  await p.locator('[data-act="effect:0"] [data-f="do"]').selectOption('craft');

  // ---- the blocks
  await scene('start');
  const addBlock = async name => { await p.locator('#insp .addbar button', { hasText: new RegExp('^\\+ ' + name + '$') }).click(); };
  const blk = t => p.locator(`#insp .blk.${t}`);
  await addBlock('Quest');
  await blk('quest').locator('[data-f="act"]').selectOption('meet');
  assert(await blk('quest').locator('[data-f="objective"]').count() === 1, 'a quest block that meets an objective names it');
  await blk('quest').locator('[data-f="objective"]').selectOption('ask');
  await addBlock('Quest');
  await blk('quest').nth(1).locator('[data-f="quest"]').selectOption('ball');
  await addBlock('Travel');
  d = await docNow();
  const startItems = d.scenes[0].items;
  assert(JSON.stringify(startItems.slice(-3)) === '[{"t":"quest","act":"meet","quest":"find","objective":"ask"},{"t":"quest","act":"start","quest":"ball","objective":""},{"t":"travel"}]', 'quest blocks and a travel block are added: ' + JSON.stringify(startItems.slice(-3)));
  assert((await blk('travel').textContent()).includes('The pantry'), 'the travel block lists the places on the map');
  await p.waitForFunction(() => [...document.querySelectorAll('#nodes .node[data-key="s0"] .out.travel')].length === 2);
  assert(await p.locator('#nodes .node[data-key="s0"] .out.travel .port').count() === 0, "the graph shows where the map leads, which is changed on the map, not by dragging");
  // explore the pantry
  await scene('pantry_visit');
  await addBlock('Explore');
  assert((await blk('explore').textContent()).includes('1 hotspot'), 'the explore block counts what can be clicked where the story is');
  await blk('explore').locator('[data-f="place"]').selectOption('pantry');
  assert((await docNow()).scenes[1].items.slice(-1)[0].place === 'pantry', 'an explore block can name its place');
  await p.waitForSelector('#nodes .node[data-key="s1"] .out.explore');
  // the cutscene: its settings, staging blocks and a return
  await scene('bell');
  await p.locator('#cutOn').check();
  let cut = (await docNow()).scenes[3].cutscene;
  assert(cut && cut.once === true && cut.priority === 0 && cut.when.var === 'trust', 'a scene becomes a cutscene, played once, on a condition');
  await p.locator('#cutscene .cond select').first().selectOption('quest.find');
  await p.locator('#cutscene [data-f="state"]').selectOption('== 2');
  await p.locator('#cutOnce').selectOption('0');
  await fill(p.locator('#cutPriority'), '2');
  cut = (await docNow()).scenes[3].cutscene;
  assert(cut.when.var === 'quest.find' && cut.when.val === 2 && cut.once === false && cut.priority === 2, 'its condition, every time, and a priority are set');
  await p.waitForSelector('#nodes .node[data-key="s3"] .tag.cut');
  assert(await p.locator('#nodes .node[data-key="s3"] .out.back').count() === 1 && await p.locator('#nodes .node[data-key="s3"] .out.fall').count() === 0, 'the graph marks the cutscene, which goes back rather than running on');
  await p.waitForFunction(() => problems.some(x => x.scene === 'bell' && x.msg.includes('nothing in the cutscene changes what it tests')));
  assert((await p.locator('#insp > .pmsg').allTextContents()).some(t => t.includes('nothing in the cutscene changes what it tests')), "an 'every' cutscene that changes nothing it tests is pointed out on its panel");
  await p.locator('#cutOnce').selectOption('1');
  await p.evaluate(() => { selItem = -1; });
  for (const name of ['Letterbox', 'Camera', 'Shake', 'Wait', 'Fade', 'Walk', 'Letterbox', 'Fade', 'Return']) await addBlock(name);
  const items = () => p.evaluate(() => doc.scenes[3].items.map(it => it.t).join());
  assert(await items() === 'say,letterbox,camera,shake,wait,fade,walk,letterbox,fade,return', 'staging blocks go in order, ahead of nothing: ' + await items());
  d = await docNow();
  const its = d.scenes[3].items;
  assert(its[1].on === true && its[7].on === false && its[5].to === 'black' && its[8].to === 'in', 'a second letterbox slides out, and a second fade fades back in');
  // fill them in
  const camera = blk('camera');
  const box = await camera.locator('.campick').boundingBox();
  await p.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.75);
  await fill(blk('camera').locator('[data-f="zoom"]'), '2');
  await fill(blk('camera').locator('[data-f="secs"]'), '1.5');
  await fill(blk('shake').locator('[data-f="secs"]'), '0.8');
  await fill(blk('shake').locator('[data-f="strength"]'), '9');
  await fill(blk('wait').locator('[data-f="secs"]'), '1.25');
  await blk('fade').first().locator('[data-f="to"]').selectOption('white');
  await fill(blk('fade').first().locator('[data-f="secs"]'), '2');
  await blk('walk').locator('[data-f="who"]').selectOption('q');
  await blk('walk').locator('[data-f="slot"]').selectOption('right');
  await fill(blk('walk').locator('[data-f="secs"]'), '1');
  await fill(blk('camera').locator('[data-f="zoom"]'), '50');
  d = await docNow();
  const [, lb, cam, sh, wt, fd, wk] = d.scenes[3].items;
  assert(Math.abs(cam.x - 0.25) < 0.02 && Math.abs(cam.y - 0.75) < 0.02 && cam.zoom === 20 && cam.secs === 1.5, 'clicking the picture aims the camera, and the zoom is kept within 1 to 20: ' + JSON.stringify(cam));
  assert(sh.secs === 0.8 && sh.strength === 9 && wt.secs === 1.25 && fd.to === 'white' && fd.secs === 2 && wk.who === 'q' && wk.slot === 'right' && wk.secs === 1 && lb.on, 'shake, wait, fade and walk are filled in');
  await fill(blk('camera').locator('[data-f="zoom"]'), '2');
  await shot(p.locator('#insp'), 'cutscene_inspector.png');
  // a return in a scene that is not a cutscene says when it does anything
  await scene('study_visit');
  await addBlock('Return');
  assert((await blk('return').textContent()).includes('otherwise does nothing'), 'a return outside a cutscene says it acts only after a choice inside one');
  await away(); await p.keyboard.press('Delete');
  assert(!(await docNow()).scenes[2].items.some(it => it.t === 'return'), 'the block is deleted');
  await undo();
  assert((await docNow()).scenes[2].items.some(it => it.t === 'return'), 'undo brings it back');
  await undo();
  assert(!(await docNow()).scenes[2].items.some(it => it.t === 'return'), 'and undo again takes it away');

  // ---- saved as text, read back, played
  let text = await save();
  const want = [
    /^player p$/m,
    /^quest find \| Find the brass key \| when clock >= 540 \| fail trust < 0 \| by 18:00$/m,
    /^about find \| Quince lost it somewhere below stairs\.$/m,
    /^objective find ask \| Ask Quince where it was$/m,
    /^objective find get_key \| Find the key in the pantry \| done p\.key >= 1 \| after$/m,
    /^objective find dress \| Sew a disguise \| done crafted\.disguise >= 1 \| optional$/m,
    /^on quest find done \| add trust 1 \| note Quince will be pleased with the brass key\.$/m,
    /^on quest find fail \| grant key 1$/m,
    /^quest ball \| Go to the ball \| hidden$/m,
    /^recipe disguise \| A disguise \| needs cloth 2, thread 1 \| tools needle \| makes disguise 1 \| at study \| takes 30 \| known quest\.find == 2 \| then add trust 1$/m,
    /^step q goal \| craft disguise$/m,
    /^cheat TAILOR \| .*craft disguise/m,
    /^quest meet find ask$/m, /^quest start ball$/m, /^travel$/m, /^explore pantry$/m,
    /^\*bell\n(?:# @pos .*\n)?cutscene quest\.find == 2 \| priority 2\n/m,
    /^letterbox on$/m, /^camera 0\.25 0\.75 2 \| 1\.5$/m, /^shake 0\.8 \| 9$/m, /^wait 1\.25$/m, /^fade white \| 2$/m, /^walk q right \| 1$/m, /^letterbox off$/m, /^fade in \| 1$/m, /^return$/m,
  ];
  want.forEach(re => assert(re.test(text), 'saved as ' + re));
  const before = await docNow();
  await p.reload({ waitUntil: 'commit' }); await p.waitForSelector('.node');
  const after = await docNow();
  assert(JSON.stringify(after.quests) === JSON.stringify(before.quests) && JSON.stringify(after.recipes) === JSON.stringify(before.recipes) && after.player === 'p', 'the player, quests and recipes come back as they were saved');
  assert(JSON.stringify(after.scenes) === JSON.stringify(before.scenes), 'and so do the blocks and the cutscene: ' + JSON.stringify(after.scenes.map(s => s.items.length)));
  const errors = (await problemsNow()).filter(x => x.level === 'error').map(x => x.msg);
  assert(errors.length === 0, 'the story has no errors: ' + JSON.stringify(errors));
  const ran = play();
  assert(ran.some(l => l.includes('Done')), 'the game plays it through to the end: ' + ran.slice(-4).join(' / '));

  // ---- problems: shown where they are, and the problem leads there
  await p.click('.tabs button[data-tab="quests"]');
  await p.evaluate(() => change(() => { doc.quests[0].objectives[1].done.var = 'p.nothing'; }));
  await opened(quest(0));
  await p.waitForSelector('[data-quest="0"].error');
  assert((await quest(0).locator('.pmsg').allTextContents()).some(t => t.includes("nothing")), 'a bad condition in an objective is shown on its quest');
  await p.click('.tabs button[data-tab="cast"]');
  await p.click('#probBtn');
  await p.locator('#probs .prow', { hasText: "quest 'find'" }).first().click();
  await p.waitForSelector('[data-quest="0"].flash');
  assert(await p.evaluate(() => tab === 'quests'), 'clicking the problem opens the quest it is about');
  await away(); await undo();
  await p.evaluate(() => change(() => { doc.recipes[0].minutes = -5; doc.recipes[0].inputs[0].n = 0; }));
  await p.waitForSelector('[data-recipe="0"].error');
  assert((await recipe(0).locator('.pmsg').allTextContents()).some(t => t.includes('at least 1')), 'a recipe that needs none of something is pointed out on it');
  await undo();
  // with no player, recipes are an error, said by the player choice and over the recipes
  await p.evaluate(() => change(() => { doc.player = ''; }));
  await p.waitForFunction(() => problems.some(x => x.msg.startsWith('the story has recipes but no player')));
  await p.click('.tabs button[data-tab="quests"]');
  assert((await p.locator('#leftBody > .pmsg').allTextContents()).some(t => t.includes('no player character')), 'recipes with no player are pointed out over the recipes');
  await p.click('.tabs button[data-tab="scenes"]');
  assert((await p.locator('#leftBody .card').first().locator('.pmsg').allTextContents()).some(t => t.includes('no player character')), 'and by the choice of player');
  await undo();
  // an id that is taken is refused
  await p.click('.tabs button[data-tab="quests"]');
  await opened(quest(1));
  await fill(quest(1).locator('[data-f="id"]').first(), 'find');
  assert((await docNow()).quests[1].id === 'ball', "a quest cannot take another's id");
  // a quest a scene acts on cannot be removed
  await quest(1).locator('button[title="Remove this quest"]').click();
  assert((await docNow()).quests.length === 2, 'a quest a scene uses is not removed');

  // ---- Find looks in quests, objectives and recipes
  await p.keyboard.press('Control+f');
  await p.fill('#findQ', 'brass key');
  const hits = await p.locator('#find .hit').allTextContents();
  assert(hits.some(t => t.startsWith('Quest: Find the brass key')) && hits.some(t => t.includes("quest 'find', note")), 'Find finds quest titles and notes: ' + JSON.stringify(hits));
  await p.fill('#findQ', 'disguise');
  const hits2 = await p.locator('#find .hit').allTextContents();
  assert(hits2.some(t => t.startsWith('Recipe: A disguise')) && hits2.some(t => t.startsWith("quest 'find', objective: Sew a disguise")), 'Find finds recipes and objectives: ' + JSON.stringify(hits2));
  await p.click('.tabs button[data-tab="cast"]');
  await p.locator('#find .hit', { hasText: 'Recipe:' }).click();
  await p.waitForSelector('[data-recipe="0"].flash');
  assert(await p.evaluate(() => tab === 'quests') && await recipe(0).locator('[data-f="label"]').count() === 1, 'a hit in a recipe opens it');
  await p.fill('#findQ', 'Sew a disguise'); await p.fill('#findTo', 'Make a disguise');
  await p.click('#replaceAll');
  assert((await docNow()).quests[0].objectives[2].text === 'Make a disguise', 'Replace changes an objective');
  await p.keyboard.press('Escape');

  // ---- renames keep what names them
  await p.evaluate(() => change(() => { doc.scenes[0].items.push({ t: 'if', var: 'quest.find.get_key', op: '==', val: 1, target: 'bell' }, { t: 'if', var: 'seen.bell', op: '>=', val: 1, target: 'bell' }); }));
  await p.click('.tabs button[data-tab="quests"]');
  await opened(quest(0));
  await fill(quest(0).locator('[data-f="id"]').first(), 'hunt');
  d = await docNow();
  assert(d.scenes[0].items.some(it => it.t === 'quest' && it.act === 'meet' && it.quest === 'hunt') && d.quests[1].when === null && d.recipes[0].known.var === 'quest.hunt' && d.scenes[3].cutscene.when.var === 'quest.hunt' && d.scenes[0].items.some(it => it.t === 'if' && it.var === 'quest.hunt.get_key'), 'renaming a quest changes the blocks and conditions that name it');
  await fill(obj(0, 1).locator('[data-f="id"]'), 'key');
  d = await docNow();
  assert(d.scenes[0].items.some(it => it.t === 'if' && it.var === 'quest.hunt.key'), 'renaming an objective changes the conditions on it');
  await fill(recipe(0).locator('[data-f="id"]').first(), 'costume');
  d = await docNow();
  assert(d.quests[0].objectives[2].done.var === 'crafted.costume' && d.characters.find(c => c.id === 'q').goals[0].steps[0].thing === 'costume' && d.cheats[0].effects[0].thing === 'costume', 'renaming a recipe changes what makes it and asks how many were made');
  // a thing that shares a recipe's old id is renamed apart from it
  await p.evaluate(() => change(() => { renameEverywhere('thing', 'cloth', 'linen'); doc.things.find(t => t.id === 'cloth').id = 'linen'; renameEverywhere('thing', 'disguise', 'mask'); doc.things.find(t => t.id === 'disguise').id = 'mask'; }));
  d = await docNow();
  assert(d.recipes[0].inputs[0].thing === 'linen' && d.recipes[0].outputs[0].thing === 'mask' && d.cheats[0].effects[0].thing === 'costume', 'renaming a thing changes the recipes that use it, not a make action of the same name');
  await p.evaluate(() => change(() => { renameEverywhere('char', 'p', 'perry'); doc.characters.find(c => c.id === 'p').id = 'perry'; renameEverywhere('char', 'q', 'quince'); doc.characters.find(c => c.id === 'q').id = 'quince'; }));
  d = await docNow();
  assert(d.player === 'perry' && d.quests[0].objectives[1].done.var === 'perry.key' && d.scenes[3].items.find(it => it.t === 'walk').who === 'quince', 'renaming a character changes the player, the conditions on what they have, and who walks');
  await p.evaluate(() => { const s = doc.scenes[3]; change(() => { renameEverywhere('scene', 'bell', 'bells'); s.label = 'bells'; }); });
  d = await docNow();
  assert(d.scenes[0].items.some(it => it.t === 'if' && it.var === 'seen.bells'), "renaming a cutscene's scene changes the conditions on how often it played");
  assert(await p.evaluate(() => usesOfChar('perry').length > 0 && usesOfThing('linen').length > 0 && usesOfVar('trust').length > 0), 'the player, what recipes need, and what quests change count as used');
  assert(await p.evaluate(() => missingFrom([{ t: 'quest', act: 'start', quest: 'nope', objective: '' }, { t: 'if', var: 'crafted.costume', op: '>=', val: 1, target: 'start' }]).join(' ') === "quest 'nope'"), 'a pasted block on a quest the story lacks names it as missing, and a condition on what was made is no missing thing');
  text = await save();
  assert(/^objective hunt key \| Find the key in the pantry \| done perry\.key >= 1 \| after$/m.test(text) && /^recipe costume \| A disguise \| needs linen 2/m.test(text), 'the renames are saved');


  // ---- a hotspot's make action names a recipe: renaming the recipe reaches it, renaming a thing of the same name does not
  const craftOf = thing => ({ do: 'craft', place: '', who: '', thing, var: '', n: 0, text: '', on: false });
  await p.evaluate(c => change(() => {
    doc.things.push({ id: 'costume', kind: 'item', label: 'A costume', initial: 0, hidden: false, note: '' });
    doc.spots[0].uses.push({ thing: '', when: null, say: 'You sew.', effects: [c], goto: '', consume: false });
  }), craftOf('costume'));
  await p.evaluate(() => change(() => { renameEverywhere('thing', 'costume', 'gown'); doc.things.find(t => t.id === 'costume').id = 'gown'; }));
  d = await docNow();
  assert(d.spots[0].uses[0].effects[0].thing === 'costume', "renaming a thing leaves a hotspot's make action of the same name alone");
  await p.click('.tabs button[data-tab="quests"]');
  await opened(recipe(0));
  await fill(recipe(0).locator('[data-f="id"]').first(), 'outfit');
  d = await docNow();
  assert(d.recipes[0].id === 'outfit' && d.spots[0].uses[0].effects[0].thing === 'outfit', "renaming a recipe changes a hotspot use's make action");

  // ---- a quest or recipe that only the map, a hotspot, a talk or an interruption uses is still used
  await p.evaluate(c => change(() => {
    const quest = (id, objectives) => ({ id, title: id, about: '', hidden: false, when: null, fail: null, by: null, objectives, done: [], on_done: [], on_fail: [] });
    const recipe = id => ({ id, label: id, inputs: [], tools: [], outputs: [{ thing: 'thread', n: 1 }], effects: [], place: '', minutes: 0, known: null });
    doc.quests.push(quest('extra', [{ id: 'one', text: 'One', done: null, after: false, optional: false }]), quest('lone', []));
    doc.recipes.push(recipe('soup'), recipe('stew'));
    doc.map.places[0].show = { var: 'quest.extra', op: '==', val: 1 };
    doc.talks.push({ who: 'c', place: 'pantry', scene: 'pantry_visit', when: { var: 'quest.extra.one', op: '==', val: 1 } });
    doc.characters.find(x => x.id === 'c').interrupts.push({ when: { var: 'quest.lone', op: '==', val: 1 }, place: 'pantry', note: '' });
    doc.spots[0].show = { var: 'crafted.soup', op: '>=', val: 1 };
    doc.spots[0].uses[0].effects.push(c);
  }), craftOf('stew'));
  assert(await p.evaluate(() => usesOfQuest('extra').length === 2 && usesOfQuest('lone').length === 1 && usesOfRecipe('soup').length === 1 && usesOfRecipe('stew').some(u => u.startsWith("hotspot 'pantry door'"))), 'conditions of the map, a hotspot, a talk and an interruption, and a hotspot make action, count as uses');
  await opened(quest(2));
  await quest(2).locator('button[title="Remove this quest"]').click();
  assert((await docNow()).quests.some(q => q.id === 'extra') && (await p.textContent('#toast')).includes('still used'), 'a quest asked after only by the map and a talk cannot be removed');
  for (const [k, id] of [[1, 'soup'], [2, 'stew']]) {
    await opened(recipe(k));
    await recipe(k).locator('button[title="Remove this recipe"]').click();
    assert((await docNow()).recipes.some(r => r.id === id) && (await p.textContent('#toast')).includes('still used'), `recipe '${id}', used only by a hotspot, cannot be removed`);
  }

  // ---- a Meet block needs an objective: a quest with none cannot be met
  await p.click('.tabs button[data-tab="scenes"]');
  await scene('start');
  const questBlocks = async () => (await docNow()).scenes[0].items.filter(it => it.t === 'quest');
  const meetK = (await questBlocks()).findIndex(it => it.act === 'meet');
  await blk('quest').nth(meetK).locator('[data-f="quest"]').selectOption('lone');
  let qb = (await questBlocks())[meetK];
  assert(qb.quest === 'lone' && qb.act === 'start' && qb.objective === '', `a Meet block switched to a quest with no objectives takes it up instead (${JSON.stringify(qb)})`);
  assert((await blk('quest').nth(meetK).locator('[data-f="act"] option[value="meet"]').textContent()).includes('no objectives'), 'the block says the quest has no objectives to meet');
  await blk('quest').nth(meetK).locator('[data-f="act"]').selectOption('meet');
  qb = (await questBlocks())[meetK];
  assert(qb.act === 'start' && qb.objective === '' && (await p.textContent('#toast')).includes('no objectives') && await blk('quest').nth(meetK).locator('[data-f="act"]').inputValue() === 'start', 'and it cannot be made to meet one');
  await p.evaluate(k => { const it = doc.scenes[0].items.filter(x => x.t === 'quest')[k]; change(() => { it.act = 'meet'; it.objective = ''; }); }, meetK);
  assert(await p.locator('#insp [data-warn="objective"]').count() === 1, 'a Meet block with no objective (from an older draft) says it cannot be saved');
  await away(); await undo();
  text = await save();
  assert(/^quest start lone$/m.test(text) && /^use pantry door \| +\| say You sew\. \| craft outfit \| craft stew$/m.test(text), 'the story saves, with the hotspot make actions: ' + text.split('\n').filter(l => /^(use|quest) /.test(l)).join(' / '));

  // ---- ⧉ duplicates a recipe: a copy just after it, under an id not yet taken
  await p.click('.tabs button[data-tab="quests"]');
  await p.click('[data-add="recipe"]');
  const fresh = (await docNow()).recipes.findIndex(r => r.id === 'recipe');
  await recipe(fresh).locator('[data-dup="recipe"]').click();
  d = await docNow();
  assert(d.recipes[fresh + 1].id === 'recipe_2' && JSON.stringify(d.recipes[fresh + 1].inputs) === JSON.stringify(d.recipes[fresh].inputs) && d.recipes[fresh + 1].inputs.length > 0, `duplicating a recipe gives recipe_2 with the same inputs (${JSON.stringify(d.recipes[fresh + 1].inputs)})`);
  assert(await recipe(fresh + 1).locator('[data-f="id"]').count() === 1, 'and its card opens');
  await away(); await undo(); await undo();
  assert(!(await docNow()).recipes.some(r => r.id === 'recipe' || r.id === 'recipe_2'), 'both are undone');

  // ---- Play with…: how quests stand, places been to, things made, hotspots taken, where to start
  // (the game is not started: what the page asks for is caught on its way)
  let asked = null;
  await p.route('**/api/play', route => { asked = JSON.parse(route.request().postData()); route.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' }); });
  await p.evaluate(() => change(() => {
    doc.spots.push({ place: 'pantry', id: 'jar', label: 'A jar', x: 0.1, y: 0.1, w: 0.1, h: 0.1, show: null, look: 'A jar.', take: { thing: 'key', n: 1 }, go: '', uses: [] });
    doc.spots[0].uses.push({ thing: '', when: null, say: 'It opens.', effects: [{ do: 'event', var: 'unlocked', on: true }], goto: '', consume: false });
  }));
  await save();
  const quests = (await docNow()).quests, withObjective = quests.find(q => q.objectives.length), made = (await docNow()).recipes[0].id;
  assert(await p.evaluate(() => eventNames().includes('unlocked')), 'an event only a hotspot use starts is one the editor knows');
  await p.click('.tabs button[data-tab="scenes"]');
  await scene('start');
  await p.click('#playWithBtn');
  assert(await p.locator('#playWith [data-event="unlocked"]').count() === 1, 'and it can be set on to start with');
  await p.locator(`#playWith select[data-quest="${withObjective.id}"]`).selectOption('2');
  await p.locator(`#playWith [data-objective="${withObjective.id}.${withObjective.objectives[0].id}"]`).check();
  await p.locator('#playWith [data-visited="pantry"]').check();
  await p.locator(`#playWith [data-crafted="${made}"]`).fill('3');
  await p.locator('#playWith [data-spot="pantry.jar"]').check();
  await p.locator('#playPlace').selectOption('pantry');
  await shot(p.locator('#playWith'), 'play_with_adventure.png');
  const probs = (await problemsNow()).filter(x => x.level === 'error');
  await p.click('#playGo');
  await p.waitForFunction(() => document.querySelector('#toast').textContent.startsWith('Starting'));
  const set = (asked || {}).set || {};
  assert(probs.length === 0 && set[`quest.${withObjective.id}`] === 2 && set[`quest.${withObjective.id}.${withObjective.objectives[0].id}`] === 1 && set['visited.pantry'] === 1 && set[`crafted.${made}`] === 3 && set['spot.pantry.jar'] === 1 && asked.place === 'pantry',
    'Play with… asks for the quest done, its objective met, a place visited, a recipe made 3 times, a hotspot taken, and a place to start in: ' + JSON.stringify(asked));
  // what is remembered is dropped when the story no longer has it
  assert(await p.evaluate(() => { const v = playVals({ quests: { nosuch: 2 }, visited: ['moon'], spots: ['pantry.door'], place: 'moon' }); const s = presetOf(v); return !Object.keys(s.set).length && !s.place; }), 'quests, places and hotspots the story lacks are left out');
  await p.keyboard.press('Escape');
  // ▶ Play here, beside a place's hotspots and on a map place
  asked = null;
  await p.click('#spotsBtn');
  await p.locator('#spotPlace').selectOption('pantry');
  await p.locator('#spotSide [data-play-here="pantry"]').click();
  await p.waitForFunction(() => document.querySelector('#toast').textContent.startsWith('Starting'));
  assert(asked && asked.place === 'pantry' && asked.label === (await p.evaluate(() => exploreSceneOf('pantry') || doc.map.places.find(x => x.place === 'pantry').scene)), 'Play here, beside the hotspots, starts in that place: ' + JSON.stringify(asked));
  await p.click('#mapBtn');
  await p.locator('#mapFrame .mpin').first().click();
  const pin = await p.evaluate(() => doc.map.places[mapEd.sel.i].place);
  asked = null;
  await p.locator(`#mapPlaceCard [data-play-here="${pin}"]`).click();
  await p.waitForFunction(() => document.querySelector('#toast').textContent.startsWith('Starting'));
  assert(asked && asked.place === pin, 'and so does the one on a map place: ' + JSON.stringify(asked));
  await p.unroute('**/api/play');
  await p.evaluate(() => leaveViews());

  // ---- Find covers what things, people and the story are called; ids are found but not replaced
  await p.keyboard.press('Control+f');
  await p.fill('#findQ', 'brass key');
  const hitText = await p.$$eval('#find .hit', hs => hs.map(h => h.textContent));
  assert(hitText.some(t => t.startsWith('Item: Brass key')) && hitText.some(t => t.startsWith('Story title: The Brass Key')), 'Find "brass key" lists the thing\'s label and the story\'s title: ' + hitText.join(' / '));
  await p.locator('#find .hit', { hasText: 'Item: Brass key' }).click();
  assert(await p.evaluate(() => tab === 'props') && await p.locator('#leftBody [data-thing="key"] input.flash').count() === 1, 'going to it opens the Properties tab and flashes the field');
  await p.fill('#findTo', 'silver key');
  await p.click('#replaceOne');
  assert((await docNow()).things.find(t => t.id === 'key').label === 'silver key', 'Replace changes the label: ' + (await docNow()).things.find(t => t.id === 'key').label);
  await p.fill('#findQ', 'thread');
  await p.fill('#findTo', 'yarn');
  assert((await p.$$eval('#find .hit', hs => hs.map(h => h.textContent))).some(t => t.includes('(not replaced): thread')), 'an id is found, marked as not replaced');
  await p.click('#replaceAll');
  d = await docNow();
  assert(d.things.some(t => t.id === 'thread' && t.label === 'yarn'), 'Replace all changes the label and leaves the id: ' + JSON.stringify(d.things.find(t => t.id === 'thread')));
  await away(); await undo(); await undo();
  assert((await docNow()).things.find(t => t.id === 'key').label === 'Brass key', 'and both are undone');
  await p.keyboard.press('Escape');

  console.log('page errors:', JSON.stringify(errs));
  if (errs.length) process.exitCode = 1;
  await b.close();
})().catch(e => { console.log('CRASH', e.message); process.exitCode = 1; }).finally(async () => { if (browser) await browser.close().catch(() => {}); procs.forEach(c => c.kill()); fs.rmSync(tmp, { recursive: true, force: true }); });
