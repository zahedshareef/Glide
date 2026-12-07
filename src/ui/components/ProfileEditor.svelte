<script lang="ts">
  import Icon from './Icon.svelte';
  import Segmented from './Segmented.svelte';
  import Slider from './Slider.svelte';
  import Toggle from './Toggle.svelte';
  import { linesPerNotch } from '../lib/state.svelte';
  import type { Params, ProfilePatch } from '../lib/types';

  interface Props {
    /** The values in effect. */
    params: Params;
    /** Per-app mode: which fields this app overrides. Omit for the global profile. */
    patch?: ProfilePatch;
    set: <K extends keyof Params>(key: K, value: Params[K]) => void;
    reset?: (key: keyof Params) => void;
    compact?: boolean;
  }
  let { params, patch, set, reset, compact = false }: Props = $props();

  const perApp = $derived(patch !== undefined);
  const inherited = (k: keyof Params) => perApp && patch![k] === undefined;
  const resetFor = (k: keyof Params) => (perApp && reset ? () => reset(k) : undefined);

  const pct = (v: number) => `${Math.round((v / 120) * 100)}%`;
  const lines = (v: number) => {
    const l = linesPerNotch(v);
    return `${pct(v)} · about ${Number.isInteger(l) ? l : l.toFixed(1)} line${l === 1 ? '' : 's'}`;
  };
  const boost = (v: number) => (v <= 1 ? 'Off' : `up to ×${v.toFixed(1)}`);
</script>

<div class="stack">
  <Slider
    label="Distance per notch"
    hint="100% is the Windows default"
    value={params.step}
    min={20}
    max={480}
    step={10}
    format={lines}
    onchange={(v) => set('step', v)}
    inherited={inherited('step')}
    onreset={resetFor('step')}
  />
  <Slider
    label="Glide time"
    hint="How long one notch keeps moving"
    value={params.duration_ms}
    min={60}
    max={900}
    step={10}
    format={(v) => `${v} ms`}
    onchange={(v) => set('duration_ms', v)}
    inherited={inherited('duration_ms')}
    onreset={resetFor('duration_ms')}
  />
  <Segmented
    label="Motion"
    value={params.model}
    options={[
      { value: 'inertia', label: 'Inertia', hint: 'Instant start, gentle stop. Closest to a normal wheel.' },
      { value: 'fluid', label: 'Fluid', hint: 'Eases in and out. Softer, like a touchscreen.' },
    ]}
    onchange={(v) => set('model', v)}
    inherited={inherited('model')}
    onreset={resetFor('model')}
  />
  <Slider
    label="Fast-spin boost"
    hint="Spin quickly to cover long pages. Slow scrolling is never boosted."
    value={params.accel_max}
    min={1}
    max={8}
    step={0.5}
    format={boost}
    onchange={(v) => set('accel_max', v)}
    inherited={inherited('accel_max')}
    onreset={resetFor('accel_max')}
  />

  {#if !compact}
    <Toggle label="Click to stop" hint="Any mouse click stops a glide in its tracks" checked={params.click_to_stop} onchange={(v) => set('click_to_stop', v)} />
    <Toggle label="Reverse direction" hint="Content follows your finger, like a touchscreen" checked={params.reverse} onchange={(v) => set('reverse', v)} />
    <Toggle label="Shift + wheel scrolls sideways" checked={params.shift_horizontal} onchange={(v) => set('shift_horizontal', v)} />
    <Toggle label="Smooth sideways scrolling" hint="Tilt wheels and Shift + wheel" checked={params.smooth_horizontal} onchange={(v) => set('smooth_horizontal', v)} />
  {/if}

  <details class="expander">
    <summary class="setting">
      <span class="text"><span>Fine-tune</span><span class="desc">When the boost kicks in, and compatibility with older apps</span></span>
      <span class="chev"><Icon name="chevron-down" /></span>
    </summary>
    <div class="stack body">
      <Slider
        label="Boost starts at"
        value={params.accel_start}
        min={2}
        max={40}
        format={(v) => `${v} notches/s`}
        onchange={(v) => set('accel_start', v)}
        inherited={inherited('accel_start')}
        onreset={resetFor('accel_start')}
      />
      <Slider
        label="Full boost at"
        value={params.accel_full}
        min={10}
        max={120}
        format={(v) => `${v} notches/s`}
        onchange={(v) => set('accel_full', v)}
        inherited={inherited('accel_full')}
        onreset={resetFor('accel_full')}
      />
      <Segmented
        label="Compatibility"
        value={params.granularity}
        options={[
          { value: 'precise', label: 'Smoothest', hint: 'Browsers, Office, VS Code and almost every modern app' },
          { value: 'coarse', label: 'Coarse', hint: 'For apps that ignore very small scroll steps' },
          { value: 'notch', label: 'Notches', hint: 'For old apps that only scroll in whole notches' },
        ]}
        onchange={(v) => set('granularity', v)}
        inherited={inherited('granularity')}
        onreset={resetFor('granularity')}
      />
    </div>
  </details>
</div>

<style>
  .expander summary {
    list-style: none;
  }
  .expander summary::-webkit-details-marker {
    display: none;
  }
  .expander[open] summary {
    border-bottom-left-radius: 0;
    border-bottom-right-radius: 0;
  }
  .chev {
    display: flex;
    padding: 8px;
    border-radius: 4px;
  }
  .expander summary:hover .chev {
    background: var(--nav-hover);
  }
  .expander[open] .chev {
    transform: rotate(180deg);
  }
  .body {
    padding: 4px 0 0 24px;
  }
</style>
