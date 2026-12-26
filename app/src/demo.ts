// Stand-in for the native side in a plain browser. Made-up readings that wander, so motion can be seen.
import type { DataHistory, View } from './bridge';

const MB = 1024 * 1024;
const ago = (minutes: number) => new Date(Date.now() - minutes * 60000).toISOString();
// ?close=9 closes the biggest app every 9 seconds, ?reserved=1 nearly fills the limit, ?up=5 is a PC just started.
const query = new URLSearchParams(location.search);
const closing = Number(query.get('close')) * 1000, opened = Date.now();
let closed = 0;
const state: View = {
  watchers: [], quiet_until: null, starts_with_windows: false,
  memory: {
    total: 15661, free: 1623, reserved: query.has('reserved') ? 35000 : 32154, reserve_limit: 37888, low: false, nearly_full: query.has('reserved'),
    notify: true, under_mb: 1024, icon: 'apps', levels: [512, 768, 1024, 1280, 1536, 2048],
    apps_total: 0, windows: 3790, installed: 16384, minutes_up: Number(query.get('up') ?? 11000),
    held: [{ name: 'Lighting control', exe: 'Lighting control', ram: 33, reserved: 1436, how: 'service' }, { name: 'Shortcuts', exe: 'Shortcuts', ram: 18, reserved: 1028, how: 'itself' }, { name: 'Game store', exe: 'Game store', ram: 21, reserved: 580, how: 'startup' }],
    apps: ([['Claude', 22, 1360], ['Chrome', 20, 434], ['VS Code', 6, 274], ['Terminal', 3, 150], ['Everything', 2, 122], ['Discord', 6, 96], ['Whoomed', 6, 90]] as const)
      .map(([name, n, ram]) => ({ name, exe: name, n, ram })),
  },
  data: { net: 'My Phone', kbps: 40, today: [{ name: 'My Phone', down: 700 * MB, up: 24 * MB }, { name: 'Home', down: 310 * MB, up: 12 * MB }], limited: { 'My Phone': true, Home: false }, notify: true, step_mb: 250, networks: {} },
  apps: { since: ago(16 * 1440), crashes: 9, freezes: 1, rows: [
    { kind: 'crash', name: 'Photo editor', opened: null, count: 1, times: [ago(700)] },
    { kind: 'window', name: 'Updater', opened: 'PowerShell', count: 14, times: Array.from({ length: 12 }, (_, i) => ago(2200 + i)) },
    { kind: 'crash', name: 'Game launcher', opened: null, count: 7, times: [4000, 4600, 4700, 18000, 18600, 18800, 19000].map(ago) },
    { kind: 'freeze', name: 'File Explorer', opened: null, count: 1, times: [ago(23000)] },
    { kind: 'window', name: '', opened: 'Command Prompt', count: 4, times: [30000, 30001, 30002, 30003].map(ago) },
  ] },
};
const busy = (of: number) => ([['Edge WebView', 60], ['Windows services', 41], ['Claude', 22], ['Node', 5]] as const).map(([name, n]) => ({ name, exe: name, n: Math.round(n * of / 67) }));
const history: DataHistory = { since: ago(12 * 1440), ranges: [1, 5, 9].map(k => ({ nets: state.data!.today.map(n => ({ ...n, down: n.down * k, up: n.up * k })), bursts: 67 * k, apps: busy(67 * k) })) };

function icon(name: string): ArrayBuffer {
  if (name === 'Windows services') return new ArrayBuffer(0);
  const c = new OffscreenCanvas(48, 48).getContext('2d')!, hue = [...name].reduce((a, ch) => a + ch.charCodeAt(0) * 7, 0) % 360;
  c.fillStyle = `hsl(${hue} 65% 52%)`; c.beginPath(); c.roundRect(3, 3, 42, 42, 11); c.fill();
  return c.getImageData(0, 0, 48, 48).data.buffer as ArrayBuffer;
}

let base = 1623;
export async function demo(cmd: string, args: Record<string, unknown>): Promise<unknown> {
  const m = state.memory!, d = state.data!;
  if (cmd === 'view') {
    m.free = Math.round(Math.min(base + 900, Math.max(base - 900, m.free + (Math.random() - 0.5) * (closing ? 60 : 500))));
    m.apps = m.apps.map(a => ({ ...a, n: Math.max(1, a.n + (a.n < 9 ? Math.floor(Math.random() * 3) - 1 : 0)), ram: Math.max(40, Math.round(a.ram * (0.95 + Math.random() * 0.1))) })).sort((a, b) => b.ram - a.ram);
    if (closing && Date.now() - opened > closing * (closed + 1)) { closed++; base += m.apps.shift()?.ram ?? 0; m.free = base; }
    m.apps_total = m.apps.reduce((n, a) => n + a.ram, 0);
    m.low = m.free < m.under_mb;
    d.today[0].down += Math.random() * 3 * MB;
    const mb = d.today.reduce((a, n) => a + n.down + n.up, 0) / MB;
    state.watchers = [
      { id: 'memory', title: 'Memory', value: `${m.free < 1024 ? `${m.free} MB` : `${(m.free / 1024).toFixed(1)} GB`} free`, alert: m.low },
      { id: 'data', title: 'Data', value: `${mb < 1024 ? `${Math.round(mb)} MB` : `${(mb / 1024).toFixed(1)} GB`} today`, alert: false },
      { id: 'apps', title: 'Apps', value: '9 crashes', alert: false },
    ];
    return structuredClone(state);
  }
  if (cmd === 'icon') return icon(args.name as string);
  if (cmd === 'history') return args.id === 'data' ? structuredClone(history) : { days: 7, hours: 160, counts: [0, 0, 4, 7, 12, 18], held: m.held.map(h => h.name) };
  if (cmd === 'set') { Object.assign(args.id === 'data' ? d : m, { [args.key as string]: args.value }); d.limited = { ...d.limited, ...d.networks }; }
  if (cmd === 'start_with_windows') state.starts_with_windows = args.on as boolean;
  if (cmd === 'quiet') state.quiet_until = args.minutes ? new Date(Date.now() + Number(args.minutes) * 60000).toISOString() : null;
}
