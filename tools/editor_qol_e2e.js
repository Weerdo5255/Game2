// End-to-end test of the editor's conveniences, in a real browser: editing
// blocks from the keyboard, the jump palette and back/forward, "Comes from",
// Find's options, copy and paste (also between stories), Play from here with
// chosen values, the AI dialog's Stop button and kept tries, leaving the
// full-screen views, stepping through the problems (F8), the help panel,
// and the editor remembering where you were.
//
//   cargo build && node tools/editor_qol_e2e.js [screenshot-dir]
//
// Needs Node with Playwright and Chromium. Everything happens in a temporary
// folder; the repository's stories are not touched. The game is never
// launched and no language model is asked: the page's requests for those are
// answered by the test.
const { chromium } = require('playwright');
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'story-qol-'));
const out = process.argv[2] || null;
const exe = path.join(root, 'target', 'debug', process.platform === 'win32' ? 'below-stairs.exe' : 'below-stairs');
const assert = (c, m) => { if (!c) { console.log('FAIL: ' + m); process.exitCode = 1; } else console.log('ok: ' + m); };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const PORT = 7951, URL = `http://127.0.0.1:${PORT}/`;
let server = null, browser = null;

(async () => {
  const story = path.join(tmp, 'story.txt');
  fs.copyFileSync(path.join(root, 'assets', 'story.txt'), story);
  server = spawn(exe, ['--editor', '--story', story, '--stories', path.join(tmp, 'stories'), '--port', String(PORT), '--no-browser', '--procedural'], { stdio: 'ignore' });
  await sleep(800);
  const b = browser = await chromium.launch();
  const ctx = await b.newContext({ viewport: { width: 1600, height: 950 }, permissions: ['clipboard-read', 'clipboard-write'] });
  const p = await ctx.newPage();
  p.setDefaultTimeout(8000);
  const errs = [];
  p.on('pageerror', e => errs.push('pageerror: ' + e.message));
  p.on('console', m => { if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) errs.push('console: ' + m.text()); });
  p.on('dialog', d => d.accept());
  await p.goto(URL);
  await p.waitForSelector('.node');
  const go = l => p.evaluate(l => select(sceneIndex(l), -1, true), l);
  const here = () => p.evaluate(() => sel >= 0 ? doc.scenes[sel].label : null);
  const items = l => p.evaluate(l => doc.scenes[sceneIndex(l)].items, l);
  const unfocus = () => p.evaluate(() => document.activeElement.blur());
  const toastText = () => p.textContent('#toast');

  // ---- "Comes from"
  await go('soup_yes');
  const comes = await p.$$eval('#insp .comes .chip.link', cs => cs.map(c => c.textContent));
  assert(comes.length === 1 && comes[0].startsWith('ch1 · choice') && comes[0].includes('chilled soup'), 'a scene lists the choice that leads into it: ' + comes[0]);
  await p.click('#insp .comes .chip.link');
  assert(await here() === 'ch1' && await p.evaluate(() => doc.scenes[sel].items[selItem].t === 'choice'), 'clicking it selects that scene and its choice block');
  await go('start');
  assert((await p.textContent('#insp .comes')).includes('the story starts here'), 'the start scene says the story starts there');
  await go('soup_yes');   // (it ends in a jump, so nothing continues into a scene added after it)
  await p.evaluate(() => { addScene(null, null); });
  assert((await p.textContent('#insp .comes')).includes('Nothing leads here'), 'a scene nothing leads to says so');
  await p.evaluate(() => undo());
  const hall = await p.evaluate(() => { const i = doc.scenes.findIndex((s, k) => exits(k).some(e => e.kind === 'fall' && e.target)); return { from: doc.scenes[i].label, to: doc.scenes[i + 1].label }; });
  await go(hall.to);
  assert((await p.$$eval('#insp .comes .chip.link', cs => cs.map(c => c.textContent))).includes(`${hall.from} · continues`), 'a scene the one before simply continues into lists that too');

  // ---- back and forward
  await go('soup_yes'); await go('soup_no'); await go('swan_yes');
  await unfocus();
  await p.keyboard.press('Alt+ArrowLeft');
  assert(await here() === 'soup_no', 'Alt+Left goes back to the scene visited before');
  await p.keyboard.press('Alt+ArrowLeft');
  assert(await here() === 'soup_yes', 'and again');
  await p.keyboard.press('Alt+ArrowRight');
  assert(await here() === 'soup_no', 'Alt+Right goes forward');
  await p.click('#fwdBtn');
  assert(await here() === 'swan_yes' && await p.isDisabled('#fwdBtn') && await p.isEnabled('#backBtn'), 'the arrows in the bar do the same, and show when there is nowhere further to go');

  // ---- the jump palette
  await unfocus();
  await p.keyboard.press('Control+p');
  await p.waitForSelector('#jump.show #jumpQ:focus');
  await p.keyboard.type('duelswan');
  assert(await p.textContent('#jump .row.on b') === 'duel_swan', 'Ctrl+P finds a scene by letters of its name, in order');
  await p.keyboard.press('Enter');
  assert(await here() === 'duel_swan' && await p.evaluate(() => curChapter.startsWith('Four')) && !(await p.isVisible('#jump')), 'Enter goes there, opening its chapter');
  await p.keyboard.press('Control+k');
  await p.fill('#jumpQ', 'Bishop was perfectly');
  assert(await p.textContent('#jump .row.on b') === 'soup_no', "Ctrl+K too, and a scene's first line finds it");
  await p.fill('#jumpQ', 'Gala');
  assert(await p.$$eval('#jump .row', rs => rs.some(r => r.querySelector('.tag') && r.querySelector('.tag').textContent === 'chapter')), 'chapters are offered too');
  await p.keyboard.press('Escape');
  assert(!(await p.isVisible('#jump')) && await here() === 'duel_swan', 'Esc closes it without going anywhere');

  // ---- blocks from the keyboard
  await go('soup_yes');
  const before = await items('soup_yes');   // add, show, p line, n line, goto
  await p.click('#insp .blk[data-i="2"] .kind');
  await unfocus();
  await p.keyboard.press('ArrowDown');
  assert(await p.evaluate(() => selItem) === 3 && await p.isVisible('#insp .blk.on[data-i="3"]'), 'Down selects the next block');
  await p.keyboard.press('ArrowUp');
  assert(await p.evaluate(() => selItem) === 2, 'Up the one before');
  await p.keyboard.press('Alt+ArrowDown');
  let now = await items('soup_yes');
  assert(now[3].who === 'p' && now[2].who === 'n' && await p.evaluate(() => selItem) === 3, 'Alt+Down moves the block down, keeping it selected');
  await p.keyboard.press('Alt+ArrowUp');
  assert(JSON.stringify(await items('soup_yes')) === JSON.stringify(before), 'Alt+Up moves it back');
  await p.keyboard.press('Control+d');
  now = await items('soup_yes');
  assert(now.length === before.length + 1 && JSON.stringify(now[3]) === JSON.stringify(now[2]) && await p.evaluate(() => selItem) === 3, 'Ctrl+D duplicates it');
  await p.keyboard.press('Delete');
  assert(JSON.stringify(await items('soup_yes')) === JSON.stringify(before), 'Delete removes it');
  await p.click('#insp .blk[data-i="3"] textarea');
  await p.keyboard.press('ArrowUp'); await p.keyboard.press('Delete'); await p.keyboard.press('Control+d');
  now = await items('soup_yes');
  assert(now.length === before.length && now[3].t === 'say' && await p.evaluate(() => selItem) === 3, 'none of it acts while typing in a field');
  await p.keyboard.press('End');
  await p.keyboard.press('Control+Enter');
  now = await items('soup_yes');
  assert(now.length === before.length + 1 && now[4].t === 'say' && now[4].who === 'p' && now[4].text === '', 'Ctrl+Enter in a line starts the next one, spoken by the other side of the exchange');
  assert(await p.evaluate(() => document.activeElement === $('#insp .blk[data-i="4"] textarea')), 'with the cursor in it');
  await p.keyboard.type('Quite so.');
  assert((await items('soup_yes'))[4].text === 'Quite so.', 'ready to type');
  await p.evaluate(() => { undo(); undo(); });
  await go('soup_cube'); await unfocus();
  await p.keyboard.press('Delete');
  assert(await p.evaluate(() => sceneIndex('soup_cube')) < 0, 'Delete with no block selected removes the scene (after asking)');
  await p.evaluate(() => undo());
  assert(await p.evaluate(() => sceneIndex('soup_cube')) >= 0, 'and undo brings it back');

  // ---- Find
  await p.keyboard.press('Control+f');
  await p.fill('#findQ', 'Bishop');
  assert((await p.textContent('#findCount')).startsWith('2 matches'), 'Find counts the matches');
  await p.keyboard.press('Enter');
  const first = await p.evaluate(() => [doc.scenes[sel].label, selItem]);
  assert(first[0] === 'ch1' && await p.textContent('#findPos') === '1 of 2' && await p.$('#insp .blk.flash'), 'Enter selects the first match and makes its block flash');
  assert(await p.evaluate(() => document.activeElement.id) === 'findQ', 'the cursor stays in the search');
  await p.keyboard.press('Enter');
  assert(await here() === 'soup_no' && await p.textContent('#findPos') === '2 of 2', 'Enter again steps to the next');
  await p.keyboard.press('Enter');
  assert(await here() === 'ch1', 'and round to the first');
  await p.keyboard.press('Shift+Enter');
  assert(await here() === 'soup_no', 'Shift+Enter steps back');
  await p.fill('#findTo', 'Prelate');
  await p.click('#replaceOne');
  const texts = await p.evaluate(() => textFields().map(f => f.obj[f.key]).join('\n'));
  assert((texts.match(/Bishop/g) || []).length === 1 && texts.includes('The Prelate was perfectly'), 'Replace changes only the match shown');
  assert(await here() === 'ch1' && await p.textContent('#findPos') === '1 of 1', 'and moves on to the next');
  await p.evaluate(() => undo());
  await p.fill('#findQ', 'he');
  const loose = await p.evaluate(() => findMatches().length);
  await p.check('#findWord');
  const whole = await p.evaluate(() => findMatches().length);
  assert(whole > 0 && whole < loose / 4 && await p.evaluate(() => findMatches().every(m => !/\w/.test((m.f.obj[m.f.key][m.at - 1] || ' ') + (m.f.obj[m.f.key][m.at + m.len] || ' ')))), `Whole word finds "he" alone, not inside other words (${whole} of ${loose})`);
  await p.uncheck('#findWord');
  await p.check('#findRegex');
  await p.fill('#findQ', '(');
  assert((await p.textContent('#findBad')).startsWith('Not a pattern') && await p.isDisabled('#replaceAll'), 'a broken regular expression is said to be one');
  await p.fill('#findQ', 'x*');
  assert((await p.textContent('#findBad')).includes('empty'), 'and so is one that would match empty text');
  await p.fill('#findQ', '\\b');
  await p.fill('#findQ', '\\bhe');
  const edges = await p.evaluate(() => findMatches().map(m => m.len));
  assert(edges.length > 0 && edges.every(n => n === 2), 'a pattern with zero-width parts (\\b) neither hangs the editor nor counts empty matches');
  await p.fill('#findQ', '(?=a)');
  assert(await p.evaluate(() => findMatches().length) === 0, 'and one that only ever matches nothing finds nothing');
  await p.uncheck('#findRegex');
  await p.evaluate(() => change(() => doc.scenes[sceneIndex('start')].items.push({ t: 'say', who: 'n', text: 'Ask Mr. Hobb, sir!' })));
  await p.check('#findWord');
  for (const q of ['Mr.', 'sir!']) {
    await p.fill('#findQ', q);
    assert(await p.evaluate(() => findMatches().length) === 1, `Whole word finds "${q}", which ends in punctuation`);
  }
  await p.fill('#findQ', 'Mr');
  assert(await p.evaluate(() => findMatches().length) >= 1, 'and "Mr" before its full stop');
  await p.uncheck('#findWord');
  await p.evaluate(() => undo());
  await p.check('#findRegex');
  await go('soup_no');
  await p.selectOption('#findScope', 'scene');
  await p.fill('#findQ', 'Bishop (of the )?(\\w+)');
  assert(await p.evaluate(() => findMatches().length) === 1 && await p.evaluate(() => findMatches()[0].f.si === sel), 'This scene looks only in the selected scene');
  await p.selectOption('#findScope', 'chapter');
  assert(await p.evaluate(() => findMatches().length) === 2, 'This chapter looks in the chapter');
  // "This scene": choosing another scene moves the search there, and Replace starts over
  await p.selectOption('#findScope', 'scene');
  await p.keyboard.press('Enter');
  await go('start');
  assert(await p.evaluate(() => finder.idx) === -1 && await p.evaluate(() => findMatches().every(m => m.f.si === sel)), 'with "This scene", selecting another scene shows its matches and forgets the old place');
  await go('soup_no');
  await p.selectOption('#findScope', 'chapter');
  await p.fill('#findTo', '$2 Bishop');
  await p.click('#replaceAll');
  const swapped = await p.evaluate(() => textFields().map(f => f.obj[f.key]).join('\n'));
  assert(swapped.includes('the Ring Bishop in a ventilation duct') && swapped.includes('The was Bishop perfectly'), 'a regular expression replacement fills in $1, $2…');
  await p.evaluate(() => undo());
  await p.selectOption('#findScope', 'story');
  await p.uncheck('#findRegex');
  if (out) await p.screenshot({ path: path.join(out, 'qol_find.png') });
  await p.keyboard.press('Escape');

  // ---- Play from here, with chosen values (the game is not started: the request is answered here)
  const plays = [];
  await p.route('**/api/play', route => { plays.push(JSON.parse(route.request().postData())); route.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' }); });
  await go('soup_yes');
  await p.evaluate(() => change(() => {
    doc.clock = { start: 7 * 60, per_line: 1 };
    doc.things.push({ id: 'coin', kind: 'item', label: 'Coins', initial: 0, hidden: false, note: '' });
    doc.scenes[sceneIndex('start')].items.push({ t: 'event', name: 'alarm', on: true });
  }));
  await p.click('#playWithBtn');
  await p.waitForSelector('#playWith.show');
  assert(await p.getAttribute('#playWith input[data-var="heat"]', 'placeholder') === '0', "each property shows the story's own starting value");
  await p.fill('#playWith input[data-var="heat"]', '3');
  await p.fill('#playTime', '21:30'); await p.dispatchEvent('#playTime', 'change');
  await p.check('#playWith input[data-event="alarm"]');
  await p.click('#playAddHas');
  await p.fill('#playWith .hasrow input[type=number]', '4'); await p.dispatchEvent('#playWith .hasrow input[type=number]', 'change');
  if (out) await p.screenshot({ path: path.join(out, 'qol_playwith.png') });
  await p.click('#playGo');
  await p.waitForFunction(() => !dirty);
  await sleep(200);
  const sent = plays[plays.length - 1];
  assert(sent && sent.label === 'soup_yes' && sent.set.heat === 3 && sent.set['event.alarm'] === 1 && sent.time === 21 * 60 + 30 && JSON.stringify(sent.has) === '[["m","coin",4]]', 'the game is asked to start there with those values: ' + JSON.stringify(sent));
  assert(Object.keys(sent.set).length === 2, 'and only those: empty fields keep the story\'s values');
  await p.keyboard.press('Escape');
  await p.click('#playWithBtn');
  assert(await p.inputValue('#playWith input[data-var="heat"]') === '3' && await p.inputValue('#playTime') === '21:30' && await p.isChecked('#playWith input[data-event="alarm"]'), 'the values are remembered for the story');
  await p.click('#playClear');
  assert(await p.inputValue('#playWith input[data-var="heat"]') === '', 'Clear goes back to the story\'s own');
  await p.keyboard.press('Escape');
  await p.click('#insp .ihead button:has-text("Play from here")');
  await sleep(200);
  assert(plays.length === 2 && !('set' in plays[1]), 'plain Play from here sends no values');
  await p.unroute('**/api/play');
  // the editor checks what it is asked to pass on against the story
  const ask = body => p.evaluate(b => fetch('/api/play', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) }).then(async r => [r.status, (await r.json()).error || '']), body);
  const refused = await ask({ story: 'main', label: 'soup_yes', set: { nerve: 2 } });
  assert(refused[0] === 400 && refused[1].includes("'nerve'"), 'a property the story lacks is refused before any game starts');
  const badHas = await ask({ story: 'main', label: 'soup_yes', has: [['nobody', 'coin', 1]] });
  assert(badHas[0] === 400 && badHas[1].includes("'nobody'"), 'so is someone who is not in the cast');

  // ---- the AI dialog: Stop, and every try kept (the requests are answered here)
  let aiCalls = 0;
  const made = name => ({ character: { id: name.toLowerCase(), name, color: '#a0c0ff', sprite: 'c', look: {}, schedule: [], interrupts: [], holds: {}, model: '', model_scale: 0 }, bio: name + ' keeps the keys.', art_prompt: '' });
  await p.route('**/api/ai/character', async route => {
    const n = ++aiCalls;
    if (n === 1 || n === 4) return;   // never answered: these are stopped
    await sleep(300);
    route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(made(n === 2 ? 'Agnes' : 'Bridget')) }).catch(() => {});
  });
  await p.click('.tabs button[data-tab="cast"]');
  await p.click('#aiCharBtn');
  await p.waitForFunction(() => ai.status);
  await p.fill('#aiBrief', 'a housekeeper');
  await p.click('#aiGo');
  await p.waitForSelector('#aiStop');
  await sleep(1300);
  assert(/Working… [1-9] s/.test(await p.textContent('#aiElapsed')) && await p.isEnabled('#aiDlg button.ghost'), 'while it works, the button is Stop, the seconds count up and Close stays usable');
  await p.click('#aiStop');
  await p.waitForSelector('#aiGo');
  assert((await p.textContent('#aiError')).startsWith('Stopped') && await p.evaluate(() => !ai.busy && !ai.made), 'Stop gives up on the request and frees the dialog');
  await p.click('#aiGo');
  await p.waitForSelector('#aiMade');
  assert(await p.inputValue('#aiName') === 'Agnes' && await p.textContent('#aiGo') === 'Try again', 'a try comes back');
  await p.click('#aiGo');
  await p.waitForFunction(() => ai.tries.length === 2);
  assert(await p.inputValue('#aiName') === 'Bridget' && (await p.$$('#aiTries button')).length === 2, 'Try again keeps the first try beside the new one');
  if (out) await p.screenshot({ path: path.join(out, 'qol_ai_tries.png') });
  await p.click('#aiTries button[data-try="0"]');
  assert(await p.inputValue('#aiName') === 'Agnes', 'an earlier try can be looked at again');
  await p.click('#aiAdd');
  await p.waitForFunction(() => doc.characters.some(c => c.name === 'Agnes'));
  assert(await p.evaluate(() => !doc.characters.some(c => c.name === 'Bridget')), 'and it is the one added');
  await p.click('#aiCharBtn');
  await p.waitForFunction(() => !ai.tries.length && $('#aiGo')); await sleep(300);
  await p.fill('#aiBrief', 'a footman');
  await p.click('#aiGo');
  await p.waitForSelector('#aiStop');
  await p.click('#aiDlg button.ghost');
  await p.waitForFunction(() => !ai.busy);
  assert(!(await p.isVisible('#aiDlg')), 'closing the dialog while it works stops the request too');
  await p.unroute('**/api/ai/character');

  // ---- leaving the full-screen views: the jump palette and Esc go back to the graph
  await p.click('#mapBtn');
  assert(await p.isVisible('#mapView'), 'the Map is open');
  await unfocus();
  await p.keyboard.press('Control+p');
  await p.waitForSelector('#jump.show #jumpQ:focus');
  await p.fill('#jumpQ', 'duel_swan');
  await p.waitForFunction(() => (document.querySelector('#jump .row.on b') || {}).textContent === 'duel_swan');
  await p.keyboard.press('Enter');
  assert(!(await p.isVisible('#mapView')) && await here() === 'duel_swan' && await p.isVisible(`.node[data-i="${await p.evaluate(() => sceneIndex('duel_swan'))}"].sel`), 'Ctrl+P then Enter from the Map closes it and selects the scene on the graph');
  await p.click('#spotsBtn');
  await unfocus();
  await p.keyboard.press('Escape');
  assert(!(await p.isVisible('#spotView')) && await p.evaluate(() => onGraph()), 'Esc in the Hotspots, with nothing picked, goes back to the graph');
  // what measures the graph while a full-screen view covers it reads it as it is now
  const added = [];
  const onScreen = l => p.evaluate(l => { const n = nodeEl(sceneIndex(l)), r = n && n.getBoundingClientRect(), st = $('#stage').getBoundingClientRect(); return !!r && r.right > st.left && r.left < st.right && r.bottom > st.top && r.top < st.bottom; }, l);
  await p.click('#mapBtn');
  for (let k = 0; k < 2; k++) {
    await p.evaluate(() => select(sceneIndex('duel_swan'), -1, false));
    await p.click('#addSceneBtn');
    added.push(await here());
  }
  const spotsOf = await p.evaluate(ls => ls.map(l => doc.scenes[sceneIndex(l)].pos.join()), added);
  assert(spotsOf[0] !== spotsOf[1], `two scenes added from the same one under the Map do not land on one spot (${spotsOf.join(' / ')})`);
  // (with nothing selected: a scene of its own at the end of the story)
  await p.evaluate(() => { select(-1); view.x = -5000; view.y = -5000; applyView(); });
  await p.click('#addSceneBtn');
  added.push(await here());
  await p.click('#mapBtn');
  assert(!(await p.isVisible('#mapView')) && await onScreen(added[2]), 'a scene added under the Map is in view when the Map closes');
  await p.click('#mapBtn');
  await p.evaluate(l => change(() => { doc.scenes[sceneIndex(l)].pos = [4200, 3900]; }), added[0]);
  await p.evaluate(l => select(sceneIndex(l), -1, true), added[0]);
  await p.click('#mapBtn');
  assert(await onScreen(added[0]), 'a scene centred on under the Map, at its new place, is in view when the Map closes');
  for (let k = 0; k < 4; k++) await p.evaluate(() => undo());
  assert(await p.evaluate(ls => ls.every(l => sceneIndex(l) < 0), added), 'and undo takes the added scenes away again');

  // ---- stepping through the problems
  await p.evaluate(() => change(() => [1, 5].forEach(i => doc.scenes[i].items.unshift({ t: 'goto', target: 'no_such_scene' }))));
  await p.waitForFunction(() => problems.filter(x => x.level === 'error').length >= 2);
  await p.click('#probBtn');
  await unfocus();
  await p.keyboard.press('F8'); await p.keyboard.press('F8');
  const second = await p.evaluate(() => listedProblems()[1].scene);
  assert(await here() === second && await p.isVisible('#probs') && await p.evaluate(() => document.querySelector('#probs .prow.cur').dataset.k === '1'), `F8 twice selects the second problem's scene (${second}), with the list still open and the problem marked`);
  await p.keyboard.press('Shift+F8');
  assert(await here() === await p.evaluate(() => listedProblems()[0].scene), 'Shift+F8 goes back to the first');
  await p.check('#errorsOnly');
  assert(await p.evaluate(() => listedProblems().every(x => x.level === 'error')) && await p.locator('#probs .prow[data-k]').count() === await p.evaluate(() => problems.filter(x => x.level === 'error').length), '"errors only" leaves the warnings out');
  await p.uncheck('#errorsOnly');
  await p.click('#probNext');
  assert(await here() === await p.evaluate(() => listedProblems()[0].scene), 'the › beside the problems button steps too');
  await p.keyboard.press('Escape');
  await p.click('#playBtn');
  assert(await here() === await p.evaluate(() => problems.find(x => x.level === 'error').scene) && (await toastText()).includes('Fix the errors'), 'Play with errors goes to the first error');
  await p.evaluate(() => undo());
  await p.waitForFunction(() => !problems.some(x => x.level === 'error'));
  await p.keyboard.press('Escape');

  // ---- the help panel: ? and F1, its keys from one list
  await unfocus();
  await p.keyboard.press('Shift+Slash');
  assert(await p.isVisible('#help') && await p.locator('#helpKeys tr').count() === await p.evaluate(() => EDITOR_KEYS.length), "'?' opens the help, with a row for every key");
  const sections = await p.$$eval('#help h3', hs => hs.map(h => h.textContent));
  assert(['Graph', 'Cast', 'Properties', 'Quests', 'Scenes', 'World', 'Manage', 'Find', 'Keys'].every(s => sections.some(h => h.startsWith(s))), 'its sections follow the bar: ' + sections.join(', '));
  if (out) await p.screenshot({ path: path.join(out, 'help.png') });
  await p.keyboard.press('Escape');
  assert(!(await p.isVisible('#help')), 'Esc closes it');
  await p.keyboard.press('F1');
  assert(await p.isVisible('#help'), 'F1 opens it too');
  await p.click('#helpClose');

  // ---- copy and paste, within a story and into another
  await go('soup_yes');
  await p.click('#insp .blk[data-i="2"] .kind'); await unfocus();
  await p.keyboard.press('Control+c');
  let clip = JSON.parse(await p.evaluate(() => navigator.clipboard.readText()));
  assert(clip.belowStairs === 1 && clip.kind === 'items' && clip.data[0].who === 'p', 'Ctrl+C copies the selected block to the clipboard');
  await go('soup_no');
  await p.click('#insp .blk[data-i="0"] .kind'); await unfocus();
  await p.keyboard.press('Control+v'); await sleep(400);
  now = await items('soup_no');
  assert(JSON.stringify(now[1]) === JSON.stringify(clip.data[0]) && await p.evaluate(() => selItem) === 1, 'Ctrl+V pastes it after the selected block');
  assert(!(await toastText()).includes('has no'), 'with nothing missing in the same story');
  await p.evaluate(() => undo());
  await p.click('#insp .blk[data-i="2"] textarea');
  await p.keyboard.press('Control+v'); await sleep(400);
  assert((await items('soup_no')).length === now.length - 1, 'pasting while typing in a field pastes text, not blocks');
  await go('soup_yes'); await unfocus();
  await p.keyboard.press('Control+c');
  clip = JSON.parse(await p.evaluate(() => navigator.clipboard.readText()));
  assert(clip.kind === 'scene' && clip.data.label === 'soup_yes', 'with no block selected, Ctrl+C copies the whole scene');
  await p.keyboard.press('Control+v'); await sleep(400);
  assert(await here() === 'soup_yes_2' && await p.evaluate(() => chapterOf(sel).startsWith('One')), 'pasting a scene adds it with a fresh name in the chapter shown');
  await p.evaluate(() => undo());
  // a pasted scene goes where nothing runs on into it: every scene's fall-through stays as it was
  const falls = () => p.evaluate(() => Object.fromEntries(doc.scenes.map((sc, i) => [sc.label, (exits(i).find(e => e.kind === 'fall') || {}).target ?? null])));
  const beforeFalls = await falls();
  await go('soup_yes'); await unfocus();
  await p.keyboard.press('Control+v'); await sleep(400);
  const afterFalls = await falls();
  assert(Object.keys(beforeFalls).every(l => beforeFalls[l] === afterFalls[l]), 'pasting a scene changes no other scene\'s flow');
  await p.evaluate(() => undo());
  // nor can junk from the clipboard get into the story
  const scenesBefore = await p.evaluate(() => JSON.stringify(doc.scenes));
  for (const junk of ['{"belowStairs":1,"kind":"items","data":[{"t":"toString"}]}', '{"belowStairs":1,"kind":"items","data":[]}', '{"belowStairs":1,"kind":"items","data":[{"t":"choice"}]}', '{"belowStairs":1,"kind":"scene","data":{"label":"x","items":[{"t":"goto"}]}}']) {
    await p.evaluate(j => navigator.clipboard.writeText(j), junk);
    await p.keyboard.press('Control+v'); await sleep(400);
  }
  assert(await p.evaluate(() => JSON.stringify(doc.scenes)) === scenesBefore && errs.length === 0, 'blocks the editor cannot read are refused, and the story is left as it was');
  await p.evaluate(() => navigator.clipboard.writeText(JSON.stringify({ belowStairs: 1, kind: 'scene', data: JSON.parse(JSON.stringify(doc.scenes[sceneIndex('soup_yes')])) })));
  await p.evaluate(() => save());
  const other = await p.evaluate(() => api('POST', '/api/stories', { title: 'Second Story' }).then(r => r.id));
  await p.evaluate(id => loadStory(id), other);
  await go('start'); await unfocus();
  await p.keyboard.press('Control+v'); await sleep(400);
  assert(await here() === 'soup_yes' && await p.evaluate(() => doc.scenes.length) === 2, 'a scene pastes into another story');
  const warned = await toastText();
  assert(warned.includes("speaker 'p'") && warned.includes("property 'favor'") && warned.includes("scene 'ch1_swan'"), 'which is told what it lacks: ' + warned);
  await p.evaluate(() => save());

  // ---- the editor remembers where you were
  await p.goto('about:blank');
  await p.goto(URL);
  await p.waitForSelector('.node');
  assert(await p.evaluate(() => storyId) === other, 'the bare address reopens the story last edited');
  assert(await here() === 'soup_yes', 'on the scene left selected');
  await p.evaluate(() => loadStory('main'));
  await go('duel_swan');
  await p.click('.tabs button[data-tab="props"]');
  await p.evaluate(() => { view.k = 0.7; view.x = 123; view.y = -45; applyView(); });
  await sleep(600);
  await p.goto('about:blank');
  await p.goto(URL);
  await p.waitForSelector('.node');
  const back = await p.evaluate(() => ({ id: storyId, scene: sel >= 0 ? doc.scenes[sel].label : null, chapter: curChapter, tab, view }));
  assert(back.id === 'main' && back.scene === 'duel_swan' && back.chapter.startsWith('Four') && back.tab === 'props', 'each story opens on its scene, chapter and tab: ' + JSON.stringify(back));
  assert(back.view.k === 0.7 && back.view.x === 123 && back.view.y === -45, 'and its zoom and pan');
  // (written while the page keeps its own place to itself, as if the scene had been removed in another tab)
  await p.evaluate(() => { viewReady = false; remember('view:main', { ...recall('view:main'), scene: 'no_such_scene' }); });
  await sleep(600);
  await p.goto('about:blank');
  await p.goto(URL);
  await p.waitForSelector('.node');
  assert(await p.evaluate(() => sel === -1 && curChapter.startsWith('Four') && tab === 'props'), 'a scene removed since is simply not selected; the rest is as left');

  console.log('page errors:', JSON.stringify(errs));
  if (errs.length) process.exitCode = 1;
})().catch(e => { console.log('CRASH', e.message); process.exitCode = 1; }).finally(async () => { if (browser) await browser.close().catch(() => {}); if (server) server.kill(); fs.rmSync(tmp, { recursive: true, force: true }); });
