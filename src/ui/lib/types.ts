// Mirrors glide-core's serde types. Keep in sync with crates/glide-core/src.

export type Model = 'inertia' | 'fluid';
export type Granularity = 'precise' | 'coarse' | 'notch';

export interface Params {
  step: number;
  duration_ms: number;
  model: Model;
  accel_max: number;
  accel_start: number;
  accel_full: number;
  granularity: Granularity;
  reverse: boolean;
  smooth_horizontal: boolean;
  shift_horizontal: boolean;
  click_to_stop: boolean;
}

export type ProfilePatch = Partial<Params>;

export interface AppRule {
  smooth: boolean;
  profile: ProfilePatch;
}

export type Theme = 'system' | 'light' | 'dark';

export interface Settings {
  version: number;
  enabled: boolean;
  start_minimized: boolean;
  autostart: boolean;
  touchpad_passthrough: boolean;
  passthrough_zoom: boolean;
  stop_on_window_change: boolean;
  bypass_key: number;
  only_listed: boolean;
  profile: Params;
  apps: Record<string, AppRule>;
  theme: Theme;
  /** While paused from the tray: when smoothing switches back on (Unix seconds). */
  resume_at?: number | null;
}

export type LoadOutcome =
  | { kind: 'fresh' }
  | { kind: 'loaded' }
  | { kind: 'migrated' }
  | { kind: 'recovered'; detail: string };

export interface Boot {
  settings: Settings;
  defaults: Params;
  load: LoadOutcome;
  runtime_error: string | null;
  settings_path: string;
  version: string;
  platform_supported: boolean;
}

export interface Sample {
  t: number;
  speed: number;
  distance: number;
}

export type Route =
  | 'smoothed'
  | 'touchpad'
  | 'bypassed'
  | 'excluded'
  | 'zoom'
  | 'foreign'
  | 'elevated'
  | 'disabled';

export interface Frame {
  seq: number;
  t_ms: number;
  dt_ms: number;
  vertical: number;
  horizontal: number;
  remaining: number;
}

export interface Snapshot {
  running: boolean;
  routes: [Route, number][];
  frames: Frame[];
  refresh_hz: number;
  pacing: 'idle' | 'vsync' | 'timer';
  hook_reinstalls: number;
  app: { name: string; custom: boolean } | null;
  uptime_ms: number;
}

export interface AppInfo {
  app: string;
  title: string;
  path: string;
}
