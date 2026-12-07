<script lang="ts">
  import CurveChart from './CurveChart.svelte';
  import Icon from './Icon.svelte';
  import ProfileEditor from './ProfileEditor.svelte';
  import TestPad from './TestPad.svelte';
  import { matchPreset, pausedUntil, presets, store } from '../lib/state.svelte';
  import type { Params } from '../lib/types';

  const s = $derived(store.settings!);
  const active = $derived(matchPreset(s.profile));
  const paused = $derived(pausedUntil(s));

  function set<K extends keyof Params>(key: K, value: Params[K]) {
    store.update((x) => (x.profile[key] = value));
  }

  function pick(id: string) {
    const p = presets.find((x) => x.id === id);
    if (p) store.update((x) => Object.assign(x.profile, p.params));
  }
</script>

<h1 class="page-title">Scrolling</h1>

<section class="card hero" aria-label="Glide">
  <svg class="logo" viewBox="0 0 56 56" aria-hidden="true">
    <rect width="56" height="56" rx="12" fill="var(--accent)" />
    <path d="M14 36c7-1.5 10.5-7 12-14S31 14 42 14" stroke="var(--on-accent)" stroke-width="4" fill="none" stroke-linecap="round" />
    <path d="M14 43h26" stroke="var(--on-accent)" stroke-width="4" stroke-linecap="round" opacity=".55" />
  </svg>
  <div class="about">
    <h2>Glide</h2>
    <p class="muted">
      Turns each wheel notch into a short, smooth glide, locked to your display's refresh. Touchpads, Ctrl + wheel
      zoom and admin windows are left alone.
    </p>
    <p class="tip"><Icon name="tray" size={14} />Closing this window keeps Glide in the tray. Click its icon for quick controls.</p>
  </div>
  <div class="power">
    <span class="muted">Enable Glide</span>
    <div class="row">
      <span>{s.enabled ? 'On' : paused ? `Paused until ${paused}` : 'Off'}</span>
      <button
        class="switch"
        role="switch"
        aria-checked={s.enabled}
        aria-label="Enable Glide"
        onclick={() => store.update((x) => (x.enabled = !x.enabled))}
      >
        <span></span>
      </button>
    </div>
  </div>
</section>

<div class="columns">
  <section>
    <h2 class="group-title">Feel</h2>
    <div class="stack">
      <div class="setting">
        <label class="text" for="preset">
          <span>Preset</span>
          <span class="desc">{active ? presets.find((p) => p.id === active)?.blurb : 'Your own mix. Pick a preset to start over.'}</span>
        </label>
        <select id="preset" class="field" value={active ?? 'custom'} onchange={(e) => pick(e.currentTarget.value)}>
          {#each presets as p (p.id)}
            <option value={p.id}>{p.name}</option>
          {/each}
          {#if !active}<option value="custom" disabled>Custom</option>{/if}
        </select>
      </div>
      <ProfileEditor params={s.profile} {set} />
    </div>
  </section>

  <section>
    <h2 class="group-title">Preview</h2>
    <div class="stack">
      <div class="setting column">
        <CurveChart params={s.profile} />
      </div>
      <TestPad />
    </div>
  </section>
</div>

<style>
  .hero {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 20px;
    flex-wrap: wrap;
    margin-bottom: 20px;
  }
  .columns > section {
    margin-bottom: 20px;
  }
  .logo {
    width: 64px;
    height: 64px;
    flex: none;
  }
  .about {
    flex: 1 1 300px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .about h2 {
    font: 600 20px/28px var(--font-display);
  }
  .about p {
    max-width: 520px;
  }
  .tip {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--muted);
  }
  .power {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
  }
  .power .muted {
    font-size: 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  select {
    width: 160px;
  }
  /* Same switch as Toggle.svelte, without the row. */
  .switch {
    position: relative;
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
