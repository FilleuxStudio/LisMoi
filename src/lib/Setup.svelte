<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, errorText, formatBytes } from "./api";
  import { app } from "./state.svelte";
  import Logo from "./Logo.svelte";

  let hq = $state(false);
  let busy = $state(false);
  let error = $state("");
  let progress = $state({ file: "", downloaded: 0, total: 1 });

  onMount(() => {
    const un = listen<typeof progress>("download-progress", (e) => (progress = e.payload));
    return () => void un.then((f) => f());
  });

  const m = $derived(app.info!.models);
  const size = $derived(m.essential_bytes + (hq ? m.high_quality_bytes : 0));
  const pct = $derived(Math.min(100, (progress.downloaded / Math.max(1, progress.total)) * 100));

  async function start() {
    busy = true;
    error = "";
    try {
      await api.downloadModels(hq);
      await app.load();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<main class="setup">
  <div class="intro">
    <Logo size={56} />
    <h1>Bienvenue dans LisMoi</h1>
    <p class="lead">
      LisMoi lit vos textes à voix haute avec une voix naturelle, directement sur votre ordinateur.
      Une seule étape avant de commencer : télécharger la voix.
    </p>
  </div>

  <section class="card">
    <h2>Télécharger le modèle de voix</h2>
    <p class="muted">
      {formatBytes(m.essential_bytes)} à télécharger une seule fois. Ensuite, LisMoi fonctionne sans Internet et vos textes
      ne quittent jamais votre ordinateur.
    </p>

    <label class="opt">
      <input type="checkbox" bind:checked={hq} disabled={busy} />
      <span>
        Ajouter le décodeur haute qualité (+{formatBytes(m.high_quality_bytes)})
        <span class="faint">Son un peu plus riche, calcul plus lent. Vous pourrez l'ajouter plus tard.</span>
      </span>
    </label>

    {#if busy}
      <div class="bar" role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin="0" aria-valuemax="100">
        <div style="width: {pct}%"></div>
      </div>
      <p class="faint small">{Math.round(pct)} % · {progress.file}</p>
    {:else}
      <button class="primary big" onclick={start}>Télécharger ({formatBytes(size)})</button>
    {/if}

    {#if error}
      <p class="error" role="alert">{error}<br />Vérifiez votre connexion puis relancez : le téléchargement reprendra où il s'était arrêté.</p>
    {/if}
    {#if !app.info!.engine_installed}
      <p class="error">Le moteur de synthèse n'est pas installé à côté de l'application. Voir le README (section « Développement »).</p>
    {/if}
  </section>

  <p class="credit faint">
    Voix générée par ZONOS3-Mini de Zyphra (licence Apache 2.0), téléchargé depuis Hugging Face.
  </p>
</main>

<style>
  .setup { max-width: 38rem; margin: 0 auto; padding: 12vh 1.5rem 3rem; display: grid; gap: 1.75rem; }
  .intro { display: grid; gap: 0.75rem; }
  .lead { font-size: 1.15rem; color: var(--ink-soft); max-width: 34rem; }
  .card { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); padding: 1.5rem; display: grid; gap: 1rem; }
  .opt { display: flex; gap: 0.65rem; align-items: flex-start; }
  .opt .faint { display: block; font-size: 0.85rem; }
  .big { justify-self: start; padding: 0.75rem 1.2rem; font-size: 1.05rem; }
  .bar { height: 10px; background: var(--sunken); border-radius: var(--r-pill); overflow: hidden; }
  .bar div { height: 100%; background: var(--accent); transition: width 0.3s; }
  .small { font-size: 0.85rem; }
  .error { color: var(--danger); }
  .credit { font-size: 0.85rem; }
</style>
