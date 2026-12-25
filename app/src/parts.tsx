import { useEffect, useRef, type CSSProperties, type ReactNode } from 'react';
import { bridge, type DataPage, type MemoryPage, type View } from './bridge';
import { size } from './words';

export const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** The icon's three pieces, drawn back to front. `tall` is how far each stands up, biggest app first. The shape is gauge.rs's. */
export const Pieces = ({ tall = [30, 15, 3] }: { tall?: number[] }) => (
  <svg className="logo" viewBox="0 4 100 80" aria-hidden="true">
    {[[1, 50, 26], [0, 25, 43], [2, 75, 43]].map(([i, x, y]) => {
      const up = tall[i] ?? 0, top = y - up + 10, deep = 13 + up;
      return <g key={i}>
        <path className="side" d={`M${x - 23.5} ${top}l23.5 15 23.5-15v${deep}l-23.5 15-23.5-15z`} />
        <path d={`M${x - 23.5} ${top}l23.5-15 23.5 15-23.5 15z`} />
      </g>;
    })}
  </svg>
);

/** A size that counts to its new value. The text it ends on is always the exact one. */
export function Count({ mb }: { mb: number }) {
  const el = useRef<HTMLElement>(null);
  const shown = useRef(mb);
  useEffect(() => {
    const from = shown.current, start = performance.now();
    let frame = 0;
    const put = (v: number) => { shown.current = v; if (el.current) el.current.textContent = size(v); };
    if (from === mb || calm() || document.hidden) { put(mb); return; }
    const step = (t: number) => {
      const k = Math.min(1, Math.max(0, (t - start) / 650));
      put(k < 1 ? from + (mb - from) * (1 - (1 - k) ** 4) : mb);
      if (k < 1) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    const end = setTimeout(() => { cancelAnimationFrame(frame); put(mb); }, 800);
    return () => { cancelAnimationFrame(frame); clearTimeout(end); };
  }, [mb]);
  return <b ref={el}>{size(mb)}</b>;
}

export function RamBar({ m, mark }: { m: MemoryPage; mark?: number }) {
  const used = m.total - m.free;
  return (
    <div className="ram" role="img" aria-label={`${size(used)} of ${size(m.total)} in use`}>
      <i style={{ width: `${(used / m.total) * 100}%` }} />
      {mark !== undefined && <span className="mark" style={{ left: `${(1 - mark / m.total) * 100}%` }} />}
    </div>
  );
}

export function Switch({ on, set, children }: { on: boolean; set: (on: boolean) => void; children: ReactNode }) {
  return <label className="switch">{children}<input className="sw" type="checkbox" role="switch" checked={on} onChange={e => set(e.target.checked)} /></label>;
}

export const order = (i: number) => ({ '--i': i }) as CSSProperties;

export type Change = (next: (v: View) => View, save: () => Promise<unknown>) => void;
export const setMemory = (change: Change, key: 'notify' | 'under_mb' | 'icon', value: boolean | number | string) =>
  change(v => {
    const memory = v.memory && { ...v.memory, [key]: value };
    return { ...v, memory: memory && { ...memory, low: memory.free < memory.under_mb } };
  }, () => bridge.set('memory', key, value));

export const setData = (change: Change, key: 'notify' | 'step_mb' | 'networks', value: DataPage[typeof key]) =>
  change(v => {
    const data = v.data && { ...v.data, [key]: value };
    return { ...v, data: data && { ...data, limited: { ...data.limited, ...data.networks } } };
  }, () => bridge.set('data', key, value));

/** A share of the biggest, or of the whole. */
export const Bar = ({ part }: { part: number }) => <i><i style={{ width: `${Math.min(100, part * 100)}%` }} /></i>;

export function QuietRow({ view, change }: { view: View; change: Change }) {
  if (!view.quiet_until) return null;
  const until = new Date(view.quiet_until).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  return (
    <p className="quiet">Quiet until {until}.
      <button className="link" onClick={() => change(v => ({ ...v, quiet_until: null }), () => bridge.quiet(0))}>Turn notices back on</button>
    </p>
  );
}
