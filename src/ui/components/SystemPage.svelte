<script lang="ts">
  import { open, save } from '@tauri-apps/plugin-dialog';
  import Segmented from './Segmented.svelte';
  import Toggle from './Toggle.svelte';
  import { api, inTauri, message } from '../lib/ipc';
  import { store } from '../lib/state.svelte';

  const s = $derived(store.settings!);
  const boot = $derived(store.boot!);
  let note = $state<string | null>(null);
  let confirmReset = $state(false);

  const filters = [{ name: 'Glide settings', extensions: ['json'] }];

  async function doExport() {
    const path = await save({ defaultPath: 'glide-settings.json', filters });
    if (!path) return;
    try {
      await api.exportTo(path);
      note = `Saved to ${path}`;
    } catch (e) {
      note = message(e);
    }
  }

  async function doImport() {
    const path = await open({ multiple: false, filters });
    if (typeof path !== 'string') return;
    try {
      store.replace(await api.importFrom(path));
      note = 'Settings imported.';
    } catch (e) {
      note = message(e);
    }
  }

  async function doReset() {
    store.replace(await api.reset());
    confirmReset = false;
    note = 'Back to the defaults. Your apps list was cleared.';
  }
</script>

<div class="grid-2">
  <section class="card">
    <h2>Startup</h2>
    <p>Glide lives in the system tray. Closing this window keeps it running.</p>
    <Toggle label="Start when I sign in" checked={s.autostart} onchange={(v) => store.update((x) => (x.autostart = v))} />
    <Toggle
      label="Start in the tray"
      hint="Don't open this window when Glide starts."
      checked={s.start_minimized}
      onchange={(v) => store.update((x) => (x.start_minimized = v))}
    />
  </section>

  <section class="card">
    <h2>Leave these alone</h2>
    <p>Scrolling that Glide passes through untouched.</p>
    <Toggle
      label="Touchpads"
      hint="Precision touchpads already glide on their own."
      checked={s.touchpad_passthrough}
      onchange={(v) => store.update((x) => (x.touchpad_passthrough = v))}
    />
    <Toggle
      label="Ctrl + wheel zoom"
      hint="One notch is one zoom step, exactly as Windows does it."
      checked={s.passthrough_zoom}
      onchange={(v) => store.update((x) => (x.passthrough_zoom = v))}
    />
    <Toggle
      label="Stop when the cursor moves to another window"
      hint="Leftover motion never scrolls a window you didn't mean to scroll."
      checked={s.stop_on_window_change}
      onchange={(v) => store.update((x) => (x.stop_on_window_change = v))}
    />
    <Segmented
      label="Hold to scroll without smoothing"
      value={s.bypass_key}
      options={[
        { value: 0x12, label: 'Alt' },
        { value: 0x14, label: 'Caps Lock' },
        { value: 0x5b, label: 'Windows' },
        { value: 0, label: 'None' },
      ]}
      onchange={(v) => store.update((x) => (x.bypass_key = v))}
    />
  </section>

  <section class="card">
    <h2>Your settings</h2>
    <p>Saved automatically as you change them.</p>
    <div class="buttons">
      <button class="btn" onclick={doExport} disabled={!inTauri}>Export…</button>
      <button class="btn" onclick={doImport} disabled={!inTauri}>Import…</button>
      {#if confirmReset}
        <button class="btn danger" onclick={doReset}>Yes, reset everything</button>
        <button class="btn" onclick={() => (confirmReset = false)}>Cancel</button>
      {:else}
        <button class="btn danger" onclick={() => (confirmReset = true)}>Reset to defaults…</button>
      {/if}
    </div>
    {#if note}<p class="note" role="status">{note}</p>{/if}
    <p class="path mono" title="Settings file">{boot.settings_path}</p>
  </section>

  <section class="card">
    <h2>About</h2>
    <p>Glide {boot.version}. Smooth scrolling for every app on Windows.</p>
    <p class="muted small">
      Glide reads mouse wheel events and replays them as many small, perfectly timed steps that line up with your
      display's refresh. It never sees your keystrokes, never connects to the internet, and stores nothing except
      the settings file above.
    </p>
  </section>
</div>

<style>
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .note {
    margin-top: 12px;
    font-size: 13px;
  }
  .path {
    margin-top: 12px;
    font-size: 12px;
    color: var(--faint);
    word-break: break-all;
  }
  .small {
    font-size: 13px;
  }
</style>
