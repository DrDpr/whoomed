// Drives the built app on a throwaway data folder, through the webview's debugging port.
// Shows real windows and one real notice for a few seconds. It is a build with its own name and id, so an installed copy can keep running.
// Leave the PC alone while it runs: the tray panel closes when it loses focus, so typing elsewhere fails those checks.
// Usage: npm run test:native [-- shots-folder]
import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const exe = path.resolve('app/src-tauri/target/test/release/whoomed-test.exe');
const data = fs.mkdtempSync(path.join(os.tmpdir(), 'whoomed-native-'));
const shots = process.argv[2];
const PORT = 9337;
const env = { ...process.env, WHOOMED_DATA: data, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` };
const wait = ms => new Promise(r => setTimeout(r, ms));
const running = () => execFileSync('tasklist', ['/fi', 'imagename eq whoomed-test.exe', '/fo', 'csv', '/nh'], { encoding: 'utf8' }).match(/"whoomed-test\.exe","(\d+)"/g)?.length ?? 0;
let failed = 0;
const check = (name, ok, got = '') => { if (!ok) failed++; console.log(ok ? 'PASS' : 'FAIL', name, got); };
const lines = f => (fs.existsSync(f) ? fs.readFileSync(f, 'utf8').trim().split('\n').map(l => JSON.parse(l)) : []);

async function until(f, ms = 15000) {
  for (const end = Date.now() + ms; Date.now() < end; await wait(100)) { const v = await (async () => f())().catch(() => null); if (v) return v; }
  return null;
}
const targets = () => fetch(`http://127.0.0.1:${PORT}/json`).then(r => r.json()).then(t => t.filter(x => x.type === 'page'));
async function attach(match) {
  const t = await until(async () => (await targets()).find(x => match(x.url)));
  if (!t) return null;
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  await new Promise((ok, bad) => { ws.onopen = ok; ws.onerror = bad; });
  let id = 0; const open = new Map();
  ws.onclose = () => { for (const ok of open.values()) ok({}); }; // the window went away mid-question
  ws.onmessage = m => { const d = JSON.parse(m.data); open.get(d.id)?.(d.result); };
  const send = (method, params = {}) => new Promise(ok => { if (ws.readyState !== 1) return ok({}); open.set(++id, ok); ws.send(JSON.stringify({ id, method, params })); });
  const run = async e => (await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true })).result?.value;
  const shot = async name => { if (shots) fs.writeFileSync(path.join(shots, `${name}.png`), Buffer.from((await send('Page.captureScreenshot')).data, 'base64')); };
  return { run, shot, send };
}

if (running()) { console.error('Whoomed is already running. Quit it first; this test never stops a copy it did not start.'); process.exit(2); }
// A level far above this PC's free RAM makes the first reading a low one.
fs.writeFileSync(path.join(data, 'settings.json'), JSON.stringify({ v: 1, memory: { notify: true, under_mb: 900000 } }));
const app = spawn(exe, ['--tray'], { env, stdio: 'ignore' });
const again = (...args) => spawn(exe, args, { env, stdio: 'ignore' });
try {
  const day = await until(() => fs.readdirSync(path.join(data, 'memory'))[0]);
  const first = lines(path.join(data, 'memory', day))[0];
  check('a reading is saved', first?.free > 0 && first.apps.length > 4, `${first?.free} MB free, ${first?.apps.length} apps`);
  const told = await until(() => lines(path.join(data, 'notices.jsonl'))[0]);
  check('low RAM sends a notice', told?.title?.startsWith('RAM is low'), told?.title);
  check('no window opens with --tray', !(await targets().catch(() => [])).length);

  let t0 = Date.now(); again();
  const win = await attach(u => !u.includes('panel.html'));
  const drawn = win && await until(() => win.run("document.querySelectorAll('.app').length"));
  check('a second launch opens the window', drawn === 5, `${Date.now() - t0} ms, ${drawn} apps`);
  await wait(1500); check('only one copy runs', running() === 1, running());
  await win.shot('window-low');
  check('app icons are drawn', await until(() => win.run("document.querySelectorAll('.app img.ico').length > 3")), `${await win.run("new Set([...document.querySelectorAll('.app img.ico')].map(i=>i.src)).size")} different`);
  check('the page is red when low', await win.run("document.querySelector('.page').classList.contains('isLow')"));
  await win.run("(()=>{const e=document.querySelector('input[type=range]');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,0);e.dispatchEvent(new Event('input',{bubbles:true}))})()");
  const saved = await until(() => { const s = JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')); return s.memory.under_mb < 5000 && s.memory.under_mb; });
  check('the slider saves its level', saved >= 256, `${saved} MB`);
  await wait(1200); await win.shot('window');
  // The bar's parts against what is in use, as drawn.
  const parts = await win.run("(()=>{const w=[...document.querySelectorAll('.segs i')].map(i=>parseFloat(i.style.width));return JSON.stringify([w.length,w.reduce((a,b)=>a+b,0)])})()").then(JSON.parse);
  check('the bar has Windows, shared memory and each app', parts[0] > 4 && parts[1] > 20 && parts[1] < 100, `${parts[0]} parts, ${parts[1].toFixed(1)}% in use`);
  // An app of this test's own: a copy of Node that fills 600 MB. Started through cmd, so it isn't counted as part of whatever runs this test.
  const holder = path.join(data, 'Holder.exe'), pidFile = path.join(data, 'holder.pid'), code = path.join(data, 'hold.cjs');
  fs.copyFileSync(process.execPath, holder);
  fs.writeFileSync(code, `const b=require('crypto').randomBytes(600*1048576);require('fs').writeFileSync(${JSON.stringify(pidFile)},String(process.pid));setInterval(()=>b[0]++,1000);setTimeout(()=>process.exit(),90000)`);
  spawn('cmd', ['/c', 'start', '""', '/b', holder, code], { stdio: 'ignore', windowsVerbatimArguments: true });
  const listed = await until(() => win.run("[...document.querySelectorAll('.app')].find(a=>a.textContent.includes('Holder'))?.innerText.replace(/\\s+/g,' ')"), 30000);
  check('an app that opens is listed', !!listed, listed);
  await wait(4000); process.kill(Number(fs.readFileSync(pidFile, 'utf8')));
  const lead = await until(() => win.run("(t=>t.startsWith('Holder closed')&&t)(document.querySelector('.lead').textContent)"));
  await wait(3500); check('closing it says what came back', /came back/.test(await win.run("document.querySelector('.lead').textContent") ?? ''), await win.run("document.querySelector('.lead').textContent") ?? lead);
  await win.shot('window-closed');
  await win.run("document.querySelector('.rest .fold').click()"); await wait(600);
  check('the rest unfolds', await win.run("document.querySelectorAll('.two b').length === 2"), await win.run("document.querySelector('.rest').innerText.replace(/\\s+/g,' ')"));
  await win.run("document.querySelector('.rest').scrollIntoView()"); await wait(300); await win.shot('window-rest');
  await win.run("document.querySelector('.page').scrollTop=9999"); await wait(300); await win.shot('window-end');
  const icon = name => execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/window-icon.ps1', '-Of', String(app.pid), ...(shots ? ['-Out', path.join(path.resolve(shots), name)] : [])], { encoding: 'utf8' }).trim();
  const asApps = icon('taskbar-apps.png');
  await win.run("document.querySelectorAll('.faces button')[1].click()");
  const mode = await until(() => JSON.parse(fs.readFileSync(path.join(data, 'settings.json'), 'utf8')).memory.icon);
  await wait(1200); const asNumber = icon('taskbar-number.png'); await win.shot('window-number');
  check('the taskbar button follows the icon mode', mode === 'number' && asApps.includes('px') && asNumber.includes('px') && asApps !== asNumber, `${asApps} then ${asNumber}`);
  await win.run("[...document.querySelectorAll('nav button')][1].click()");
  check('the Data page opens', await until(() => win.run("document.querySelector('h1')?.textContent.includes('used')")), await win.run("document.querySelector('.lead').textContent"));
  await wait(900); await win.shot('window-data');
  await win.run("[...document.querySelectorAll('nav button')][2].click()");
  const rows = await until(() => win.run("document.querySelectorAll('.ev').length"));
  const inLog = lines(path.join(data, 'apps', fs.readdirSync(path.join(data, 'apps')).at(-1))).length;
  check('the Apps page lists what the Windows log has', rows > 0 && inLog > 0, `${rows} rows, ${await win.run("document.querySelector('h1').textContent")}`);
  await win.run("document.querySelector('.ev').click()"); await wait(900); await win.shot('window-apps');
  await win.run("document.querySelector('[aria-label=\"Close window\"]').click()");
  check('closing removes the window', await until(async () => !(await targets().catch(() => [])).length));
  check('the app keeps running', running() === 1);

  t0 = Date.now(); again('--panel');
  const panel = await attach(u => u.includes('panel.html'));
  const ok = panel && await until(() => panel.run("!!document.querySelector('.mini .openb')"));
  check('the tray panel opens', ok, `${Date.now() - t0} ms`);
  await wait(1200); if (panel) {
    check('and stays open', (await targets()).length === 1);
    await panel.shot('panel');
    const fit = await panel.run("JSON.stringify([innerWidth,innerHeight,document.querySelector('.mini').offsetHeight+30])");
    check('the panel fits its content', Math.abs(JSON.parse(fit)[1] - JSON.parse(fit)[2]) <= 1, fit);
    await panel.run("dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))");
    check('Esc closes the panel', await until(async () => !(await targets().catch(() => [])).length));
  }
  await wait(600); // a click this soon after closing counts as the same click
  again('--panel'); const p2 = await attach(u => u.includes('panel.html'));
  await until(() => p2.run("!!document.querySelector('.openb')")); await p2.run("document.querySelector('.openb').click()");
  const w2 = await attach(u => !u.includes('panel.html'));
  check('the panel opens the window and goes away', !!w2 && await until(async () => { const t = await targets(); return t.length === 1 && !t[0].url.includes('panel.html'); }));
  await until(() => w2.run("!!document.querySelector('.app')")); await w2.run("document.querySelector('[aria-label=\"Close window\"]').click()");
  await until(async () => !(await targets().catch(() => [])).length); await wait(600);
  again('--panel'); const p3 = await attach(u => u.includes('panel.html'));
  await until(() => p3.run("!!document.querySelector('.openb')")); await wait(500); again('--panel');
  check('a second click closes the panel', await until(async () => !(await targets().catch(() => [])).length));
  const moved = await until(() => lines(path.join(data, 'data', fs.readdirSync(path.join(data, 'data'))[0])).filter(l => l.net && l.down !== undefined), 90000);
  check('data use is saved by network', moved?.[0].down > 0, moved && `${Math.round(moved[0].down / 1024)} KB in a minute`);
  const ask = [{ id: 1, method: 'initialize', params: {} }, { id: 2, method: 'tools/call', params: { name: 'data_status' } }, { id: 3, method: 'tools/call', params: { name: 'app_events', arguments: { days: 90 } } }];
  const said = execFileSync(exe, ['--mcp'], { env, encoding: 'utf8', input: ask.map(a => JSON.stringify({ jsonrpc: '2.0', ...a })).join('\n') + '\n' }).trim().split('\n').map(l => JSON.parse(l));
  const status = said[1] && JSON.parse(said[1].result.content[0].text), events = said[2] && JSON.parse(said[2].result.content[0].text);
  check('the MCP answers beside the running app', said[0]?.result.serverInfo.name === 'whoomed' && status.running && events.events.length > 0, `running ${status?.running}, ${events?.events.length} event rows`);
  const cpu = () => Number(execFileSync('powershell', ['-NoProfile', '-c', `(Get-Process -Id ${app.pid}).TotalProcessorTime.TotalMilliseconds`], { encoding: 'utf8' }));
  const c0 = cpu(), w0 = Date.now(); await wait(60000);
  const share = (cpu() - c0) / (Date.now() - w0) * 100; check('tray only uses under 1% of one core', share < 1, `${share.toFixed(2)}%`);
  const sizes = 'spikes/sizes/target/release/sizes.exe';
  if (fs.existsSync(sizes)) console.log('INFO tray only:', execFileSync(sizes, [String(app.pid)], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim());
} finally {
  app.kill(); await wait(1500);
  fs.rmSync(data, { recursive: true, force: true });
}
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(failed ? 1 : 0);
