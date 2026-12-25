import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { PAGES, bridge, type PageId, type Summary } from './bridge';
import { Apps } from './pages/Apps';
import { Data } from './pages/Data';
import { Memory } from './pages/Memory';
import { Pieces, calm } from './parts';
import { useView } from './useView';

/** The page is the address's hash, so a notice or the tray panel can point an open window at one. */
const fromHash = (): PageId => PAGES.find(p => `#${p}` === location.hash) ?? 'memory';

function Nav({ watchers, page }: { watchers: Summary[]; page: PageId }) {
  const nav = useRef<HTMLElement>(null), pill = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const place = () => {
      const b = nav.current?.querySelector<HTMLElement>('[aria-current]'), p = pill.current;
      if (b && p) Object.assign(p.style, { width: `${b.offsetWidth}px`, height: `${b.offsetHeight}px`, transform: `translate(${b.offsetLeft}px,${b.offsetTop}px)` });
    };
    place();
    const seen = new ResizeObserver(place);
    if (nav.current) seen.observe(nav.current);
    return () => seen.disconnect();
  }, [page]);
  return (
    <nav ref={nav} aria-label="Watchers">
      <span className="pill" ref={pill} />
      {watchers.map(w => (
        <button key={w.id} aria-current={w.id === page ? 'page' : undefined} onClick={() => { location.hash = w.id; }}>
          <b>{w.title}</b><small className={w.alert ? 'low' : ''}>{w.value}</small>
        </button>
      ))}
    </nav>
  );
}

export function Window() {
  const { view, change } = useView();
  const [page, setPage] = useState(fromHash);
  const [leaving, setLeaving] = useState(false);
  const shown = useRef(false);
  const loaded = view !== null;
  useEffect(() => { if (loaded && !shown.current) { shown.current = true; void bridge.ready(); } }, [loaded]);
  useEffect(() => {
    const go = () => setPage(fromHash());
    addEventListener('hashchange', go);
    return () => removeEventListener('hashchange', go);
  }, []);
  const close = () => { setLeaving(true); setTimeout(() => void bridge.close(), calm() ? 0 : 130); };
  const m = page === 'memory' ? view?.memory : null;

  return (
    <div className={`win ${leaving ? 'bye' : ''}`}>
      <div className="bar" data-tauri-drag-region>
        <Pieces /><span data-tauri-drag-region>Whoomed</span>
        <button className="x min" aria-label="Minimize" onClick={() => void bridge.minimize()}>&#x2013;</button>
        <button className="x" aria-label="Close window" onClick={close}>&#x2715;</button>
      </div>
      {view && <Nav watchers={view.watchers} page={page} />}
      {view && (
        <main key={page} className={`page ${m && (m.low || m.nearly_full) ? 'alert' : ''} ${m?.low ? 'isLow' : ''}`}>
          {m && <Memory m={m} view={view} change={change} />}
          {page === 'data' && view.data && <Data d={view.data} view={view} change={change} />}
          {page === 'apps' && view.apps && <Apps a={view.apps} />}
        </main>
      )}
    </div>
  );
}
