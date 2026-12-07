<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, confirmAction, errorText, playWav, type Control, type Voice } from "./api";
  import { app } from "./state.svelte";
  import Icon from "./Icon.svelte";

  let previewing = $state<string | null>(null);
  let player: HTMLAudioElement | null = null;

  // Créateur de voix
  let designer = $state<{ id?: string; name: string; base: string; controls: Record<string, number> } | null>(null);
  let controls = $state<Control[]>([]);
  let controlsError = $state("");

  // Clonage
  let cloneOpen = $state(false);
  let clonePath = $state("");
  let cloneName = $state("");
  let consent = $state(false);
  let cloning = $state(false);

  const mine = $derived(app.voices.filter((v) => v.kind !== "builtin"));
  const builtin = $derived(app.voices.filter((v) => v.kind === "builtin"));
  const bases = $derived(app.voices.filter((v) => v.kind !== "designed"));
  const groups = $derived([...new Set(controls.map((c) => c.group))]);

  onMount(() => () => player?.pause());

  async function preview(v: Voice | null, ctrls?: Record<string, number>) {
    player?.pause();
    const key = v?.id ?? "designer";
    previewing = key;
    try {
      const id = v ? v.id : designer!.base;
      const buf = await api.previewVoice(id, ctrls ?? (v ? undefined : $state.snapshot(designer!.controls)));
      if (previewing !== key) return;
      player = playWav(buf, app.settings!.playback_rate);
      player.addEventListener("ended", () => (previewing = previewing === key ? null : previewing));
    } catch (e) {
      app.notify(errorText(e));
      previewing = null;
    }
  }

  function stopPreview() {
    player?.pause();
    previewing = null;
  }

  async function use(v: Voice) {
    app.settings!.voice_id = v.id;
    await app.saveSettings(true);
    app.notify(`${v.name} lira désormais vos textes.`);
  }

  async function openDesigner(v?: Voice) {
    designer = v
      ? { id: v.id, name: v.name, base: v.base ?? "gaspard", controls: { ...v.controls } }
      : { name: "", base: "gaspard", controls: { "identity.gender": 1.6 } };
    cloneOpen = false;
    if (controls.length === 0) {
      try {
        controls = await api.voiceControls();
      } catch (e) {
        controlsError = errorText(e);
      }
    }
  }

  async function saveDesigner() {
    if (!designer) return;
    try {
      const v = await api.saveDesignedVoice({ ...$state.snapshot(designer), description: "Voix créée dans LisMoi." });
      await app.refreshVoices();
      designer = null;
      app.notify(`Voix « ${v.name} » enregistrée.`);
    } catch (e) {
      app.notify(errorText(e));
    }
  }

  async function remove(v: Voice) {
    if (!(await confirmAction(`Supprimer la voix « ${v.name} » ?`, "Supprimer"))) return;
    try {
      await api.deleteVoice(v.id);
      await app.load();
    } catch (e) {
      app.notify(errorText(e));
    }
  }

  async function pickClip() {
    const p = await open({ multiple: false, filters: [{ name: "Audio", extensions: ["wav", "mp3", "m4a", "flac", "ogg", "aac"] }] });
    if (typeof p === "string") {
      clonePath = p;
      if (!cloneName) cloneName = p.split(/[\\/]/).pop()!.replace(/\.[^.]+$/, "");
    }
  }

  async function doClone() {
    cloning = true;
    try {
      const v = await api.cloneVoice(clonePath, cloneName, consent);
      await app.refreshVoices();
      cloneOpen = false;
      clonePath = cloneName = "";
      consent = false;
      app.notify(`Voix « ${v.name} » créée. Écoutez-la pour vérifier le résultat.`);
    } catch (e) {
      app.notify(errorText(e));
    } finally {
      cloning = false;
    }
  }

  const kindLabel = { designed: "Créée", cloned: "Clonée", builtin: "Fournie" };
</script>

{#snippet row(v: Voice)}
  <li class="voice" class:selected={app.settings?.voice_id === v.id}>
    <button class="listen" onclick={() => (previewing === v.id ? stopPreview() : preview(v))}
      aria-label={previewing === v.id ? `Arrêter ${v.name}` : `Écouter ${v.name}`}>
      <Icon name={previewing === v.id ? "stop" : "play"} />
    </button>
    <div class="info">
      <p class="name">{v.name} <span class="kind">{kindLabel[v.kind]}</span></p>
      <p class="faint desc">{v.description}</p>
    </div>
    <div class="actions">
      {#if app.settings?.voice_id === v.id}
        <span class="current"><Icon name="check" />Voix utilisée</span>
      {:else}
        <button onclick={() => use(v)}>Utiliser</button>
      {/if}
      {#if v.kind === "designed"}
        <button class="quiet" onclick={() => openDesigner(v)} aria-label="Modifier"><Icon name="edit" /></button>
      {/if}
      {#if v.kind !== "builtin"}
        <button class="quiet danger" onclick={() => remove(v)} aria-label="Supprimer"><Icon name="trash" /></button>
      {/if}
    </div>
  </li>
{/snippet}

<div class="page">
  <header class="head">
    <h1>Voix</h1>
    <div class="tools">
      <button class="primary" onclick={() => openDesigner()}><Icon name="sparkle" />Créer une voix</button>
      <button onclick={() => { cloneOpen = !cloneOpen; designer = null; }}><Icon name="upload" />Cloner une voix</button>
    </div>
  </header>

  <div class="scroll">
    {#if designer}
      <section class="panel" aria-label="Créateur de voix">
        <h2>{designer.id ? "Modifier la voix" : "Créer une voix"}</h2>
        <p class="muted">Partez d'une voix existante et ajustez son timbre. Écoutez, ajustez, puis enregistrez.</p>
        <div class="grid2">
          <label class="lbl">Nom<input type="text" bind:value={designer.name} placeholder="Ex. : Camille" /></label>
          <label class="lbl">Voix de départ
            <select bind:value={designer.base}>
              {#each bases as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
            </select>
          </label>
        </div>
        {#if controlsError}<p class="err">{controlsError}</p>{/if}
        {#each groups as g}
          <fieldset>
            <legend>{g}</legend>
            {#each controls.filter((c) => c.group === g) as c (c.id)}
              <div class="slider">
                <label for={c.id}>{c.label}</label>
                <input id={c.id} type="range" min={c.min} max={c.max} step="0.1"
                  value={designer.controls[c.id] ?? 0}
                  oninput={(e) => (designer!.controls[c.id] = Number(e.currentTarget.value))} />
                <output>{(designer.controls[c.id] ?? 0).toFixed(1).replace(".", ",")}</output>
                {#if c.hint}<span class="faint hint">{c.hint}</span>{/if}
              </div>
            {/each}
          </fieldset>
        {/each}
        <div class="row">
          <button onclick={() => (previewing === "designer" ? stopPreview() : preview(null))}>
            <Icon name={previewing === "designer" ? "stop" : "play"} />{previewing === "designer" ? "Arrêter" : "Écouter"}
          </button>
          <button class="quiet" onclick={() => (designer!.controls = {})}>Remettre à zéro</button>
          <span class="spacer"></span>
          <button class="quiet" onclick={() => (designer = null)}>Annuler</button>
          <button class="primary" onclick={saveDesigner} disabled={!designer.name.trim()}>Enregistrer la voix</button>
        </div>
      </section>
    {/if}

    {#if cloneOpen}
      <section class="panel" aria-label="Clonage de voix">
        <h2>Cloner une voix</h2>
        <p class="muted">
          Fournissez un extrait de 10 à 60 secondes (3 secondes au minimum) d'une seule personne qui parle clairement,
          sans musique. Pas besoin de transcription : n'importe quel texte lu convient. Un enregistrement fait au
          téléphone dans une pièce calme suffit (WAV, MP3, M4A, FLAC ou OGG).
        </p>
        <div class="grid2">
          <div class="lbl">Enregistrement
            <button onclick={pickClip}><Icon name="file" />{clonePath ? clonePath.split(/[\\/]/).pop() : "Choisir un fichier audio"}</button>
          </div>
          <label class="lbl">Nom<input type="text" bind:value={cloneName} placeholder="Ex. : Ma voix" /></label>
        </div>
        <label class="consent">
          <input type="checkbox" bind:checked={consent} />
          <span>
            C'est ma voix, ou la personne enregistrée m'a donné son accord pour que je l'utilise ici. Je n'utiliserai
            pas cette voix pour me faire passer pour quelqu'un.
          </span>
        </label>
        <div class="row">
          <span class="spacer"></span>
          <button class="quiet" onclick={() => (cloneOpen = false)}>Annuler</button>
          <button class="primary" onclick={doClone} disabled={!clonePath || !cloneName.trim() || !consent || cloning}>
            {cloning ? "Analyse de la voix…" : "Créer la voix"}
          </button>
        </div>
      </section>
    {/if}

    <section>
      <h2 class="sec">Vos voix</h2>
      <ul class="list">{#each mine as v (v.id)}{@render row(v)}{/each}</ul>
    </section>
    <section>
      <h2 class="sec">Voix du modèle</h2>
      <p class="faint note">
        Seule Gaspard est une voix française d'origine. Les autres parlent français avec un léger accent ; servez-vous-en
        comme point de départ dans « Créer une voix », avec le réglage « Accent français ».
      </p>
      <ul class="list">{#each builtin as v (v.id)}{@render row(v)}{/each}</ul>
    </section>
  </div>
</div>

<style>
  .page { height: 100%; display: grid; grid-template-rows: auto 1fr; }
  .head { display: flex; justify-content: space-between; align-items: center; gap: 1rem; padding: 1.25rem 2rem 0.75rem; flex-wrap: wrap; }
  .tools { display: flex; gap: 0.5rem; }
  .scroll { overflow-y: auto; padding: 0.5rem 2rem 3rem; display: grid; gap: 1.75rem; align-content: start; max-width: 60rem; }
  .sec { margin-bottom: 0.6rem; }
  .note { font-size: 0.9rem; max-width: 60ch; margin-bottom: 0.6rem; }
  .list { list-style: none; margin: 0; padding: 0; border-top: 1px solid var(--line); }
  .voice { display: grid; grid-template-columns: auto 1fr auto; gap: 1rem; align-items: center; padding: 0.75rem 0.25rem; border-bottom: 1px solid var(--line); }
  .voice.selected { background: linear-gradient(90deg, color-mix(in srgb, var(--ruler) 55%, transparent), transparent 70%); }
  .listen { width: 40px; height: 40px; border-radius: 50%; justify-content: center; padding: 0; }
  .name { font-weight: 700; }
  .kind { font-weight: 400; font-size: 0.8rem; color: var(--ink-soft); border: 1px solid var(--line); border-radius: var(--r-pill); padding: 0.05rem 0.5rem; margin-left: 0.35rem; }
  .desc { font-size: 0.88rem; }
  .actions { display: flex; gap: 0.25rem; align-items: center; }
  .current { display: inline-flex; gap: 0.3rem; align-items: center; color: var(--ok); font-weight: 700; font-size: 0.9rem; padding: 0 0.6rem; }

  .panel { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); padding: 1.25rem 1.5rem; display: grid; gap: 1rem; }
  .grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; }
  .lbl { display: grid; gap: 0.3rem; font-weight: 700; font-size: 0.9rem; }
  .lbl > :global(*) { font-weight: 400; }
  fieldset { border: none; padding: 0; margin: 0; display: grid; gap: 0.6rem; }
  legend { font-weight: 700; margin-bottom: 0.4rem; }
  .slider { display: grid; grid-template-columns: 11rem 1fr 3rem; gap: 0.25rem 0.9rem; align-items: center; }
  .slider output { text-align: right; font-variant-numeric: tabular-nums; }
  .slider .hint { grid-column: 2 / 4; font-size: 0.8rem; margin-top: -0.3rem; }
  .row { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
  .spacer { flex: 1; }
  .consent { display: flex; gap: 0.65rem; align-items: flex-start; background: var(--accent-soft); padding: 0.75rem 0.9rem; border-radius: var(--r-sm); }
  .err { color: var(--danger); }
  @media (max-width: 820px) {
    .grid2 { grid-template-columns: 1fr; }
    .slider { grid-template-columns: 1fr 3rem; }
    .slider label { grid-column: 1 / 3; }
    .slider .hint { grid-column: 1 / 3; }
    .head, .scroll { padding-left: 1rem; padding-right: 1rem; }
  }
</style>
