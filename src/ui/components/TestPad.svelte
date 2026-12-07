<script lang="ts">
  import { inTauri } from '../lib/ipc';

  const paragraphs = [
    'Scroll here to feel your settings. Changes apply the moment you move a slider, with no save button and no restart.',
    'One notch of the wheel should move the page as far as you expect, every time. If it scrolls too far, lower “Distance per notch”. If it feels sluggish, shorten “Glide time”.',
    'Spin the wheel quickly and long pages fly by. Scroll slowly and you get exact, line-by-line control. Both at once, with no mode switch.',
    'Flick the wheel the other way mid-glide: the page stops and turns instantly instead of fighting you.',
    'Click anywhere to stop a glide dead. Hold Alt to scroll without smoothing. Ctrl + wheel still zooms one step per notch.',
    'Touchpads already scroll smoothly, so Glide leaves them alone and only smooths the mouse wheel.',
  ];
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="pad" tabindex="0" role="region" aria-label="Scroll test area">
  {#if !inTauri}
    <p class="note">Browser preview: this area uses your browser's own scrolling.</p>
  {/if}
  {#each { length: 6 } as _, round}
    {#each paragraphs as p, i}
      <p><span class="n mono">{round * paragraphs.length + i + 1}</span>{p}</p>
    {/each}
  {/each}
  <p class="end">You reached the end. Scroll back up.</p>
</div>

<style>
  .pad {
    height: 240px;
    overflow: auto;
    padding: 4px 16px 16px;
    background: var(--pad);
    border: 1px dashed var(--pad-line);
    border-radius: 4px;
    overscroll-behavior: contain;
    user-select: text;
  }
  p {
    margin: 12px 0;
    color: var(--muted);
  }
  .n {
    display: inline-block;
    width: 32px;
    color: var(--faint);
    font-size: 12px;
  }
  .note {
    font-size: 12px;
    color: var(--warn);
  }
  .end {
    text-align: center;
    font-weight: 600;
    color: var(--text);
  }
</style>
