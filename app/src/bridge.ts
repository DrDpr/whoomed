// The app's own commands. In a plain browser (npm run dev) a demo answers instead, so the UI can be worked on alone.
import { invoke, isTauri } from '@tauri-apps/api/core';
import { demo } from './demo';

export type PageId = 'memory' | 'data' | 'apps';
export const PAGES: PageId[] = ['memory', 'data', 'apps'];
export interface Summary { id: PageId; title: string; value: string; alert: boolean }
export interface AppUse { name: string; exe: string; n: number; ram: number }
/** An app that starts with Windows and reserves far more than it uses. `how` is where that is turned off. */
export interface Held { name: string; exe: string; ram: number; reserved: number; how: 'service' | 'startup' | 'itself' }
/** `apps` is what can be closed, each with its helpers. `installed` is the RAM that was bought. */
export interface MemoryPage {
  total: number; free: number; reserved: number; reserve_limit: number;
  low: boolean; nearly_full: boolean; apps: AppUse[]; apps_total: number; windows: number; held: Held[];
  installed: number | null; minutes_up: number;
  notify: boolean; under_mb: number; levels: number[]; icon: string;
}
/** Bytes. */
export interface NetUse { name: string; down: number; up: number }
/** `limited` is what applies now; `networks` only holds what was set by hand. */
export interface DataPage {
  net: string | null; kbps: number; today: NetUse[]; limited: Record<string, boolean>;
  notify: boolean; step_mb: number; networks: Record<string, boolean>;
}
export interface DataRange { nets: NetUse[]; bursts: number; apps: { name: string; exe: string; n: number }[] }
/** `ranges` is today, 7 days, 30 days. */
export interface DataHistory { since: string | null; ranges: DataRange[] }
export type EventKind = 'crash' | 'freeze' | 'window';
export interface EventRow { kind: EventKind; name: string; opened: string | null; count: number; times: string[] }
export interface AppsPage { since: string | null; crashes: number; freezes: number; rows: EventRow[] }
export interface View {
  watchers: Summary[]; memory: MemoryPage | null; data: DataPage | null; apps: AppsPage | null;
  quiet_until: string | null; starts_with_windows: boolean;
}
export interface MemoryHistory { days: number; hours: number; counts: number[]; /** Names that held memory for most of the last day. */ held: string[] }

const call = <T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> =>
  isTauri() ? invoke<T>(cmd, args) : (demo(cmd, args) as Promise<T>);

export const bridge = {
  view: () => call<View>('view'),
  memoryHistory: () => call<MemoryHistory>('history', { id: 'memory' }),
  dataHistory: () => call<DataHistory>('history', { id: 'data' }),
  icon: (name: string) => call<ArrayBuffer>('icon', { name }),
  set: (id: PageId, key: string, value: unknown) => call<void>('set', { id, key, value }),
  startWithWindows: (on: boolean) => call<void>('start_with_windows', { on }),
  quiet: (minutes: number) => call<void>('quiet', { minutes }),
  open: (page: PageId) => call<void>('open_window', { page }),
  openStartup: (services: boolean) => call<void>('open_startup', { services }),
  ready: (height?: number) => call<void>('ready', { height: height ?? null }),
  close: () => call<void>('close'),
  minimize: () => call<void>('minimize'),
};
