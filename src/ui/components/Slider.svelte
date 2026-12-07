<script lang="ts">
  // A Windows Slider in a setting row: label and value on top, the track underneath.
  interface Props {
    label: string;
    value: number;
    min: number;
    max: number;
    step?: number;
    format: (v: number) => string;
    hint?: string;
    onchange: (v: number) => void;
    /** Shown when this value comes from somewhere else (per-app: "Using global"). */
    inherited?: boolean;
    onreset?: () => void;
  }
  let { label, value, min, max, step = 1, format, hint, onchange, inherited = false, onreset }: Props = $props();
  const id = `s-${Math.random().toString(36).slice(2, 9)}`;
  const pct = $derived(((value - min) / (max - min)) * 100);
</script>

<div class="setting column" class:inherited>
  <div class="head">
    <label class="text" for={id}>
      <span>{label}</span>
      {#if hint}<span class="desc">{hint}</span>{/if}
    </label>
    {#if onreset && !inherited}
      <button class="btn link" onclick={onreset} title="Use the value from your main settings">Use main</button>
    {/if}
    <span class="value">{format(value)}{#if inherited}<span class="desc"> · main</span>{/if}</span>
  </div>
  <input
    {id}
    type="range"
    {min}
    {max}
    {step}
    {value}
    style:--pct="{pct}%"
    aria-valuetext={format(value)}
    oninput={(e) => onchange(Number((e.currentTarget as HTMLInputElement).value))}
  />
</div>

<style>
  .head {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  .value {
    color: var(--muted);
    white-space: nowrap;
  }
  input[type='range'] {
    width: 100%;
    height: 24px;
    margin: 2px 0 0;
    background: transparent;
    appearance: none;
  }
  input[type='range']::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(to right, var(--accent) var(--pct), var(--track) var(--pct));
  }
  .inherited input[type='range']::-webkit-slider-runnable-track {
    background: linear-gradient(to right, var(--faint) var(--pct), var(--track) var(--pct));
  }
  input[type='range']::-webkit-slider-thumb {
    appearance: none;
    width: 20px;
    height: 20px;
    margin-top: -8px;
    border-radius: 50%;
    background: radial-gradient(circle, var(--accent) 0 5px, var(--thumb) 5.5px);
    box-shadow: var(--shadow-ring);
  }
  .inherited input[type='range']::-webkit-slider-thumb {
    background: radial-gradient(circle, var(--faint) 0 5px, var(--thumb) 5.5px);
  }
  input[type='range']:hover::-webkit-slider-thumb {
    background: radial-gradient(circle, var(--accent) 0 6.5px, var(--thumb) 7px);
  }
  input[type='range']:active::-webkit-slider-thumb {
    background: radial-gradient(circle, var(--accent) 0 4px, var(--thumb) 4.5px);
  }
</style>
