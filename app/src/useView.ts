import { useCallback, useEffect, useRef, useState } from 'react';
import { bridge, type View } from './bridge';

/** The latest reading, taken again every 3 seconds while the page is on screen. */
export function useView() {
  const [view, setView] = useState<View | null>(null);
  const asked = useRef(0);
  const refresh = useCallback(async () => {
    const mine = ++asked.current;
    const v = await bridge.view().catch(() => null);
    if (v && mine === asked.current) setView(v); // a slow answer never replaces a newer one
  }, []);
  useEffect(() => {
    const first = setTimeout(refresh, 0);
    const every = setInterval(() => { if (!document.hidden) void refresh(); }, 3000);
    return () => { clearTimeout(first); clearInterval(every); };
  }, [refresh]);
  /** Shows a change at once, saves it, then reads back what was really saved. */
  const change = useCallback((next: (v: View) => View, save: () => Promise<unknown>) => {
    asked.current++;
    setView(v => v && next(v));
    void save().catch(() => undefined).then(refresh);
  }, [refresh]);
  return { view, change };
}
