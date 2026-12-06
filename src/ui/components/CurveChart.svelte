<script lang="ts">
  import { api } from '../lib/ipc';
  import type { Params, Sample } from '../lib/types';

  let { params }: { params: Params } = $props();

  const W = 600;
  const H = 200;
  const PAD = { l: 8, r: 8, t: 12, b: 22 };
  const SPIN: [number, number][] = [0, 45, 90, 135, 180].map((ms) => [ms / 1000, -120]);

  let single = $state<Sample[]>([]);
  let spin = $state<Sample[]>([]);
  let until = $derived(Math.max(0.6, (params.duration_ms / 1000) * 2.2 + 0.2));

  // Plots come from the real engine (Rust `simulate`), not an approximation of it.
  $effect(() => {
    const p = $state.snapshot(params) as Params;
    const end = until;
    let cancelled = false;
    Promise.all([api.simulate(p, [[0, -120]], 240, end), api.simulate(p, SPIN, 240, end)]).then(([a, b]) => {
      if (!cancelled) {
        single = a;
        spin = b;
      }
    });
    return () => (cancelled = true);
  });

  const peak = $derived(Math.max(1e-6, ...single.map((s) => Math.abs(s.speed)), ...spin.map((s) => Math.abs(s.speed))));

  function path(samples: Sample[]): string {
    if (!samples.length) return '';
    const x = (t: number) => PAD.l + (t / until) * (W - PAD.l - PAD.r);
    const y = (v: number) => H - PAD.b - (Math.abs(v) / peak) * (H - PAD.t - PAD.b);
    return samples.map((s, i) => `${i ? 'L' : 'M'}${x(s.t).toFixed(1)},${y(s.speed).toFixed(1)}`).join('');
  }

  function finish(samples: Sample[]): number {
    for (let i = samples.length - 1; i > 0; i--) if (Math.abs(samples[i].speed) > 1e-6) return samples[i].t;
    return 0;
  }

  const singleEnd = $derived(finish(single));
  const spinDist = $derived(Math.abs(spin.at(-1)?.distance ?? 0));
  const ticks = $derived(Array.from({ length: Math.floor(until / 0.1) + 1 }, (_, i) => i * 0.1));
</script>

<figure>
  <svg viewBox="0 0 {W} {H}" role="img" aria-label="Scroll speed over time for one notch and for a quick spin of five notches">
    {#each ticks as t (t)}
      {@const x = PAD.l + (t / until) * (W - PAD.l - PAD.r)}
      <line x1={x} x2={x} y1={PAD.t} y2={H - PAD.b} class="grid" />
      {#if Math.round(t * 10) % 2 === 0}
        <text x={x} y={H - 6} class="tick">{Math.round(t * 1000)}ms</text>
      {/if}
    {/each}
    <line x1={PAD.l} x2={W - PAD.r} y1={H - PAD.b} y2={H - PAD.b} class="axis" />
    <path d={path(spin)} class="spin" />
    <path d={path(single)} class="single" />
  </svg>
  <figcaption>
    <span class="key single-key">One notch</span>
    <span class="muted">settles in <b class="mono">{Math.round(singleEnd * 1000)} ms</b></span>
    <span class="key spin-key">Quick spin (5 notches)</span>
    <span class="muted">travels <b class="mono">{spinDist.toFixed(1)}</b> notches ≈ <b class="mono">{Math.round((spinDist * params.step) / 40)}</b> lines</span>
  </figcaption>
</figure>

<style>
  figure {
    margin: 0;
  }
  svg {
    width: 100%;
    height: auto;
    display: block;
    background: var(--panel-2);
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
  }
  .grid {
    stroke: var(--line);
    stroke-width: 1;
  }
  .axis {
    stroke: var(--faint);
  }
  .tick {
    fill: var(--faint);
    font-size: 10px;
    text-anchor: middle;
    font-family: var(--mono);
  }
  path {
    fill: none;
    stroke-width: 2.5;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .single {
    stroke: var(--accent);
    stroke-width: 3.5;
  }
  .spin {
    stroke: var(--curve-2);
  }
  figcaption {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 12px;
    margin-top: 10px;
    font-size: 13px;
  }
  .key {
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .key::before {
    content: '';
    width: 14px;
    height: 3px;
    border-radius: 2px;
  }
  .single-key::before {
    background: var(--accent);
  }
  .spin-key::before {
    background: var(--curve-2);
  }
</style>
