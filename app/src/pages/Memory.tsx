import { useEffect, useState } from 'react';
import { bridge, type MemoryHistory, type MemoryPage, type View } from '../bridge';
import { IconStack } from '../icons';
import { backLead, begin, next } from '../closes';
import { Bar, Count, PartsBar, Pieces, QuietRow, Shade, Switch, order, setMemory, type Change } from '../parts';
import { iconNumber, iconPieces, levelName, memoryLead, nearest, processes, size, usable, wouldHaveTold } from '../words';
import { Rest } from './Rest';

export function Memory({ m, view, change }: { m: MemoryPage; view: View; change: Change }) {
  const [history, setHistory] = useState<MemoryHistory | null>(null);
  const [more, setMore] = useState(false);
  const [closes, setCloses] = useState(() => begin(m));
  if (closes.m !== m) setCloses(next(closes, m));
  useEffect(() => { bridge.memoryHistory().then(setHistory, () => undefined); }, []);
  const number = m.icon === 'number';
  const step = nearest(m.levels, m.under_mb);
  const back = backLead(closes);
  // Whoomed itself is always open while you read this.
  const bare = m.apps.filter(a => a.exe !== 'whoomed').reduce((n, a) => n + a.ram, 0) < 300;
  // Once new apps may fail to open, there is no waiting for a day of readings.
  const held = m.held.filter(h => m.nearly_full || history?.held.includes(h.name));
  const rest = <Rest m={m} held={held} bare={bare} />;
  return <>
    <h1 className="big"><Count mb={m.free} /><small>of RAM free</small></h1>
    <p className={back ? 'lead back' : 'lead'} key={back ? 'back' : 'lead'} aria-live="polite">{back ? `${back}${bare ? " What's left is Windows and what it keeps ready." : ''}` : memoryLead(m)}</p>
    <PartsBar m={m} gone={closes.gone} mark={m.notify ? m.under_mb : undefined} />
    <div className="ends"><span>{size(m.total - m.free)} in use</span><span>{usable(m)}</span></div>
    {m.nearly_full && rest}

    <div className="hd"><Shade s={100} /><h2>Open apps</h2><span><b>{size(m.apps_total)}</b> comes back when you close them</span></div>
    {m.apps.slice(0, more ? undefined : 5).map((a, i) => (
      <div className="app icons" key={a.name} style={order(Math.min(i, 12))}>
        <IconStack exe={a.exe} name={a.name} n={a.n} />
        <div>{a.name}<small>{processes(a.n)}</small></div>
        <Bar part={a.ram / Math.max(1, m.apps[0].ram)} />
        <span>{size(a.ram)}</span>
      </div>
    ))}
    {m.apps.length > 5 && <button className="link" onClick={() => setMore(!more)}>{more ? 'Show fewer' : 'Show more'}</button>}
    {!m.nearly_full && rest}

    <section className="set">
      <Switch on={m.notify} set={on => setMemory(change, 'notify', on)}>Tell me when RAM is low</Switch>
      {m.notify && <>
        <div className="sl">
          <span key={step}>Under {levelName(m.levels[step])} free</span>
          <input type="range" min={0} max={m.levels.length - 1} value={step} aria-label="Low RAM level"
            aria-valuetext={`${levelName(m.levels[step])} free`}
            onChange={e => setMemory(change, 'under_mb', m.levels[Number(e.target.value)])} />
        </div>
        {history && <p>{wouldHaveTold(history, step)}</p>}
        <QuietRow view={view} change={change} />
      </>}
    </section>
    <section className="set">
      <div className="switch" role="group" aria-label="Icon in the taskbar">Icon in the taskbar
        <span className="faces">
          <button aria-pressed={!number} onClick={() => setMemory(change, 'icon', 'apps')}>
            <Pieces tall={iconPieces(m)} />Apps
          </button>
          <button aria-pressed={number} onClick={() => setMemory(change, 'icon', 'number')}><b aria-hidden="true">{iconNumber(m.free)}</b>Number</button>
        </span>
      </div>
      <Switch on={view.starts_with_windows} set={on => change(v => ({ ...v, starts_with_windows: on }), () => bridge.startWithWindows(on))}>Start with Windows</Switch>
    </section>
  </>;
}
