import { useEffect, useRef, useState } from 'react';
import { bridge, type PageId } from './bridge';
import { AppIcon } from './icons';
import { Count, QuietRow, RamBar, Switch, calm, setMemory } from './parts';
import { useView } from './useView';
import { day, happened, size, who } from './words';

const Go = ({ to, name, text }: { to: PageId; name: string; text: string }) => (
  <button className="go" onClick={() => void bridge.open(to)}>
    <b>{name}</b><span>{text}</span><svg viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2l4 4-4 4" /></svg>
  </button>
);

export function Panel() {
  const { view, change } = useView();
  const [leaving, setLeaving] = useState(false);
  const el = useRef<HTMLElement>(null);
  const loaded = view !== null;
  const quiet = view?.quiet_until != null;
  // Sized to its content, again when the quiet line comes or goes.
  useEffect(() => { if (loaded && el.current) void bridge.ready(el.current.offsetHeight + 30); }, [loaded, quiet]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      setLeaving(true);
      setTimeout(() => void bridge.close(), calm() ? 0 : 130);
    };
    addEventListener('keydown', key);
    return () => removeEventListener('keydown', key);
  }, []);
  const m = view?.memory, last = view?.apps?.rows[0];
  if (!view || !m) return null;
  return (
    <section ref={el} className={`mini ${leaving ? 'bye' : ''} ${m.low ? 'isLow' : ''}`} aria-label="Whoomed">
      <h1 className="big"><Count mb={m.free} /><small>of RAM free</small></h1>
      <RamBar m={m} />
      <dl>{m.apps.slice(0, 3).map(a => <div key={a.name}><dt><AppIcon exe={a.exe} name={a.name} />{a.name}</dt><dd>{size(a.ram)}</dd></div>)}</dl>
      <Go to="data" name="Data" text={view.watchers.find(w => w.id === 'data')?.value ?? ''} />
      <Go to="apps" name="Apps" text={last ? `${who(last)} ${happened(last)}, ${day(last.times[0])}` : 'Nothing to report'} />
      <Switch on={m.notify} set={on => setMemory(change, 'notify', on)}>Tell me when RAM is low</Switch>
      <QuietRow view={view} change={change} />
      <button className="openb" onClick={() => void bridge.open('memory')}>Open Whoomed</button>
    </section>
  );
}
