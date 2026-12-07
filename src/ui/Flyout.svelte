<script lang="ts">
  // The tray flyout: what you reach for day to day. Everything else is in the settings window.
  import { onDestroy, onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import Icon from './components/Icon.svelte';
  import { api, demo, inTauri, message, toHost } from './lib/ipc';
  import { matchPreset, pausedUntil, presets, store } from './lib/state.svelte';
  import { setTheme } from './lib/theme';
  import type { Frame, Snapshot } from './lib/types';

  /** Frames further apart than this start a new glide. */
  const GAP_MS = 150;

  store.load();
  const s = $derived(store.settings);
  $effect(() => setTheme(s?.theme));

  const active = $derived(s ? matchPreset(s.profile) : null);
  const paused = $derived(s ? pausedUntil(s) : null);

  let snap = $state<Snapshot | null>(null);
  let glide = $state<Frame[]>([]);
  let lastSeq = 0;
  let timer: ReturnType<typeof setInterval>;
  let root: HTMLElement | undefined = $state();

  async function poll() {
    try {
      const t = await api.telemetry(lastSeq);
      let g = glide;
      for (const f of t.frames) {
        g = g.length && f.t_ms - g[g.length - 1].t_ms > GAP_MS ? [f] : [...g, f];
      }
      if (t.frames.length) lastSeq = t.frames[t.frames.length - 1].seq;
      glide = g;
      snap = t;
    } catch (e) {
      store.error = message(e);
    }
  }

  onMount(() => {
    poll();
    // Only poll while someone is looking at the flyout (on the website, it is always on show).
    timer = setInterval(() => (demo || document.hasFocus()) && poll(), 300);
    if (inTauri) listen('flyout-shown', poll);
    if (demo && root) {
      const el = root;
      new ResizeObserver(() => toHost({ height: Math.ceil(el.getBoundingClientRect().height) })).observe(el);
    }
    // Fit the window to the content, so the flyout never shows a scrollbar or a gap.
    if (inTauri && root) {
      const el = root;
      import('@tauri-apps/api/window').then(({ getCurrentWindow, LogicalSize }) => {
        const fit = () => getCurrentWindow().setSize(new LogicalSize(360, Math.ceil(el.getBoundingClientRect().height)));
        new ResizeObserver(fit).observe(el);
      });
    }
  });
  onDestroy(() => clearInterval(timer));

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') api.hideFlyout();
  }

  const app = $derived(snap?.app?.name || null);
  const rule = $derived(app && s ? s.apps[app] : undefined);
  const offHere = $derived(rule ? !rule.smooth : false);

  function toggleHere() {
    if (!app) return;
    store.update((x) => {
      const r = x.apps[app];
      if (r && !r.smooth) {
        if (Object.keys(r.profile).length) r.smooth = true;
        else delete x.apps[app];
      } else {
        x.apps[app] = { smooth: false, profile: r?.profile ?? {} };
      }
    });
  }

  async function pauseOrResume() {
    if (paused) store.update((x) => (x.enabled = true));
    else store.replace(await api.pause(60));
  }

  // The last glide as a speed sparkline.
  const W = 320;
  const H = 40;
  const spark = $derived.by(() => {
    if (glide.length < 2) return '';
    const t0 = glide[0].t_ms;
    const span = Math.max(glide[glide.length - 1].t_ms - t0, 1);
    const peak = Math.max(...glide.map((f) => Math.abs(f.vertical) + Math.abs(f.horizontal)), 1);
    return glide
      .map((f, i) => {
        const x = ((f.t_ms - t0) / span) * W;
        const y = H - 1 - ((Math.abs(f.vertical) + Math.abs(f.horizontal)) / peak) * (H - 4);
        return `${i ? 'L' : 'M'}${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join('');
  });
  const glideMs = $derived(glide.length > 1 ? Math.round(glide[glide.length - 1].t_ms - glide[0].t_ms) : 0);
</script>

<svelte:window onkeydown={onKey} />

<div class="flyout" bind:this={root}>
  {#if !s}
    <div class="body muted">{store.error ?? 'Starting Glide…'}</div>
  {:else}
    <div class="body">
      <div class="head">
        <svg class="logo" viewBox="0 0 56 56" aria-hidden="true">
          <rect width="56" height="56" rx="12" fill="var(--accent)" />
          <path d="M14 36c7-1.5 10.5-7 12-14S31 14 42 14" stroke="var(--on-accent)" stroke-width="4" fill="none" stroke-linecap="round" />
          <path d="M14 43h26" stroke="var(--on-accent)" stroke-width="4" stroke-linecap="round" opacity=".55" />
        </svg>
        <div class="title">
          <span class="strong">Smooth scrolling</span>
          <span class="desc">
            {#if s.enabled}On{#if snap?.refresh_hz}{` · ${snap.refresh_hz.toFixed(0)} Hz`}{/if}{:else if paused}Paused until {paused}{:else}Off{/if}
          </span>
        </div>
        <button
          class="switch"
          role="switch"
          aria-checked={s.enabled}
          aria-label="Smooth scrolling"
          onclick={() => store.update((x) => (x.enabled = !x.enabled))}
        >
          <span></span>
        </button>
      </div>

      <div class="tiles" role="group" aria-label="Presets">
        {#each presets as p (p.id)}
          <button class="tile" aria-pressed={active === p.id} title={p.blurb} onclick={() => store.update((x) => Object.assign(x.profile, p.params))}>
            {p.name}
          </button>
        {/each}
        <button class="tile" aria-pressed={!!paused} onclick={pauseOrResume}>
          {#if paused}Resume{:else}<Icon name="pause" size={14} />Pause 1 h{/if}
        </button>
      </div>

      <div class="app">
        {#if app}
          <div class="app-head">
            <span class="strong">Last scrolled: <span class="mono">{app}</span></span>
            <span class="desc">{offHere ? 'Off here' : rule && Object.keys(rule.profile).length ? 'Own feel' : 'Main settings'}</span>
          </div>
          <div class="app-actions">
            <button class="btn" onclick={toggleHere}>{offHere ? 'Turn on here' : 'Turn off here'}</button>
            <button class="btn" onclick={() => api.openMain('apps', app)}>Customize…</button>
          </div>
        {:else}
          <span class="desc">Scroll in any app, then come back here to switch Glide off there or give it its own feel.</span>
        {/if}
      </div>

      <div class="last">
        <div class="last-head desc">
          <span>Last glide</span>
          <span>{glide.length ? `${glide.length} frames · ${glideMs} ms` : 'None yet'}</span>
        </div>
        <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label="Scroll speed during the last glide">
          <path d="M0 {H - 0.5}H{W}" class="base" />
          {#if spark}<path d={spark} class="line" />{/if}
        </svg>
      </div>
    </div>

    <div class="foot">
      <button class="btn subtle" onclick={() => api.openMain()}><Icon name="settings" />Open Glide</button>
      <button class="btn subtle" onclick={() => api.quit()}>Quit Glide</button>
    </div>
  {/if}
</div>

<style>
  :global(html),
  :global(body) {
    background: var(--flyout);
    overflow: hidden;
  }
  .flyout {
    display: flex;
    flex-direction: column;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 16px 12px;
  }
  .strong {
    font-weight: 600;
  }
  .desc {
    font-size: 12px;
    line-height: 16px;
    color: var(--muted);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .logo {
    width: 32px;
    height: 32px;
    flex: none;
  }
  .title {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .tile {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 48px;
    border: 1px solid var(--card-line);
    border-radius: 6px;
    background: var(--card);
  }
  .tile:hover {
    background: var(--ctl-hover);
  }
  .tile[aria-pressed='true'] {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }
  .app {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    background: var(--card);
    border: 1px solid var(--card-line);
    border-radius: 6px;
  }
  .app-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }
  .app-actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .last-head {
    display: flex;
    justify-content: space-between;
    margin-bottom: 4px;
  }
  .last svg {
    display: block;
    width: 100%;
    height: 40px;
  }
  .base {
    stroke: var(--line);
  }
  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .foot {
    display: flex;
    justify-content: space-between;
    padding: 8px 12px;
    background: var(--flyout-foot);
    border-top: 1px solid var(--card-line);
  }
  /* Same switch as Toggle.svelte, without the row. */
  .switch {
    position: relative;
    flex: none;
    width: 40px;
    height: 20px;
    border-radius: 10px;
    border: 1px solid var(--switch-off);
    background: transparent;
    padding: 0;
  }
  .switch span {
    position: absolute;
    top: 3px;
    left: 4px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--switch-off);
  }
  .switch[aria-checked='true'] {
    background: var(--accent);
    border-color: var(--accent);
  }
  .switch[aria-checked='true'] span {
    background: var(--on-accent);
    transform: translateX(19px);
  }
</style>
