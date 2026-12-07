import { invoke } from '@tauri-apps/api/core';
import type { AppInfo, Boot, Params, Sample, Settings, Snapshot } from './types';

/** True inside the desktop app; false when the UI is opened in a plain browser (`npm run dev`). */
export const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** The website's live demo (`?demo`): the browser build, embedded in glide.zaheds.com. */
export const demo = !inTauri && typeof window !== 'undefined' && new URLSearchParams(location.search).has('demo');

/** Tell the page embedding the demo something (same origin only). */
export function toHost(msg: Record<string, unknown>) {
  if (demo && window.parent !== window) window.parent.postMessage({ glide: true, ...msg }, location.origin);
}

/** Listen to the page embedding the demo. */
export function fromHost(handle: (msg: Record<string, any>) => void) {
  if (!demo) return;
  window.addEventListener('message', (e) => {
    if (e.origin === location.origin && e.source === window.parent && e.data?.glide) handle(e.data);
  });
}

export const api = {
  boot: () => call<Boot>('boot'),
  save: (settings: Settings) => call<Settings>('save_settings', { settings }),
  reset: () => call<Settings>('reset_settings'),
  importFrom: (path: string) => call<Settings>('import_settings', { path }),
  exportTo: (path: string) => call<void>('export_settings', { path }),
  simulate: (params: Params, impulses: [number, number][], hz: number, until: number) =>
    call<Sample[]>('simulate', { params, impulses, hz, until }),
  telemetry: (after: number) => call<Snapshot>('telemetry', { after }),
  runningApps: () => call<AppInfo[]>('running_apps'),
  pause: (minutes: number) => call<Settings>('pause', { minutes }),
  openMain: (page?: string, appName?: string) => call<void>('open_main', { page, appName }),
  hideFlyout: () => call<void>('hide_flyout'),
  quit: () => call<void>('quit'),
};

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) return invoke<T>(cmd, args);
  const { mock } = await import('./mock');
  return mock(cmd, args) as T;
}

/** Turn a Tauri command rejection into a sentence for the user. */
export function message(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  return 'Something went wrong.';
}
