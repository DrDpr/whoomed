import type { MemoryPage } from './bridge';
import { size } from './words';

/** What the page remembers between readings, to say what closing an app gave back. */
export interface Closes { m: MemoryPage; gone: string[]; said: { names: string[]; ram: number; before: number; back: number; age: number } | null }

/** Smaller apps come and go by themselves. */
const WORTH_SAYING = 100;
/** Readings, 3 seconds apart. Free RAM settles over the first few. */
const SETTLES = 3, SAID_FOR = 12;

export const begin = (m: MemoryPage): Closes => ({ m, gone: [], said: null });

export function next(c: Closes, m: MemoryPage): Closes {
  const here = new Set(m.apps.map(a => a.name));
  const left = c.m.apps.filter(a => !here.has(a.name));
  const closed = left.filter(a => a.ram >= WORTH_SAYING);
  const gone = [...c.gone.filter(n => !here.has(n)), ...left.map(a => a.name)].slice(-20);
  let said = c.said && { ...c.said, age: c.said.age + 1 };
  if (closed.length) {
    // Closing several in a row reads as one: it counts from before the first.
    const add = said && said.age <= SETTLES ? said : null;
    said = { names: [...(add?.names ?? []), ...closed.map(a => a.name)], ram: (add?.ram ?? 0) + closed.reduce((n, a) => n + a.ram, 0), before: add?.before ?? c.m.free, back: 0, age: 0 };
  }
  if (said && said.age <= SETTLES) said.back = Math.max(said.back, m.free - said.before);
  if (said && (said.age > SAID_FOR || said.names.every(n => here.has(n)))) said = null;
  return { m, gone, said };
}

export function backLead(c: Closes): string | null {
  if (!c.said) return null;
  const { names, back, ram } = c.said;
  const who = names.length > 3 ? `${names.length} apps` : names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)}` : names[0];
  // A much bigger or smaller change than the apps used came from something else.
  return back < 50 || back > ram * 1.5 + 200 ? `${who} closed.` : `${who} closed, and ${size(back)} came back.`;
}
