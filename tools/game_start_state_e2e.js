// End-to-end test of starting the game in a chosen state, as the editor's
// "play from here with..." does (--set, --time, --has), and of the per-story
// save folder: played headless, no browser needed.
//
//   cargo build && node tools/game_start_state_e2e.js
const { spawnSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'story-start-'));
const exe = path.join(root, 'target', 'debug', process.platform === 'win32' ? 'below-stairs.exe' : 'below-stairs');
const assert = (c, m) => { if (!c) { console.log('FAIL: ' + m); process.exitCode = 1; } else console.log('ok: ' + m); };

// each test ends somewhere different, so the ending says which state the run began in
const STORY = `title Starting Points
clock 07:00 | 1
character q | Quince | #ffd27f | q
var heat | Suspicion | 0 | meter=4 bad
item key | Brass key | 0
quest chores | Do the chores
objective chores sweep | Sweep the floor

*start
card One | The first
bg pantry
q: Good morning.
if quest.chores == 2 goto chores
if event.alarm == 1 goto alarm
if q.key >= 2 goto keys
if clock >= 1200 goto late
if heat >= 3 goto hot
choice
- Wait => calm
- Leave => calm

*calm
end Calm | Nothing happened.

*chores
end Chores | The chores were done.

*alarm
end Alarm | The bells rang.

*keys
end Keys | Quince had keys.

*late
end Late | It was late.

*hot
end Hot | Suspicion ran high.
`;

const story = path.join(tmp, 'story.txt');
fs.writeFileSync(story, STORY);
const play = (...extra) => {
  const r = spawnSync(exe, ['--procedural', '--story', story, '--autoplay', '0', ...extra], { encoding: 'utf8' });
  const line = prefix => r.stdout.split('\n').find(l => l.startsWith(prefix)) || '';
  // (the ending line is "ending: <title> | <scene>")
  return { ending: line('ending:').replace(/ \|.*/, ''), vars: line('vars:'), quests: line('quests:'), out: r.stdout, err: r.stderr, status: r.status };
};

let r = play();
assert(r.ending === 'ending: Calm' && r.err === '', 'with no flags the story plays as written: ' + r.ending);
r = play('--set', 'heat=3');
assert(r.ending === 'ending: Hot', '--set gives a property its value: ' + r.ending);
r = play('--set', 'event.alarm=1');
assert(r.ending === 'ending: Alarm', '--set event.NAME=1 turns an event on: ' + r.ending);
r = play('--set', 'alarm=1');
assert(r.ending === 'ending: Alarm', '... and so does the bare event name: ' + r.ending);
r = play('--has', 'q:key=2');
assert(r.ending === 'ending: Keys', '--has gives a character things: ' + r.ending);
r = play('--time', '21:30');
assert(r.ending === 'ending: Late', '--time sets the clock: ' + r.ending);
r = play('--start', 'start', '--set', 'heat=3', '--set', 'heat=0', '--time', '08:00');
assert(r.ending === 'ending: Calm', 'flags repeat, the last one winning: ' + r.ending);

r = play('--set', 'quest.chores=2');
assert(r.ending === 'ending: Chores' && r.quests === 'quests: chores done', '--set quest.ID=2 begins with the quest done: ' + r.ending + ' / ' + r.quests);
r = play('--set', 'quest.chores=1');
assert(r.ending === 'ending: Calm' && r.quests === 'quests: chores taken', '... and 1 with it under way: ' + r.quests);
r = play('--set', 'heat=2');
assert(r.vars === 'vars: heat 2' && /^picked: start 0 of 2$/m.test(r.out) && /^ending: Calm \| calm$/m.test(r.out), 'a headless run says the properties, the picks and the ending\'s scene: ' + r.vars);
r = play('--set', 'nonsense=4', '--set', 'heat=lots', '--has', 'z:key=1', '--has', 'q:hat=1', '--time', '25:99', '--set', 'heat=3');
assert(r.status === 0 && r.ending === 'ending: Hot', 'unknown names and bad values are ignored, the rest used: ' + r.ending);
for (const word of ['nonsense', 'heat=lots', "'z'", "'hat'", '25:99']) assert(r.err.includes(word), 'and reported on stderr: ' + word);

// what is wrong with the command line itself stops the run (exit 2), and says what was meant
r = spawnSync(exe, ['--procedural', '--story', story, '--autplay', '0'], { encoding: 'utf8' });
assert(r.status === 2 && r.stderr.includes('did you mean --autoplay?'), 'a misspelt flag is refused: ' + r.stderr.trim());
r = spawnSync(exe, ['--procedural', '--story', story, '--autoplay', '0', '--window', 'huge'], { encoding: 'utf8' });
assert(r.status === 2 && r.stderr.includes('--window huge'), 'so is a bad value: ' + r.stderr.trim());
r = spawnSync(exe, ['--help'], { encoding: 'utf8' });
assert(r.status === 0 && r.stdout.includes('--place NAME') && r.stdout.includes('starting state:'), '--help lists the flags by group');

// a run that comes to no ending says so, and exits 1
const loose = path.join(tmp, 'loose.txt');
fs.writeFileSync(loose, 'title Loose\n\n*start\nn: And then nothing.\n');
r = spawnSync(exe, ['--procedural', '--story', loose, '--autoplay', '0'], { encoding: 'utf8' });
assert(r.status === 1 && r.stdout.includes('no ending reached: returned to title after 1 lines, last scene start'), 'a story that runs out comes to no ending: ' + r.stdout.trim());
const loop = path.join(tmp, 'loop.txt');
fs.writeFileSync(loop, 'title Loop\n\n*start\nn: Round again.\ngoto start\n');
r = spawnSync(exe, ['--procedural', '--story', loop, '--autoplay', '0'], { encoding: 'utf8' });
assert(r.status === 1 && r.stdout.includes('no ending reached: step limit'), 'nor does one that goes round for ever: ' + r.stdout.trim());

// a story with no clock says so about --time
const plain = path.join(tmp, 'plain.txt');
fs.writeFileSync(plain, STORY.replace('clock 07:00 | 1\n', '').replace('if clock >= 1200 goto late\n', ''));
const p = spawnSync(exe, ['--procedural', '--story', plain, '--autoplay', '0', '--time', '21:30'], { encoding: 'utf8' });
assert(p.status === 0 && p.stderr.includes('keeps no clock'), '--time on a story without a clock is reported, not fatal');

// saves: a headless run keeps none unless given a folder
assert(!fs.existsSync(path.join(tmp, 'saves')), 'a headless run writes no saves of its own');
const saves = path.join(tmp, 'my-saves');
spawnSync(exe, ['--procedural', '--story', story, '--autoplay', '0', '--save-dir', saves], { encoding: 'utf8' });
const auto = fs.existsSync(path.join(saves, 'auto.sav')) ? fs.readFileSync(path.join(saves, 'auto.sav'), 'utf8') : '';
assert(auto.includes('story=Starting Points') && auto.includes('label=start'), 'with --save-dir the chapter card and the choice are auto-saved, by scene');
assert(fs.existsSync(path.join(saves, 'read.txt')), 'and the lines read are remembered for skipping');

// stats: none for a headless run (as with saves); with --save-dir, every run is added up
assert(!fs.existsSync(path.join(tmp, 'saves', 'stats.txt')), 'a headless run keeps no stats of its own');
const stats = fs.existsSync(path.join(saves, 'stats.txt')) ? fs.readFileSync(path.join(saves, 'stats.txt'), 'utf8') : '';
assert(stats.includes('runs=1') && stats.includes('lines=1') && stats.includes('choices=1') && stats.includes('ending=Calm'), 'with --save-dir the stats of every run are kept: ' + JSON.stringify(stats));
spawnSync(exe, ['--procedural', '--story', story, '--autoplay', '0', '--save-dir', saves, '--set', 'heat=3'], { encoding: 'utf8' });
const stats2 = fs.existsSync(path.join(saves, 'stats.txt')) ? fs.readFileSync(path.join(saves, 'stats.txt'), 'utf8') : '';
assert(stats2.includes('runs=2') && stats2.includes('ending=Calm') && stats2.includes('ending=Hot'), 'and the next run adds to them, endings and all');
assert(fs.readFileSync(path.join(saves, 'auto.sav'), 'utf8').includes('stat.time='), "and a save holds its run's own numbers");

fs.rmSync(tmp, { recursive: true, force: true });
