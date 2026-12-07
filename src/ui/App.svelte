<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import AppsPage from './components/AppsPage.svelte';
  import GeneralPage from './components/GeneralPage.svelte';
  import Icon, { type IconName } from './components/Icon.svelte';
  import LivePage from './components/LivePage.svelte';
  import ScrollingPage from './components/ScrollingPage.svelte';
  import { demo, fromHost, inTauri } from './lib/ipc';
  import { store, type Page } from './lib/state.svelte';
  import { setTheme } from './lib/theme';

  const pages: { id: Page; label: string; icon: IconName }[] = [
    { id: 'scrolling', label: 'Scrolling', icon: 'scroll' },
    { id: 'apps', label: 'Per-app rules', icon: 'apps' },
    { id: 'live', label: 'Live monitor', icon: 'live' },
    { id: 'general', label: 'General', icon: 'settings' },
  ];

  let page = $state<Page>('scrolling');
  let main: HTMLElement | undefined = $state();

  // Switching pages swaps the content and puts you at its top. Nothing ever scrolls
  // or animates you somewhere you didn't ask to go.
  function go(next: Page) {
    page = next;
    main?.scrollTo({ top: 0, behavior: 'instant' });
  }

  function onKey(e: KeyboardEvent) {
    const i = pages.findIndex((p) => p.id === page);
    if (e.key === 'ArrowDown') go(pages[(i + 1) % pages.length].id);
    else if (e.key === 'ArrowUp') go(pages[(i + pages.length - 1) % pages.length].id);
    else return;
    e.preventDefault();
    document.getElementById(`nav-${page}`)?.focus();
  }

  store.load();
  // The tray flyout's "Open Glide" and "Customize…" land on a page (and an app).
  if (inTauri) {
    listen<{ page: Page | null; app: string | null }>('navigate', (e) => {
      if (e.payload.page) go(e.payload.page);
      if (e.payload.app) store.focusApp = e.payload.app;
    });
  }
  // On the website, the embedded flyout's buttons arrive through the page.
  fromHost((m) => {
    if (m.page) go(m.page);
    if (m.app) store.focusApp = m.app;
  });

  const s = $derived(store.settings);
  const boot = $derived(store.boot);
  $effect(() => setTheme(s?.theme));
</script>

{#if !s || !boot}
  <div class="loading">{store.error ?? 'Starting Glide…'}</div>
{:else}
  <div class="shell">
    <nav aria-label="Sections">
      <div class="items" role="tablist" aria-orientation="vertical">
        {#each pages as p (p.id)}
          <button
            id="nav-{p.id}"
            role="tab"
            aria-selected={page === p.id}
            aria-controls="panel"
            tabindex={page === p.id ? 0 : -1}
            title={p.label}
            onclick={() => go(p.id)}
            onkeydown={onKey}
          >
            <Icon name={p.icon} />
            <span class="label">{p.label}</span>
          </button>
        {/each}
      </div>
      <div class="status" aria-live="polite">
        {#if store.error}
          <span class="bad">{store.error}</span>
        {:else if store.saving}
          Saving…
        {:else}
          Version {boot.version}
        {/if}
      </div>
    </nav>

    <main bind:this={main}>
      <div class="inner">
        {#if boot.runtime_error}
          <div class="infobar bad" role="alert">
            <Icon name="error" />
            <span><b>Glide couldn't hook into the mouse.</b> {boot.runtime_error}. Your scrolling is unchanged. Restarting Glide usually fixes this.</span>
          </div>
        {/if}
        {#if !boot.platform_supported && !demo}
          <div class="infobar info">
            <Icon name="info" />
            <span><b>Preview mode.</b> The scroll engine runs on Windows. Here you can explore the settings and the curves.</span>
          </div>
        {/if}
        {#if boot.load.kind === 'migrated'}
          <div class="infobar good"><Icon name="check" /><span><b>Welcome to Glide 2.</b> Your previous settings were carried over.</span></div>
        {:else if boot.load.kind === 'recovered'}
          <div class="infobar warn">
            <Icon name="warning" />
            <span><b>Your settings file couldn't be read</b>, so Glide started with defaults. The old file was kept as settings.corrupt.json.</span>
          </div>
        {/if}

        <div id="panel" role="tabpanel" aria-labelledby="nav-{page}">
          {#if page === 'scrolling'}
            <ScrollingPage />
          {:else if page === 'apps'}
            <AppsPage />
          {:else if page === 'live'}
            <LivePage />
          {:else}
            <GeneralPage />
          {/if}
        </div>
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
    grid-template-columns: 220px 1fr;
    height: 100%;
  }
  nav {
    display: flex;
    flex-direction: column;
    padding: 8px 8px 12px;
    min-width: 0;
  }
  .items {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .items button {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
    height: 36px;
    padding: 0 12px;
    border: none;
    border-radius: 4px;
    background: none;
    text-align: left;
    white-space: nowrap;
  }
  .items button:hover {
    background: var(--nav-hover);
  }
  .items button[aria-selected='true'] {
    background: var(--nav-sel);
  }
  .items button[aria-selected='true']::before {
    content: '';
    position: absolute;
    left: 0;
    top: 10px;
    width: 3px;
    height: 16px;
    border-radius: 2px;
    background: var(--accent);
  }
  .status {
    margin-top: auto;
    padding: 0 12px;
    font-size: 12px;
    color: var(--muted);
    min-height: 16px;
  }
  .status .bad {
    color: var(--bad);
  }
  main {
    overflow-y: auto;
    background: var(--content);
    border-top: 1px solid var(--line);
    border-left: 1px solid var(--line);
    border-top-left-radius: 8px;
  }
  .inner {
    max-width: 1100px;
    padding: 24px 32px 8px;
  }
  .infobar :global(svg) {
    margin-top: 2px;
  }

  /* Narrow window: the pane folds to icons, like Windows' NavigationView. */
  @media (max-width: 720px) {
    .shell {
      grid-template-columns: 56px 1fr;
    }
    .items button {
      justify-content: center;
      padding: 0;
    }
    .label,
    .status {
      display: none;
    }
    .inner {
      padding: 20px 16px 8px;
    }
  }
</style>
