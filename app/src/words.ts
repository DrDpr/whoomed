import type { AppsPage, DataHistory, EventRow, Held, MemoryHistory, MemoryPage, NetUse } from './bridge';

export const MB = 1024 * 1024;
export const size = (mb: number) => (Math.round(mb) < 1024 ? `${Math.round(mb)} MB` : `${(mb / 1024).toFixed(1)} GB`);
/** What the tray icon says in number mode. */
export const iconNumber = (mb: number) => { const t = Math.round(mb / 102.4); return t < 100 ? (t / 10).toFixed(1) : String(Math.floor(t / 10)); };
/** How far the icon's pieces stand up, out of 100: the first by RAM in use, the others by their size beside it. */
export const iconPieces = (m: MemoryPage) => { const used = 1 - m.free / m.total, first = Math.max(1, m.apps[0]?.ram ?? 0); return [0, 1, 2].map(i => Math.round(30 * used * Math.min(1, (m.apps[i]?.ram ?? 0) / first))); };
export const levelName = (mb: number) => (mb < 1024 ? `${mb} MB` : `${mb / 1024} GB`);
export const processes = (n: number) => (n === 1 ? '1 process' : `${n} processes`);

const times = (n: number) => (n === 1 ? 'once' : n === 2 ? 'twice' : `${n} times`);

/** What a level would have done with the readings saved so far. */
export function wouldHaveTold(h: MemoryHistory, i: number): string {
  if (h.hours < 1) return 'After an hour of readings, this shows how often it would have told you.';
  const span = h.hours >= h.days * 24 - 12 ? `In the last ${h.days} days`
    : h.hours < 48 ? `In the ${h.hours === 1 ? 'hour' : `${h.hours} hours`} watched so far`
      : `In the ${Math.round(h.hours / 24)} days watched so far`;
  const n = h.counts[i] ?? 0;
  return n === 0 ? `${span}, this would have stayed quiet.` : `${span}, this would have told you ${times(n)}.`;
}

export function memoryLead(m: MemoryPage): string {
  if (m.low) return 'Apps may slow down or stop responding until something closes.';
  if (m.nearly_full) return `Apps have reserved ${size(m.reserved)} of ${size(m.reserve_limit)}, so new ones may fail to open.`;
  return 'Enough for what you have open.';
}

/** In use, but neither an open app's own nor Windows'. */
export const shared = (m: MemoryPage) => Math.max(0, m.total - m.free - m.apps_total - m.windows);
export const usable = (m: MemoryPage) => (m.installed && m.installed > m.total ? `${size(m.total)} usable of ${Math.round(m.installed / 102.4) / 10} GB` : size(m.total));

export function heldTitle(held: Held[]): string {
  const sum = size(held.reduce((n, h) => n + h.reserved, 0));
  return held.length === 1 ? `1 app starts with Windows and holds ${sum} of memory it barely uses` : `${held.length} apps start with Windows and hold ${sum} of memory they barely use`;
}
export const turnedOff: Record<Held['how'], string> = { service: 'Open Services', startup: 'Open startup apps', itself: 'Its own settings may have a switch for starting with Windows.' };

export const nearest = (levels: number[], v: number) =>
  levels.reduce((best, l, i) => (Math.abs(l - v) < Math.abs(levels[best] - v) ? i : best), 0);

export const used = (nets: NetUse[]) => nets.reduce((a, n) => a + n.down + n.up, 0) / MB;

export function dataLead(nets: NetUse[]): string {
  if (used(nets) < 0.5) return 'Almost no data used yet.';
  const sum = (k: 'down' | 'up') => size(nets.reduce((a, n) => a + n[k], 0) / MB);
  return `${sum('down')} down and ${sum('up')} up${nets.length === 1 ? ` on ${nets[0].name}` : ''}.`;
}

export const day = (t: string) => new Date(t).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
export const clock = (t: string) => new Date(t).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
/** Midnight at the start of the first of `days` calendar days. */
export const startOf = (days: number, now = new Date()) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - days + 1);

/** Said only when counting began partway through the days picked. */
export function countedSince(h: DataHistory, days: number, now = new Date()): string | null {
  return h.since && new Date(h.since) > startOf(days, now) ? `Counting began on ${day(h.since)} at ${clock(h.since)}.` : null;
}

export function happened(r: EventRow): string {
  const often = r.count > 1 ? ` ${times(r.count)}` : '';
  if (r.kind === 'window') return `opened ${r.opened}${often}`;
  return (r.kind === 'freeze' ? 'froze' : 'crashed') + often;
}
export const who = (r: EventRow) => r.name || 'An app that has closed';

export function appsLead(a: AppsPage): string {
  const last = a.rows.find(r => r.kind === 'freeze');
  if (!last) return 'No app froze in that time.';
  return `${a.freezes === 1 ? 'One app froze' : `Apps froze ${times(a.freezes)}`} too, ${a.freezes === 1 ? '' : 'last '}${last.name} on ${day(last.times[0])}.`;
}

export function whenAll(r: EventRow): string {
  const list = r.times.map(t => `${day(t)} at ${clock(t)}`).join(', ');
  const more = r.count - r.times.length;
  return more > 0 ? `${list}, and ${more} earlier` : list;
}
