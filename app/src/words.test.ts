import { expect, test } from 'vitest';
import type { AppsPage, EventRow, Held, MemoryPage } from './bridge';
import { MB, appsLead, countedSince, dataLead, happened, heldTitle, iconNumber, iconPieces, levelName, memoryLead, nearest, shared, size, usable, whenAll, who, wouldHaveTold } from './words';

const h = (hours: number, n: number) => ({ days: 7, hours, counts: [n], held: [] });

test('sizes read the same as in the notice', () => {
  expect([969, 1024, 1623].map(size)).toEqual(['969 MB', '1.0 GB', '1.6 GB']);
  expect([512, 1024, 1280].map(levelName)).toEqual(['512 MB', '1 GB', '1.25 GB']);
});
test('says how much was watched, and never claims days it does not have', () => {
  expect(wouldHaveTold(h(0, 0), 0)).toBe('After an hour of readings, this shows how often it would have told you.');
  expect(wouldHaveTold(h(1, 1), 0)).toBe('In the hour watched so far, this would have told you once.');
  expect(wouldHaveTold(h(30, 2), 0)).toBe('In the 30 hours watched so far, this would have told you twice.');
  expect(wouldHaveTold(h(72, 0), 0)).toBe('In the 3 days watched so far, this would have stayed quiet.');
  expect(wouldHaveTold(h(168, 4), 0)).toBe('In the last 7 days, this would have told you 4 times.');
});
test('low RAM is said before reserved memory', () => {
  const m = { low: true, nearly_full: true, reserved: 33300, reserve_limit: 37000 } as MemoryPage;
  expect(memoryLead(m)).toMatch(/slow down/);
  expect(memoryLead({ ...m, low: false })).toBe('Apps have reserved 32.5 GB of 36.1 GB, so new ones may fail to open.');
});
test('the parts add up to what is in use', () => {
  const m = { total: 15661, free: 1600, apps_total: 2900, windows: 3800, installed: 16384 } as MemoryPage;
  expect(shared(m)).toBe(7361);
  expect(shared({ ...m, windows: 12000 })).toBe(0);
  expect(usable(m)).toBe('15.3 GB usable of 16 GB');
  expect(usable({ ...m, installed: null })).toBe('15.3 GB');
  const h = (reserved: number) => ({ reserved }) as Held;
  expect(heldTitle([h(1436), h(1028), h(580)])).toBe('3 apps start with Windows and hold 3.0 GB of memory they barely use');
  expect(heldTitle([h(580)])).toBe('1 app starts with Windows and holds 580 MB of memory it barely uses');
});
test('a level saved on another PC lands on the closest step', () => {
  expect(nearest([512, 768, 1024, 1280, 1536, 2048], 1100)).toBe(2);
  expect(nearest([256, 512], 9999)).toBe(1);
});
test('data says where it went only when there is one network', () => {
  const wifi = { name: 'wifi', down: 700 * MB, up: 24 * MB };
  expect(dataLead([wifi])).toBe('700 MB down and 24 MB up on wifi.');
  expect(dataLead([wifi, { ...wifi, name: 'home' }])).toBe('1.4 GB down and 48 MB up.');
  expect(dataLead([])).toBe('Almost no data used yet.');
});
test('admits when counting began partway', () => {
  const now = new Date(2026, 11, 24, 10), h = (d: Date) => ({ since: d.toISOString(), ranges: [] });
  expect(countedSince(h(new Date(2026, 11, 23, 9, 5)), 7, now)).toBe('Counting began on 23 Dec at 09:05.');
  expect(countedSince(h(new Date(2026, 11, 23, 9, 5)), 1, now)).toBeNull();
});
test('events read as sentences', () => {
  const r = (kind: EventRow['kind'], count: number, more: Partial<EventRow> = {}) => ({ kind, count, name: 'X', opened: null, times: [new Date(2026, 11, 8, 13, 24).toISOString()], ...more }) as EventRow;
  expect([r('crash', 1), r('crash', 2), r('freeze', 3), r('window', 14, { opened: 'PowerShell' })].map(happened)).toEqual(['crashed', 'crashed twice', 'froze 3 times', 'opened PowerShell 14 times']);
  expect(who(r('window', 3, { name: '' }))).toBe('An app that has closed');
  expect(whenAll(r('crash', 5))).toBe('8 Dec at 13:24, and 4 earlier');
  const page = (freezes: number, rows: EventRow[]) => ({ since: null, crashes: 0, freezes, rows }) as AppsPage;
  expect(appsLead(page(0, []))).toBe('No app froze in that time.');
  expect(appsLead(page(1, [r('freeze', 1)]))).toBe('One app froze too, X on 8 Dec.');
  expect(appsLead(page(2, [r('freeze', 2)]))).toBe('Apps froze twice too, last X on 8 Dec.');
});
test('the icon button previews what the icon says', () => {
  expect([783, 1024, 1623, 10137, 10240, 12900].map(iconNumber)).toEqual(['0.8', '1.0', '1.6', '9.9', '10', '12']);
  const m = { free: 0, total: 16000, apps: [4000, 2000, 400].map(ram => ({ ram })) } as MemoryPage;
  expect(iconPieces(m)).toEqual([30, 15, 3]);
  expect(iconPieces({ ...m, free: 8000, apps: [] })).toEqual([0, 0, 0]);
});
