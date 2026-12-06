<script lang="ts">
  import CurveChart from './CurveChart.svelte';
  import ProfileEditor from './ProfileEditor.svelte';
  import TestPad from './TestPad.svelte';
  import { matchPreset, presets, store } from '../lib/state.svelte';
  import type { Params } from '../lib/types';

  const s = $derived(store.settings!);
  const active = $derived(matchPreset(s.profile));

  function set<K extends keyof Params>(key: K, value: Params[K]) {
    store.update((x) => (x.profile[key] = value));
  }
</script>

<div class="stack">
  <section class="card">
    <h2>Start from a feel</h2>
    <p>Pick one, then adjust anything below. You can always come back.</p>
    <div class="presets" role="radiogroup" aria-label="Presets">
      {#each presets as p (p.id)}
        <button
          role="radio"
          aria-checked={active === p.id}
          class="preset"
          onclick={() => store.update((x) => Object.assign(x.profile, p.params))}
        >
          <b>{p.name}</b>
          <span>{p.blurb}</span>
        </button>
      {/each}
    </div>
  </section>

  <div class="grid-2">
    <section class="card">
      <h2>Scrolling</h2>
      <p>Used everywhere, unless an app has its own settings.</p>
      <ProfileEditor params={s.profile} {set} />
    </section>

    <div class="stack">
      <section class="card">
        <h2>What it feels like</h2>
        <p>Scroll speed over time, calculated by the same engine that does the scrolling.</p>
        <CurveChart params={s.profile} />
      </section>
      <section class="card">
        <h2>Try it</h2>
        <p>Scroll in this box with your mouse wheel.</p>
        <TestPad />
      </section>
    </div>
  </div>
</div>

<style>
  .presets {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 10px;
  }
  .preset {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    text-align: left;
    padding: 12px 14px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: var(--panel);
    cursor: pointer;
  }
  .preset span {
    font-size: 13px;
    color: var(--muted);
  }
  .preset:hover {
    border-color: var(--accent);
  }
  .preset[aria-checked='true'] {
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
</style>
