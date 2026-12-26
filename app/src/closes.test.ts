import { expect, test } from 'vitest';
import type { MemoryPage } from './bridge';
import { backLead, begin, next } from './closes';

const at = (free: number, ...apps: [string, number][]) => ({ free, apps: apps.map(([name, ram]) => ({ name, exe: name, n: 1, ram })) }) as MemoryPage;
const run = (...all: MemoryPage[]) => all.slice(1).reduce(next, begin(all[0]));

test('says what was measured, and lets it settle', () => {
  const open = at(1000, ['Claude', 1900], ['Chrome', 400]), shut = (free: number) => at(free, ['Chrome', 400]);
  expect(backLead(run(open, shut(2200)))).toBe('Claude closed, and 1.2 GB came back.');
  expect(backLead(run(open, shut(2200), shut(2946), shut(2800)))).toBe('Claude closed, and 1.9 GB came back.');
  expect(run(open, shut(2946)).gone).toEqual(['Claude']);
});
test('does not credit an app with what something else did', () => {
  expect(backLead(run(at(1000, ['Chrome', 400]), at(4000)))).toBe('Chrome closed.');
  expect(backLead(run(at(1000, ['Chrome', 400]), at(900)))).toBe('Chrome closed.');
});
test('several in a row count together', () => {
  const s = run(at(1000, ['A', 500], ['B', 300], ['C', 200]), at(1500, ['B', 300], ['C', 200]), at(2000));
  expect(backLead(s)).toBe('A, B and C closed, and 1000 MB came back.');
});
test('small apps say nothing, a reopened one takes it back, and it fades', () => {
  expect(backLead(run(at(1000, ['Tool', 20]), at(1020)))).toBeNull();
  const open = at(1000, ['A', 500]);
  expect(run(open, at(1500), open)).toMatchObject({ gone: [], said: null });
  expect(backLead(run(open, ...Array<MemoryPage>(14).fill(at(1500))))).toBeNull();
});
