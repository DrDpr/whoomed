import { useState } from 'react';
import { bridge, type Held, type MemoryPage } from '../bridge';
import { AppIcon } from '../icons';
import { Shade, order } from '../parts';
import { heldTitle, shared, size, turnedOff } from '../words';

const Fold = ({ open, toggle, children }: { open: boolean; toggle: () => void; children: string }) => (
  <button className="fold" aria-expanded={open} onClick={toggle}><span>{children}</span><svg viewBox="0 0 14 14" aria-hidden="true"><path d="M2 5l5 5 5-5" /></svg></button>
);

function Holders({ held, m }: { held: Held[]; m: MemoryPage }) {
  const [picked, pick] = useState<boolean | null>(null);
  const open = picked ?? m.nearly_full;
  return (
    <div className="held">
      <Fold open={open} toggle={() => pick(!open)}>{heldTitle(held)}</Fold>
      {open && <>
        {held.map((h, i) => (
          <div className="hrow" key={h.name} style={order(i)}>
            <AppIcon exe={h.exe} name={h.name} />
            <div>{h.name}<small>Reserves {size(h.reserved)}, uses {size(h.ram)} of RAM.{h.how === 'itself' && ` ${turnedOff.itself}`}</small></div>
            {h.how !== 'itself' && <button onClick={() => void bridge.openStartup(h.how === 'service')}>{turnedOff[h.how]}</button>}
          </div>
        ))}
        <p>Check what an app does before you stop it from starting. Some run fans, lights or backups.</p>
        <p>Apps have reserved {size(m.reserved)} of {size(m.reserve_limit)}. When that fills up, new apps may fail to open, even with RAM free.</p>
      </>}
    </div>
  );
}

/** Everything in use that closing an app doesn't give back. Closed until it is the thing to look at. */
export function Rest({ m, held, bare }: { m: MemoryPage; held: Held[]; bare: boolean }) {
  const [picked, pick] = useState<boolean | null>(null);
  const fresh = m.minutes_up < 30;
  const open = picked ?? (bare || fresh || m.nearly_full);
  return (
    <section className="rest">
      <Fold open={open} toggle={() => pick(!open)}>{`The other ${size(m.windows + shared(m))} in use`}</Fold>
      {open && <div className="in">
        <div className="two">
          <div><Shade s={26} /><span>Windows and background</span><b>{size(m.windows)}</b><small>{fresh ? 'Settles after a few minutes' : 'Stays until you restart'}</small></div>
          <div><Shade s={52} /><span>Shared and graphics</span><b>{size(shared(m))}</b><small>May shrink as apps close</small></div>
        </div>
        {held.length > 0 && <Holders held={held} m={m} />}
      </div>}
    </section>
  );
}
