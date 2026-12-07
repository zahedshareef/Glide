import { listen } from '@tauri-apps/api/event';
import { api, inTauri, message } from './ipc';
import type { Boot, Params, Settings } from './types';

export interface Preset {
  id: string;
  name: string;
  blurb: string;
  params: Partial<Params>;
}

export const presets: Preset[] = [
  { id: 'crisp', name: 'Crisp', blurb: 'Barely-there smoothing. Feels native, just cleaner.', params: { step: 120, duration_ms: 170, model: 'inertia', accel_max: 1.5 } },
  { id: 'balanced', name: 'Balanced', blurb: 'The default. Smooth, quick, and predictable.', params: { step: 120, duration_ms: 320, model: 'inertia', accel_max: 3 } },
  { id: 'silk', name: 'Silk', blurb: 'Eases in and out. Long, soft glides for reading.', params: { step: 120, duration_ms: 480, model: 'fluid', accel_max: 3 } },
  { id: 'precise', name: 'Precise', blurb: 'Half the distance per notch, no speed boost. Fine control.', params: { step: 60, duration_ms: 220, model: 'inertia', accel_max: 1 } },
  { id: 'express', name: 'Express', blurb: 'Covers long pages fast. Big notches, strong boost.', params: { step: 240, duration_ms: 360, model: 'inertia', accel_max: 5 } },
];

export function matchPreset(p: Params): string | null {
  for (const preset of presets) {
    const keys = Object.keys(preset.params) as (keyof Params)[];
    if (keys.every((k) => p[k] === preset.params[k])) return preset.id;
  }
  return null;
}

/** Lines moved per notch, using Windows' default of 3 lines per 120 units. */
export const linesPerNotch = (step: number) => step / 40;

/** "Paused until 3:40 PM", or null when not paused. */
export function pausedUntil(s: Settings): string | null {
  if (s.enabled || !s.resume_at) return null;
  return new Date(s.resume_at * 1000).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
}

export type Page = 'scrolling' | 'apps' | 'live' | 'general';

class AppStore {
  boot = $state<Boot | null>(null);
  settings = $state<Settings | null>(null);
  error = $state<string | null>(null);
  saving = $state(false);
  savedAt = $state(0);
  /** Set by the tray flyout's "Customize…": the per-app rule to open. */
  focusApp = $state<string | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;

  async load() {
    try {
      const b = await api.boot();
      this.boot = b;
      this.settings = b.settings;
      // The tray menu, the flyout and the other window change settings too; never hold a stale copy.
      if (inTauri) {
        await listen<Settings>('settings-changed', (e) => {
          if (!this.#timer) this.settings = e.payload;
        });
      } else {
        const { subscribe } = await import('./mock');
        subscribe((s) => {
          if (!this.#timer) this.settings = s;
        });
      }
    } catch (e) {
      this.error = message(e);
    }
  }

  /** Change settings locally and push them to the engine shortly after (live preview). */
  update(mutate: (s: Settings) => void) {
    if (!this.settings) return;
    mutate(this.settings);
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.flush(), 120);
  }

  async flush() {
    this.#timer = undefined;
    if (!this.settings) return;
    this.saving = true;
    try {
      const snapshot = $state.snapshot(this.settings) as Settings;
      await api.save(snapshot);
      this.error = null;
      this.savedAt = Date.now();
    } catch (e) {
      this.error = message(e);
    } finally {
      this.saving = false;
    }
  }

  replace(s: Settings) {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.settings = s;
    this.savedAt = Date.now();
  }
}

export const store = new AppStore();
