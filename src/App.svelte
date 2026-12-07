<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { app } from "./lib/state.svelte";
  import type { EngineStatus } from "./lib/api";
  import Icon from "./lib/Icon.svelte";
  import Logo from "./lib/Logo.svelte";
  import Setup from "./lib/Setup.svelte";
  import Reader from "./lib/Reader.svelte";
  import Voices from "./lib/Voices.svelte";
  import SettingsPage from "./lib/SettingsPage.svelte";

  let loadError = $state("");

  onMount(() => {
    app.load().catch((e) => (loadError = String(e)));
    const un = listen<EngineStatus>("engine-status", (e) => (app.engine = e.payload));
    return () => void un.then((f) => f());
  });

  // Thème, police et taille du texte de lecture.
  $effect(() => {
    const s = app.settings;
    if (!s) return;
    const dark = s.theme === "dark" || (s.theme === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
    document.documentElement.dataset.theme = dark ? "dark" : "light";
    const st = document.documentElement.style;
    st.setProperty("--reading-size", `${s.font_size}px`);
    st.setProperty("--reading-leading", String(s.line_height));
    st.setProperty("--reading-font", s.dyslexia_font ? "var(--font)" : "Georgia, 'Iowan Old Style', serif");
  });

  const nav = [
    { id: "read", label: "Lire", icon: "read" },
    { id: "voices", label: "Voix", icon: "voices" },
    { id: "settings", label: "Réglages", icon: "settings" },
  ] as const;

  const engineLabel = $derived(
    {
      stopped: "Moteur en veille",
      starting: "Démarrage du moteur…",
      ready: "Moteur prêt",
      error: "Moteur en erreur",
    }[app.engine.state],
  );
</script>

{#if loadError}
  <main class="fatal"><h1>LisMoi n'a pas pu démarrer</h1><p>{loadError}</p></main>
{:else if !app.info}
  <main class="fatal"><p class="muted">Chargement…</p></main>
{:else if !app.info.models.essential_ready}
  <Setup />
{:else}
  <div class="shell">
    <nav class="rail" aria-label="Navigation principale">
      <div class="brand" aria-label="LisMoi">
        <Logo size={28} />
        <span>LisMoi</span>
      </div>
      {#each nav as item}
        <button class="navbtn" class:active={app.page === item.id} aria-current={app.page === item.id ? "page" : undefined}
          onclick={() => (app.page = item.id)}>
          <Icon name={item.icon} size={20} />
          <span>{item.label}</span>
        </button>
      {/each}
      <div class="engine" title={app.engine.error || app.engine.backend}>
        <span class="dot {app.engine.state}"></span>
        <span>{engineLabel}</span>
      </div>
    </nav>

    <div class="page">
      <!-- Le lecteur reste monté pour ne pas couper la lecture quand on change de page. -->
      <div class="pane" hidden={app.page !== "read"}><Reader /></div>
      {#if app.page === "voices"}<div class="pane"><Voices /></div>{/if}
      {#if app.page === "settings"}<div class="pane"><SettingsPage /></div>{/if}
    </div>
  </div>
{/if}

{#if app.toast}
  <div class="toast" role="status">{app.toast}</div>
{/if}

<style>
  .fatal { max-width: 40rem; margin: 15vh auto; padding: 0 1.5rem; display: grid; gap: 0.75rem; }
  .shell { display: grid; grid-template-columns: 184px 1fr; height: 100%; }
  .rail {
    background: var(--sunken);
    border-right: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding: 1rem 0.65rem;
  }
  .brand { display: flex; align-items: center; gap: 0.55rem; font-weight: 700; font-size: 1.15rem; padding: 0.2rem 0.6rem 1.1rem; }
  .navbtn { border: none; background: transparent; justify-content: flex-start; padding: 0.6rem 0.65rem; color: var(--ink-soft); font-weight: 700; }
  .navbtn:hover { background: color-mix(in srgb, var(--ink) 6%, transparent); }
  .navbtn.active { background: var(--surface); color: var(--ink); box-shadow: inset 4px 0 0 var(--accent); }
  .engine { margin-top: auto; display: flex; align-items: center; gap: 0.5rem; font-size: 0.8rem; color: var(--ink-soft); padding: 0.4rem 0.6rem; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--ink-faint); flex: none; }
  .dot.ready { background: var(--ok); }
  .dot.starting { background: var(--ruler-edge); }
  .dot.error { background: var(--danger); }
  .page { min-width: 0; height: 100%; overflow: hidden; }
  .pane { height: 100%; }
  .pane[hidden] { display: none; }
  .toast {
    position: fixed; left: 50%; bottom: 6.5rem; transform: translateX(-50%);
    background: var(--ink); color: var(--paper); padding: 0.6rem 1rem; border-radius: var(--r-md);
    max-width: min(90vw, 36rem); z-index: 50;
  }
  @media (max-width: 820px) {
    .shell { grid-template-columns: 64px 1fr; }
    .brand span:last-child, .navbtn span, .engine span:last-child { display: none; }
    .navbtn { justify-content: center; }
  }
</style>
