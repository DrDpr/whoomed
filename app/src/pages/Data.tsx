import { useEffect, useState } from 'react';
import { bridge, type DataHistory, type DataPage, type View } from '../bridge';
import { AppIcon } from '../icons';
import { Bar, Count, QuietRow, Switch, order, setData, type Change } from '../parts';
import { MB, countedSince, dataLead, size, used } from '../words';

const RANGES = [[1, 'Today'], [7, '7 days'], [30, '30 days']] as const;

export function Data({ d, view, change }: { d: DataPage; view: View; change: Change }) {
  const [history, setHistory] = useState<DataHistory | null>(null);
  const [at, setAt] = useState(0);
  useEffect(() => {
    const get = () => void bridge.dataHistory().then(setHistory, () => undefined);
    get();
    const every = setInterval(() => { if (!document.hidden) get(); }, 60000);
    return () => clearInterval(every);
  }, []);
  const range = history?.ranges[at];
  const nets = at === 0 ? d.today : range?.nets ?? [];
  const began = history && countedSince(history, RANGES[at][0]);
  const total = used(nets);
  return <>
    <h1 className="big"><Count mb={total} /><small>used</small></h1>
    <p className="lead">{dataLead(nets)}{began && ` ${began}`}</p>
    <div className="tabs" role="group" aria-label="Show">
      {RANGES.map(([, name], i) => <button key={name} aria-pressed={at === i} onClick={() => setAt(i)}>{name}</button>)}
    </div>

    {nets.length > 1 && <>
      <h2>Networks</h2>
      {nets.map((n, i) => (
        <div className="app" key={`${at}${n.name}`} style={order(i)}>
          <div>{n.name}</div><Bar part={(n.down + n.up) / MB / Math.max(0.001, total)} /><span>{size((n.down + n.up) / MB)}</span>
        </div>
      ))}
    </>}

    <h2>Busiest while data was moving</h2>
    {range?.apps.map((a, i) => (
      <div className="app icon1" key={`${at}${a.exe}`} style={order(i)}>
        <AppIcon exe={a.exe} name={a.name} />
        <div>{a.name}<small>busy in {a.n} of {range.bursts} {range.bursts === 1 ? 'burst' : 'bursts'}</small></div>
        <Bar part={a.n / range.bursts} />
        <span>{Math.round((a.n / range.bursts) * 100)}%</span>
      </div>
    ))}
    {range && (range.apps.length
      ? <p className="fine">These are the likely ones. Windows only gives exact numbers per app to an administrator.</p>
      : <p className="none-yet">No big downloads in this time.</p>)}

    <section className="set">
      <Switch on={d.notify} set={on => setData(change, 'notify', on)}>Tell me as data adds up</Switch>
      {d.notify && <>
        <div className="sl">
          <span key={d.step_mb}>Every {size(d.step_mb)}</span>
          <input type="range" min={100} max={1000} step={50} value={d.step_mb} aria-label="Data notice step"
            aria-valuetext={`Every ${d.step_mb} MB`} onChange={e => setData(change, 'step_mb', Number(e.target.value))} />
        </div>
        {Object.keys(d.limited).length > 0 && <>
          <h2>Only on networks with limited data</h2>
          {Object.entries(d.limited).map(([name, on]) => (
            <Switch key={name} on={on} set={v => setData(change, 'networks', { ...d.networks, [name]: v })}>{name}</Switch>
          ))}
        </>}
        <QuietRow view={view} change={change} />
      </>}
    </section>
  </>;
}
