<script lang="ts">
  import { api, confirmAction, errorText, formatBytes } from "./api";
  import { app } from "./state.svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";

  const s = $derived(app.settings!);
  let log = $state("");
  let downloading = $state(false);
  let storage = $state<{ models_bytes: number; data_bytes: number; models_dir: string; data_dir: string } | null>(null);
  let deleting = $state(false);

  $effect(() => {
    api.storageInfo().then((x) => (storage = x)).catch(() => {});
  });

  async function wipe(what: "models" | "all") {
    const msg =
      what === "models"
        ? "Supprimer le modèle de voix ? Il faudra le retélécharger (1,2 Go) pour utiliser LisMoi."
        : "Tout effacer : modèle, voix créées et clonées, réglages ? Cette action est définitive.";
    if (!(await confirmAction(msg, what === "models" ? "Supprimer" : "Tout effacer"))) return;
    deleting = true;
    try {
      await api.deleteData(what);
      await app.load(); // le modèle absent, l'écran de téléchargement s'affiche
      app.notify(what === "models" ? "Modèle supprimé." : "Toutes les données de LisMoi ont été effacées.");
    } catch (e) {
      app.notify(errorText(e));
    } finally {
      deleting = false;
    }
  }

  function save() {
    app.saveSettings();
  }

  async function reset() {
    if (!(await confirmAction("Remettre tous les réglages par défaut ?", "Remettre par défaut", false))) return;
    app.settings = await api.resetSettings();
  }

  async function restart() {
    try {
      await api.restartEngine();
      app.notify("Moteur redémarré.");
    } catch (e) {
      app.notify(errorText(e));
    }
  }

  async function getHq() {
    downloading = true;
    try {
      await api.downloadModels(true);
      await app.load();
      app.notify("Décodeur haute qualité installé.");
    } catch (e) {
      app.notify(errorText(e));
    } finally {
      downloading = false;
    }
  }
</script>

{#snippet num(label: string, hint: string, get: () => number, set: (v: number) => void, min: number, max: number, step: number, unit = "")}
  <div class="setting">
    <label for={label}>
      <span class="label">{label}</span>
      {#if hint}<span class="hint">{hint}</span>{/if}
    </label>
    <div class="control">
      <input id={label} type="range" {min} {max} {step} value={get()} oninput={(e) => { set(Number(e.currentTarget.value)); save(); }} />
      <output>{String(get()).replace(".", ",")}{unit}</output>
    </div>
  </div>
{/snippet}

{#snippet toggle(label: string, hint: string, get: () => boolean, set: (v: boolean) => void)}
  <label class="setting check">
    <input type="checkbox" checked={get()} onchange={(e) => { set(e.currentTarget.checked); save(); }} />
    <span><span class="label">{label}</span>{#if hint}<span class="hint">{hint}</span>{/if}</span>
  </label>
{/snippet}

<div class="page">
  <header class="head">
    <h1>Réglages</h1>
    <button class="quiet" onclick={reset}>Tout remettre par défaut</button>
  </header>

  <div class="scroll">
    <section>
      <h2>Lecture</h2>
      {@render num("Pause entre deux phrases", "", () => s.sentence_pause_ms, (v) => (s.sentence_pause_ms = v), 0, 1500, 50, " ms")}
      {@render num("Pause entre deux paragraphes", "", () => s.paragraph_pause_ms, (v) => (s.paragraph_pause_ms = v), 0, 3000, 50, " ms")}
      {@render num("Longueur des passages", "Plus long : intonation plus naturelle. Plus court : la lecture démarre plus vite.", () => s.max_segment_chars, (v) => (s.max_segment_chars = v), 100, 500, 10, " caractères")}
      {@render toggle("Suivre la lecture", "Fait défiler le texte pour garder la phrase lue au centre.", () => s.follow_reading, (v) => (s.follow_reading = v))}
    </section>

    <section>
      <h2>Préparation du texte</h2>
      {@render toggle("Retirer la mise en forme d'un texte collé", "Enlève la syntaxe Markdown (**gras**, # titres, [liens](…), listes) et les balises HTML, pour ne lire que le texte.", () => s.clean.strip_markup, (v) => (s.clean.strip_markup = v))}
      {@render toggle("Retirer les appels de citation [12]", "", () => s.clean.remove_numeric_citations, (v) => (s.clean.remove_numeric_citations = v))}
      {@render toggle("Retirer les citations (Auteur, 2021)", "Utile pour les articles en sciences humaines et en biologie.", () => s.clean.remove_author_year_citations, (v) => (s.clean.remove_author_year_citations = v))}
      {@render toggle("Ne pas lire les adresses web", "Une adresse web ou un DOI est remplacé par « le lien ».", () => s.clean.remove_urls, (v) => (s.clean.remove_urls = v))}
      {@render toggle("Lire les abréviations en entier", "« Fig. » devient « figure », « et al. » devient « et collaborateurs », « ≤ » devient « inférieur ou égal à ».", () => s.clean.expand_abbreviations, (v) => (s.clean.expand_abbreviations = v))}
    </section>

    <section>
      <h2>Affichage</h2>
      <div class="setting">
        <label for="theme"><span class="label">Thème</span></label>
        <select id="theme" bind:value={s.theme} onchange={save}>
          <option value="system">Comme le système</option>
          <option value="light">Clair</option>
          <option value="dark">Sombre</option>
        </select>
      </div>
      {@render toggle("Police très lisible", "Atkinson Hyperlegible, dessinée pour distinguer facilement les lettres. Sinon, une police à empattements.", () => s.dyslexia_font, (v) => (s.dyslexia_font = v))}
      {@render num("Taille du texte", "", () => s.font_size, (v) => (s.font_size = v), 14, 32, 1, " px")}
      {@render num("Interligne", "", () => s.line_height, (v) => (s.line_height = v), 1.3, 2.4, 0.1)}
    </section>

    <section>
      <h2>Raccourci clavier</h2>
      {@render toggle("Lire le presse-papiers depuis n'importe quelle application", "Copiez un texte (dans Obsidian, VS Code, un PDF…), puis appuyez sur le raccourci.", () => s.shortcut_enabled, (v) => (s.shortcut_enabled = v))}
      <div class="setting">
        <label for="sc"><span class="label">Raccourci</span><span class="hint">Format : CommandOrControl+Shift+L, Alt+F9…</span></label>
        <input id="sc" type="text" bind:value={s.shortcut} onchange={save} />
      </div>
    </section>

    <section>
      <h2>Voix et modèle</h2>
      <p class="intro muted">Réglages fins du modèle. Les valeurs par défaut conviennent dans la plupart des cas.</p>
      {@render num("Variété (température)", "Plus bas : lecture plus régulière. Plus haut : plus vivante, mais plus d'erreurs.", () => s.gen.temperature, (v) => (s.gen.temperature = v), 0.3, 1.2, 0.05)}
      {@render num("Top-p", "", () => s.gen.top_p, (v) => (s.gen.top_p = v), 0.3, 1, 0.01)}
      {@render num("Top-k", "", () => s.gen.topk, (v) => (s.gen.topk = v), 10, 200, 5)}
      {@render num("Pénalité de répétition", "Évite que le modèle bégaie ou répète un mot.", () => s.gen.repetition_penalty, (v) => (s.gen.repetition_penalty = v), 1, 4, 0.1)}
      {@render num("Fidélité à la voix", "Au-delà de 1, la voix ressemble davantage au modèle choisi, mais le calcul est deux fois plus long.", () => s.gen.speaker_cfg_scale, (v) => (s.gen.speaker_cfg_scale = v), 1, 3, 0.1)}
      {@render toggle("Voix identique à chaque lecture", "Utilise toujours la même graine : un même texte sonne pareil à chaque fois.", () => s.gen.seed !== null, (v) => (s.gen.seed = v ? 1234 : null))}
      {#if app.info?.models.high_quality_ready}
        {@render toggle("Décodeur haute qualité", "Son un peu plus riche, calcul plus lent.", () => s.gen.high_quality_decoder, (v) => (s.gen.high_quality_decoder = v))}
      {:else}
        <div class="setting">
          <div><span class="label">Décodeur haute qualité</span><span class="hint">Son un peu plus riche, calcul plus lent.</span></div>
          <button onclick={getHq} disabled={downloading}>{downloading ? "Téléchargement…" : `Télécharger (${formatBytes(app.info?.models.high_quality_bytes ?? 0)})`}</button>
        </div>
      {/if}
    </section>

    <section>
      <h2>Moteur</h2>
      <div class="setting">
        <label for="dev"><span class="label">Calcul</span><span class="hint">Automatique : la carte graphique si possible (Metal sur Mac, Vulkan sur Windows et Linux), sinon le processeur.</span></label>
        <select id="dev" bind:value={s.device} onchange={save}>
          <option value="auto">Automatique</option>
          <option value="gpu">Carte graphique</option>
          <option value="cpu">Processeur</option>
        </select>
      </div>
      <div class="setting">
        <div><span class="label">État</span><span class="hint">{app.engine.state === "ready" ? `Prêt · ${app.engine.backend}` : app.engine.error || "En veille : il démarre à la première lecture."}</span></div>
        <div class="btns">
          <button onclick={restart}>Redémarrer le moteur</button>
          <button class="quiet" onclick={async () => (log = await api.engineLog())}>Voir le journal</button>
        </div>
      </div>
      {#if log}<pre class="log">{log.slice(-4000)}</pre>{/if}
    </section>

    <section>
      <h2>Stockage</h2>
      <p class="intro muted">
        Le modèle et vos voix restent sur l'ordinateur même si vous désinstallez LisMoi. Pour libérer la place,
        effacez-les ici avant de désinstaller l'application.
      </p>
      <div class="setting">
        <div><span class="label">Modèle de voix</span><span class="hint">{storage ? formatBytes(storage.models_bytes) : "…"} · {storage?.models_dir}</span></div>
        <div class="btns">
          <button class="quiet" onclick={() => revealItemInDir(app.info!.models.dir)}>Ouvrir le dossier</button>
          <button class="danger" onclick={() => wipe("models")} disabled={deleting}>Supprimer le modèle</button>
        </div>
      </div>
      <div class="setting">
        <div><span class="label">Toutes les données de LisMoi</span><span class="hint">{storage ? formatBytes(storage.data_bytes) : "…"} · modèle, voix créées et clonées, réglages</span></div>
        <button class="danger" onclick={() => wipe("all")} disabled={deleting}>Tout effacer</button>
      </div>
    </section>

    <p class="faint about">
      LisMoi {app.info?.version} · logiciel libre (Apache 2.0). Voix générées par ZONOS3-Mini de Zyphra (Apache 2.0).
    </p>
  </div>
</div>

<style>
  .page { height: 100%; display: grid; grid-template-rows: auto 1fr; }
  .head { display: flex; justify-content: space-between; align-items: center; padding: 1.25rem 2rem 0.75rem; }
  .scroll { overflow-y: auto; padding: 0.5rem 2rem 3rem; max-width: 52rem; display: grid; gap: 2rem; align-content: start; }
  section { display: grid; gap: 0.2rem; }
  h2 { margin-bottom: 0.5rem; }
  .intro { margin-bottom: 0.4rem; }
  .setting { display: grid; grid-template-columns: minmax(0, 1fr) minmax(12rem, 18rem); gap: 1.5rem; align-items: center; padding: 0.7rem 0; border-bottom: 1px solid var(--line); }
  .setting.check { grid-template-columns: auto 1fr; gap: 0.8rem; align-items: start; cursor: pointer; }
  .setting.check input { margin-top: 0.2rem; }
  .label { display: block; font-weight: 700; }
  .hint { display: block; font-size: 0.85rem; color: var(--ink-soft); }
  .control { display: grid; grid-template-columns: 1fr auto; gap: 0.75rem; align-items: center; }
  output { font-variant-numeric: tabular-nums; min-width: 4.5rem; text-align: right; font-size: 0.9rem; }
  .btns { display: flex; gap: 0.4rem; flex-wrap: wrap; }
  .log { background: var(--sunken); padding: 0.75rem; border-radius: var(--r-sm); font-size: 0.75rem; max-height: 16rem; overflow: auto; white-space: pre-wrap; }
  .about { font-size: 0.85rem; }
  @media (max-width: 820px) {
    .setting { grid-template-columns: 1fr; gap: 0.5rem; }
    .head, .scroll { padding-left: 1rem; padding-right: 1rem; }
  }
</style>
