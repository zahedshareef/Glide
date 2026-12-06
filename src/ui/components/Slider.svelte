<script lang="ts">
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

<div class="slider" class:inherited>
  <div class="head">
    <label for={id}>{label}</label>
    <span class="value mono">{format(value)}</span>
    {#if onreset && !inherited}
      <button class="btn link reset" onclick={onreset} title="Use the global value">Use global</button>
    {/if}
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
  {#if hint}<p class="hint">{hint}</p>{/if}
</div>

<style>
  .slider {
    padding: 8px 0;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  label {
    font-weight: 500;
    flex: 1;
  }
  .value {
    color: var(--accent);
    font-weight: 600;
  }
  .inherited .value {
    color: var(--faint);
  }
  .reset {
    font-size: 12px;
  }
  .hint {
    color: var(--muted);
    font-size: 13px;
  }
  input[type='range'] {
    width: 100%;
    height: 22px;
    margin: 4px 0 0;
    background: transparent;
    appearance: none;
    cursor: pointer;
  }
  input[type='range']::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: 999px;
    background: linear-gradient(to right, var(--accent) var(--pct), var(--panel-2) var(--pct));
    border: 1px solid var(--line);
  }
  .inherited input[type='range']::-webkit-slider-runnable-track {
    background: linear-gradient(to right, var(--faint) var(--pct), var(--panel-2) var(--pct));
  }
  input[type='range']::-webkit-slider-thumb {
    appearance: none;
    width: 18px;
    height: 18px;
    margin-top: -7px;
    border-radius: 50%;
    background: var(--panel);
    border: 2px solid var(--accent);
    box-shadow: 0 1px 3px rgb(0 0 0 / 20%);
  }
</style>
