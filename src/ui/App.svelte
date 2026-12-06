<script lang="ts">
  import AppsPage from './components/AppsPage.svelte';
  import FeelPage from './components/FeelPage.svelte';
  import LivePage from './components/LivePage.svelte';
  import SystemPage from './components/SystemPage.svelte';
  import { store } from './lib/state.svelte';

  type Tab = 'feel' | 'apps' | 'live' | 'system';
  const tabs: { id: Tab; label: string }[] = [
    { id: 'feel', label: 'Feel' },
    { id: 'apps', label: 'Apps' },
    { id: 'live', label: 'Live' },
    { id: 'system', label: 'System' },
  ];

  let tab = $state<Tab>('feel');
  let main: HTMLElement | undefined = $state();

  // Switching tabs swaps the content and puts you at its top. Nothing ever scrolls
  // or animates you somewhere you didn't ask to go.
  function go(next: Tab) {
    tab = next;
    main?.scrollTo({ top: 0, behavior: 'instant' });
  }

  function onKey(e: KeyboardEvent) {
    const i = tabs.findIndex((t) => t.id === tab);
    if (e.key === 'ArrowDown' || e.key === 'ArrowRight') go(tabs[(i + 1) % tabs.length].id);
    else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') go(tabs[(i + tabs.length - 1) % tabs.length].id);
    else return;
    e.preventDefault();
    document.getElementById(`tab-${tab}`)?.focus();
  }

  store.load();
  const s = $derived(store.settings);
  const boot = $derived(store.boot);
</script>

{#if !s || !boot}
  <div class="loading">{store.error ?? 'Starting Glide…'}</div>
{:else}
  <div class="shell">
    <aside>
      <div class="brand">
        <svg viewBox="0 0 32 32" aria-hidden="true">
          <rect width="32" height="32" rx="8" fill="var(--accent)" />
          <path d="M9 21c4-1 6-4 7-8s3-5 7-5" stroke="var(--accent-text)" stroke-width="2.6" fill="none" stroke-linecap="round" />
          <path d="M9 25h14" stroke="var(--accent-text)" stroke-width="2.6" stroke-linecap="round" opacity=".5" />
        </svg>
        <span>Glide</span>
      </div>

      <button
        class="power"
        role="switch"
        aria-checked={s.enabled}
        onclick={() => store.update((x) => (x.enabled = !x.enabled))}
      >
        <span class="dot"></span>
        <span class="power-text">
          <b>{s.enabled ? 'Smooth scrolling on' : 'Smooth scrolling off'}</b>
          <small>{s.enabled ? 'Click to pause' : 'Click to turn on'}</small>
        </span>
      </button>

      <div class="tabs" role="tablist" aria-orientation="vertical" aria-label="Sections">
        {#each tabs as t (t.id)}
          <button
            id="tab-{t.id}"
            role="tab"
            aria-selected={tab === t.id}
            aria-controls="panel"
            tabindex={tab === t.id ? 0 : -1}
            onclick={() => go(t.id)}
            onkeydown={onKey}
          >
            {t.label}
          </button>
        {/each}
      </div>

      <div class="status" aria-live="polite">
        {#if store.error}
          <span class="bad">{store.error}</span>
        {:else if store.saving}
          Saving…
        {:else if store.savedAt}
          Saved
        {/if}
      </div>
    </aside>

    <main bind:this={main}>
      {#if boot.runtime_error}
        <div class="banner bad">
          <b>Glide couldn't hook into the mouse.</b>
          {boot.runtime_error}. Your scrolling is unchanged. Restarting Glide usually fixes this.
        </div>
      {/if}
      {#if !boot.platform_supported}
        <div class="banner info">
          <b>Preview mode.</b> The scroll engine runs on Windows. Here you can explore the settings and the curves.
        </div>
      {/if}
      {#if boot.load.kind === 'migrated'}
        <div class="banner good"><b>Welcome to Glide 2.</b> Your previous settings were carried over.</div>
      {:else if boot.load.kind === 'recovered'}
        <div class="banner warn">
          <b>Your settings file couldn't be read</b>, so Glide started with defaults. The old file was kept as
          settings.corrupt.json.
        </div>
      {:else if boot.load.kind === 'fresh'}
        <div class="banner good">
          <b>Glide is running.</b> Scroll anywhere: it's already smooth. Pick a feel below, or close this window and
          Glide stays in the tray.
        </div>
      {/if}

      <div id="panel" role="tabpanel" aria-labelledby="tab-{tab}">
        {#if tab === 'feel'}
          <FeelPage />
        {:else if tab === 'apps'}
          <AppsPage />
        {:else if tab === 'live'}
          <LivePage />
        {:else}
          <SystemPage />
        {/if}
      </div>
    </main>
  </div>
{/if}

<style>
  .loading {
    display: grid;
    place-items: center;
    height: 100%;
    color: var(--muted);
  }
  .shell {
    display: grid;
    grid-template-columns: 232px 1fr;
    height: 100%;
  }
  aside {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 20px 14px;
    border-right: 1px solid var(--line);
    background: var(--panel);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 700;
    font-size: 17px;
    padding: 0 6px;
  }
  .brand svg {
    width: 28px;
    height: 28px;
  }
  .power {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: var(--panel-2);
    cursor: pointer;
    text-align: left;
  }
  .power[aria-checked='true'] {
    background: var(--good-soft);
    border-color: color-mix(in srgb, var(--good) 40%, transparent);
  }
  .dot {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--faint);
    flex: none;
  }
  .power[aria-checked='true'] .dot {
    background: var(--good);
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--good) 25%, transparent);
  }
  .power-text {
    display: flex;
    flex-direction: column;
  }
  .power-text small {
    color: var(--muted);
  }
  .tabs {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .tabs button {
    text-align: left;
    padding: 9px 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    cursor: pointer;
    font-weight: 500;
    color: var(--muted);
  }
  .tabs button:hover {
    background: var(--panel-2);
    color: var(--text);
  }
  .tabs button[aria-selected='true'] {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .status {
    margin-top: auto;
    font-size: 12px;
    color: var(--faint);
    padding: 0 6px;
    min-height: 18px;
  }
  .status .bad {
    color: var(--bad);
  }
  main {
    overflow-y: auto;
    padding: 24px;
  }
  .banner {
    padding: 12px 16px;
    border-radius: var(--radius-sm);
    margin-bottom: 16px;
    border: 1px solid transparent;
  }
  .banner.good {
    background: var(--good-soft);
  }
  .banner.warn {
    background: var(--warn-soft);
  }
  .banner.bad {
    background: var(--bad-soft);
  }
  .banner.info {
    background: var(--accent-soft);
  }

  @media (max-width: 720px) {
    .shell {
      grid-template-columns: 1fr;
      grid-template-rows: auto 1fr;
    }
    aside {
      flex-direction: row;
      flex-wrap: wrap;
      align-items: center;
      border-right: none;
      border-bottom: 1px solid var(--line);
      padding: 12px 16px;
      gap: 10px;
    }
    .tabs {
      flex-direction: row;
      width: 100%;
      overflow-x: auto;
    }
    .power {
      padding: 8px 10px;
    }
    .status {
      display: none;
    }
    main {
      padding: 16px;
    }
  }
</style>
