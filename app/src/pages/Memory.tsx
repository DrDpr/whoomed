import { useEffect, useState } from 'react';
import { bridge, type MemoryHistory, type MemoryPage, type View } from '../bridge';
import { IconStack } from '../icons';
import { Bar, Count, Pieces, QuietRow, RamBar, Switch, order, setMemory, type Change } from '../parts';
import { iconNumber, iconPieces, levelName, memoryLead, nearest, processes, size, wouldHaveTold } from '../words';

export function Memory({ m, view, change }: { m: MemoryPage; view: View; change: Change }) {
  const [history, setHistory] = useState<MemoryHistory | null>(null);
  const [more, setMore] = useState(false);
  useEffect(() => { bridge.memoryHistory().then(setHistory, () => undefined); }, []);
  const number = m.icon === 'number';
  const step = nearest(m.levels, m.under_mb);
  return <>
    <h1 className="big"><Count mb={m.free} /><small>of RAM free</small></h1>
    <p className="lead">{memoryLead(m)}</p>
    <RamBar m={m} mark={m.notify ? m.under_mb : undefined} />
    <div className="ends"><span>{size(m.total - m.free)} in use</span><span>{size(m.total)}</span></div>

    <h2>Biggest apps</h2>
    {m.apps.slice(0, more ? 12 : 5).map((a, i) => (
      <div className="app icons" key={a.exe} style={order(i)}>
        <IconStack exe={a.exe} name={a.name} n={a.n} />
        <div>{a.name}<small>{processes(a.n)}</small></div>
        <Bar part={a.ram / Math.max(1, m.apps[0].ram)} />
        <span>{size(a.ram)}</span>
      </div>
    ))}
    <button className="link" onClick={() => setMore(!more)}>{more ? 'Show fewer' : 'Show more'}</button>
    <p className="fine">Windows, drivers and memory that apps share take up the rest.</p>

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
