// Browser-only stand-in for the Rust backend, so the UI can be built and reviewed with
// `npm run dev` on any OS. The desktop app never loads this file.
import { version } from '../../../package.json';
import { demo, toHost } from './ipc';
import type { Boot, Params, Sample, Settings, Snapshot } from './types';

// The website embeds the settings window and the flyout as two frames. Like the real app,
// they share one set of settings: every change is broadcast to the other frame.
const channel = typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel('glide-mock');
let onShared: ((s: Settings) => void) | null = null;
if (channel) {
  channel.onmessage = (e) => {
    settings = e.data;
    onShared?.(structuredClone(settings));
  };
}

/** Called with settings changed by another frame (the in-browser "settings-changed" event). */
export function subscribe(cb: (s: Settings) => void) {
  onShared = cb;
}

function share(): Settings {
  channel?.postMessage(settings);
  return structuredClone(settings);
}

const defaults: Params = {
  step: 120,
  duration_ms: 320,
  model: 'inertia',
  accel_max: 3,
  accel_start: 8,
  accel_full: 40,
  granularity: 'precise',
  reverse: false,
  smooth_horizontal: true,
  shift_horizontal: true,
  click_to_stop: true,
};

let settings: Settings = {
  version: 2,
  enabled: true,
  start_minimized: true,
  autostart: false,
  touchpad_passthrough: true,
  passthrough_zoom: true,
  stop_on_window_change: true,
  bypass_key: 0x12,
  only_listed: false,
  profile: { ...defaults },
  apps: {
    chrome: { smooth: true, profile: { step: 160 } },
    valorant: { smooth: false, profile: {} },
  },
  theme: 'system',
  resume_at: null,
};

let seq = 0;

/** Same maths as glide-core's engine (physics.rs + accel.rs), kept deliberately small. */
function simulate(p: Params, impulses: [number, number][], hz: number, until: number): Sample[] {
  const dt = 1 / hz;
  const settle = p.duration_ms / 1000;
  const floor = (0.5 * p.step) / settle;
  let remaining = 0, velocity = 0, dist = 0, t = 0, last = -1, rate = 0, dir = 0;
  const out: Sample[] = [{ t: 0, speed: 0, distance: 0 }];
  let i = 0;
  while (t < until) {
    while (i < impulses.length && impulses[i][0] <= t) {
      const [ti, d] = impulses[i++];
      const n = d / 120;
      if (last >= 0 && ti - last <= 0.35 && Math.sign(n) === dir) {
        const inst = Math.abs(n) / Math.max(ti - last, 0.004);
        rate = rate === 0 ? inst : rate + 0.5 * (inst - rate);
      } else rate = 0;
      last = ti;
      dir = Math.sign(n);
      const x = Math.min(Math.max((rate - p.accel_start) / Math.max(p.accel_full - p.accel_start, 1e-6), 0), 1);
      const mult = p.accel_max <= 1 ? 1 : 1 + (p.accel_max - 1) * x * x * (3 - 2 * x);
      remaining += (p.reverse ? -1 : 1) * n * p.step * mult;
    }
    t += dt;
    let step = 0;
    if (remaining !== 0) {
      const sgn = Math.sign(remaining);
      if (p.model === 'inertia') {
        step = remaining * (1 - Math.exp((-dt * 3) / settle));
      } else {
        const w = 4.7438649 / settle;
        const x0 = -remaining, c = velocity + w * x0, decay = Math.exp(-w * dt);
        const x1 = (x0 + c * dt) * decay;
        velocity = (velocity - w * c * dt) * decay;
        step = x1 - x0;
      }
      if (Math.sign(step) !== sgn) step = 0;
      const fl = Math.min(floor * dt, Math.abs(remaining));
      if (Math.abs(step) < fl) step = fl * sgn;
      if (Math.abs(step) >= Math.abs(remaining)) step = remaining;
      remaining -= step;
      if (Math.abs(remaining) <= 0.5) {
        step += remaining;
        remaining = 0;
        velocity = 0;
      }
    }
    dist += step / 120;
    out.push({ t, speed: step / 120 / dt, distance: dist });
  }
  return out;
}

let lastGlide = -1;

/** Every 3 s, one made-up glide: two quick notches at 144 Hz, easing out like Balanced. */
function fakeGlide(start: number) {
  const frames = [];
  for (let k = 0; k * 6.94 < 520; k++) {
    const t = k * 6.94;
    const speed = 42 * Math.exp(-t / 75) + (t > 70 ? 34 * Math.exp(-(t - 70) / 85) : 0);
    seq++;
    frames.push({ seq, t_ms: start + t, dt_ms: 6.94, vertical: -Math.max(1, Math.round(speed)), horizontal: 0, remaining: 0 });
  }
  return frames;
}

function fakeTelemetry(): Snapshot {
  const now = performance.now();
  const cycle = Math.floor(now / 3000);
  // The glide has just finished, so the Live monitor never draws frames from the future.
  const frames = cycle !== lastGlide ? fakeGlide(now - 520) : [];
  lastGlide = cycle;
  const phase = (now / 1000) % 3;
  return {
    running: false,
    routes: [['smoothed', 1820], ['touchpad', 312], ['bypassed', 4], ['excluded', 37], ['zoom', 9], ['foreign', 0], ['elevated', 2], ['disabled', 0]],
    frames,
    refresh_hz: 144,
    pacing: phase < 0.6 ? 'vsync' : 'idle',
    hook_reinstalls: 0,
    app: { name: 'chrome', custom: true },
    uptime_ms: now,
  };
}

export function mock(cmd: string, args: Record<string, any> = {}): unknown {
  switch (cmd) {
    case 'boot': {
      const b: Boot = {
        settings: structuredClone(settings),
        defaults,
        load: { kind: 'loaded' },
        runtime_error: null,
        settings_path: '%APPDATA%\\Glide\\settings.json',
        version,
        platform_supported: false,
      };
      return b;
    }
    case 'save_settings':
      settings = structuredClone(args.settings);
      if (settings.enabled) settings.resume_at = null;
      return share();
    case 'pause':
      settings = { ...settings, enabled: false, resume_at: Math.floor(Date.now() / 1000) + args.minutes * 60 };
      return share();
    case 'open_main':
      if (demo) toHost({ open: true, page: args.page ?? null, app: args.appName ?? null });
      else if (location.hash === '#flyout') location.hash = '';
      return undefined;
    case 'reset_settings':
      settings = { ...settings, profile: { ...defaults }, apps: {}, theme: 'system', enabled: true, resume_at: null };
      return share();
    case 'simulate':
      return simulate(args.params, args.impulses, args.hz, args.until);
    case 'telemetry':
      return fakeTelemetry();
    case 'running_apps':
      return [
        { app: 'chrome', title: 'Google Chrome', path: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe' },
        { app: 'code', title: 'Visual Studio Code', path: 'C:\\Users\\me\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe' },
        { app: 'excel', title: 'Book1 - Excel', path: 'C:\\Program Files\\Microsoft Office\\root\\Office16\\EXCEL.EXE' },
        { app: 'discord', title: 'Discord', path: 'C:\\Users\\me\\AppData\\Local\\Discord\\app-1.0\\Discord.exe' },
      ];
    default:
      return undefined;
  }
}
