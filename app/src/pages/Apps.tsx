import { useState } from 'react';
import type { AppsPage, EventKind } from '../bridge';
import { order } from '../parts';
import { appsLead, day, happened, whenAll, who } from '../words';

const KINDS: [EventKind | 'all', string][] = [['all', 'Everything'], ['freeze', 'Freezes'], ['crash', 'Crashes'], ['window', 'Spam']];

export function Apps({ a }: { a: AppsPage }) {
  const [kind, setKind] = useState<EventKind | 'all'>('all');
  const [open, setOpen] = useState<string | null>(null);
  const rows = a.rows.filter(r => kind === 'all' || r.kind === kind);
  return <>
    <h1 className="big"><b>{a.crashes}</b><small>{a.crashes === 1 ? 'crash' : 'crashes'}{a.since && ` since ${day(a.since)}`}</small></h1>
    <p className="lead">{appsLead(a)}</p>
    <div className="tabs" role="group" aria-label="Show">
      {KINDS.map(([k, name]) => <button key={k} aria-pressed={kind === k} onClick={() => setKind(k)}>{name}</button>)}
    </div>
    {rows.map((r, i) => {
      const id = `${r.kind}|${r.name}|${r.opened}`;
      return (
        <button className="ev" key={`${kind}${id}`} style={order(i)} aria-expanded={open === id} onClick={() => setOpen(open === id ? null : id)}>
          <span><b>{who(r)}</b> {happened(r)}</span>
          <span className="d">{day(r.times[0])}</span>
          <svg viewBox="0 0 14 14" aria-hidden="true"><path d="M2 5l5 5 5-5" /></svg>
          {open === id && <span className="t">{whenAll(r)}</span>}
        </button>
      );
    })}
    {!rows.length && <p className="none-yet">{kind === 'window' ? 'No app has kept opening console windows while Whoomed was running.' : `Nothing${a.since ? ` since ${day(a.since)}` : ''}.`}</p>}
  </>;
}
