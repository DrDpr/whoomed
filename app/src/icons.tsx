import { useEffect, useState, type CSSProperties } from 'react';
import { bridge } from './bridge';

const SIZE = 48;
const known = new Map<string, Promise<string | null>>();

/** The app's own icon as an image address, asked for once per window. */
function load(exe: string): Promise<string | null> {
  let p = known.get(exe);
  if (!p) {
    p = bridge.icon(exe).then(px => {
      if (px.byteLength !== SIZE * SIZE * 4) return null;
      const c = document.createElement('canvas');
      c.width = c.height = SIZE;
      c.getContext('2d')?.putImageData(new ImageData(new Uint8ClampedArray(px), SIZE), 0, 0);
      return c.toDataURL();
    }).catch(() => null);
    known.set(exe, p);
  }
  return p;
}

export function AppIcon({ exe, name }: { exe: string; name: string }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => { let on = true; void load(exe).then(s => { if (on) setSrc(s); }); return () => { on = false; }; }, [exe]);
  return src ? <img className="ico" src={src} alt="" draggable={false} /> : <span className="ico none" aria-hidden="true">{name.replace(/^\W+/, '').charAt(0)}</span>;
}

/** Copies past this many aren't drawn; the text beside it has the real count. */
export const MOST = 6;

/** One copy per open process. Each slot is always there, so a copy can spring in and shrink out. */
export function IconStack({ exe, name, n }: { exe: string; name: string; n: number }) {
  return (
    <span className="stack" aria-hidden="true">
      {Array.from({ length: MOST }, (_, i) => (
        <span key={i} className={i < n ? 'on' : ''} style={{ '--k': i, zIndex: MOST - i } as CSSProperties}><AppIcon exe={exe} name={name} /></span>
      ))}
    </span>
  );
}
