<script lang="ts">
  import { onMount, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api, errorText, type Segment } from "./api";
  import { app } from "./state.svelte";
  import Icon from "./Icon.svelte";

  // ---- Texte ----
  let mode = $state<"edit" | "read">("edit");
  let draft = $state("");
  let isMarkdown = $state(false);
  let title = $state("lecture");
  let dragging = $state(false);

  // ---- Lecture ----
  let jobId = $state(0);
  let segments = $state<Segment[]>([]);
  let ready = $state<Record<number, number>>({}); // index → durée (s)
  let current = $state(-1);
  let playing = $state(false); // l'utilisateur veut écouter
  let waiting = $state(false); // on attend que le segment courant soit prêt
  let error = $state("");
  let exporting = $state<{ done: number; total: number } | null>(null);
  let finished = $state(false);

  const audio = new Audio();
  audio.preservesPitch = true;
  const urls = new Map<number, string>();
  let gapTimer: ReturnType<typeof setTimeout> | undefined;
  let readerEl: HTMLElement | undefined = $state();

  const s = $derived(app.settings!);
  const readyCount = $derived(Object.keys(ready).length);
  const paragraphs = $derived.by(() => {
    const out: Segment[][] = [];
    for (const seg of segments) (out[seg.paragraph] ??= []).push(seg);
    return out.filter(Boolean);
  });
  const isMac = navigator.userAgent.includes("Mac");
  const shortcutLabel = $derived(
    (s?.shortcut ?? "")
      .replace("CommandOrControl", isMac ? "⌘" : "Ctrl")
      .replace("Shift", isMac ? "⇧" : "Maj")
      .replace("Alt", isMac ? "⌥" : "Alt")
      .split("+")
      .join(isMac ? "" : "+"),
  );

  function resetAudio() {
    clearTimeout(gapTimer);
    audio.pause();
    audio.removeAttribute("src");
    for (const u of urls.values()) URL.revokeObjectURL(u);
    urls.clear();
    ready = {};
  }

  async function startReading(text = draft, markdown = isMarkdown) {
    if (!text.trim()) return;
    error = "";
    finished = false;
    resetAudio();
    const prepared = await api.prepareText(text, markdown);
    if (prepared.segments.length === 0) {
      error = "Ce texte ne contient rien à lire.";
      return;
    }
    jobId = prepared.job_id;
    segments = prepared.segments;
    mode = "read";
    playing = true;
    await requestFrom(0);
    await playIndex(0);
  }

  async function requestFrom(i: number) {
    try {
      await api.synthesize(jobId, i);
    } catch (e) {
      fail(errorText(e));
    }
  }

  function fail(msg: string) {
    error = msg;
    playing = false;
    waiting = false;
  }

  async function playIndex(i: number) {
    clearTimeout(gapTimer);
    if (i >= segments.length) {
      playing = false;
      waiting = false;
      finished = true;
      return;
    }
    current = i;
    finished = false;
    if (s.follow_reading) void scrollToCurrent();
    if (ready[i] === undefined) {
      waiting = true;
      return;
    }
    let url = urls.get(i);
    if (!url) {
      try {
        const buf = await api.segmentAudio(jobId, i);
        url = URL.createObjectURL(new Blob([buf], { type: "audio/wav" }));
        urls.set(i, url);
      } catch {
        // L'audio a été invalidé (voix ou réglages changés) : on le régénère.
        delete ready[i];
        waiting = true;
        await requestFrom(i);
        return;
      }
    }
    if (current !== i || !playing) return;
    waiting = false;
    audio.src = url;
    audio.playbackRate = s.playback_rate;
    try {
      await audio.play();
    } catch {
      /* lecture interrompue par une autre action */
    }
    // Précharge le segment suivant pour enchaîner sans blanc.
    const n = i + 1;
    if (ready[n] !== undefined && !urls.has(n)) {
      api.segmentAudio(jobId, n).then((b) => urls.set(n, URL.createObjectURL(new Blob([b], { type: "audio/wav" })))).catch(() => {});
    }
  }

  audio.onended = () => {
    const i = current;
    const seg = segments[i];
    if (!seg) return;
    const pause = (seg.ends_paragraph ? s.paragraph_pause_ms : s.sentence_pause_ms) / Math.max(0.5, s.playback_rate);
    gapTimer = setTimeout(() => {
      if (playing && current === i) void playIndex(i + 1);
    }, pause);
  };

  async function scrollToCurrent() {
    await tick();
    readerEl?.querySelector(".seg.current")?.scrollIntoView({ block: "center", behavior: "smooth" });
  }

  function togglePlay() {
    if (mode === "edit" || segments.length === 0) return void startReading();
    if (playing) {
      playing = false;
      waiting = false;
      clearTimeout(gapTimer);
      audio.pause();
      return;
    }
    playing = true;
    if (finished || current < 0) return void playIndex(0);
    if (audio.src && audio.currentTime > 0 && !audio.ended) void audio.play();
    else void playIndex(current);
  }

  async function jump(i: number) {
    if (i < 0 || i >= segments.length) return;
    playing = true;
    audio.pause();
    if (ready[i] === undefined) await requestFrom(i);
    await playIndex(i);
  }

  function editText() {
    playing = false;
    audio.pause();
    clearTimeout(gapTimer);
    void api.stopSynthesis();
    mode = "edit";
  }

  async function changeVoice(id: string) {
    app.settings!.voice_id = id;
    await app.saveSettings(true);
    if (mode !== "read") return;
    const at = Math.max(current, 0);
    resetAudio();
    await requestFrom(at);
    if (playing) await playIndex(at);
  }

  function changeRate(r: number) {
    app.settings!.playback_rate = r;
    audio.playbackRate = r;
    app.saveSettings();
  }

  async function openFile() {
    const path = await open({
      multiple: false,
      filters: [{ name: "Documents", extensions: ["txt", "md", "markdown", "pdf", "docx", "html", "htm"] }],
    });
    if (typeof path === "string") await loadFile(path);
  }

  async function loadFile(path: string) {
    try {
      const im = await api.importFile(path);
      draft = im.text;
      isMarkdown = im.markdown;
      title = im.title;
      mode = "edit";
      app.notify(`« ${im.title} » importé. Appuyez sur Lire quand vous voulez.`);
    } catch (e) {
      app.notify(errorText(e));
    }
  }

  async function pasteText() {
    try {
      const t = await navigator.clipboard.readText();
      if (t) {
        draft = t;
        isMarkdown = false;
      }
    } catch {
      app.notify("Impossible de lire le presse-papiers : utilisez Ctrl+V (⌘V) dans la zone de texte.");
    }
  }

  async function exportAudio() {
    const path = await save({
      defaultPath: `${title || "lecture"}.mp3`,
      filters: [
        { name: "MP3", extensions: ["mp3"] },
        { name: "WAV", extensions: ["wav"] },
      ],
    });
    if (!path) return;
    exporting = { done: 0, total: segments.length };
    try {
      const out = await api.exportAudio(jobId, path);
      app.notify("Fichier audio enregistré.");
      await revealItemInDir(out).catch(() => {});
    } catch (e) {
      app.notify(errorText(e));
    } finally {
      exporting = null;
      if (playing) await requestFrom(Math.max(current, 0));
    }
  }

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (mode !== "read" || t.closest("input, textarea, select")) return;
    if (e.key === " ") {
      e.preventDefault();
      togglePlay();
    } else if (e.key === "ArrowRight") jump(current + 1);
    else if (e.key === "ArrowLeft") jump(Math.max(0, current - 1));
  }

  onMount(() => {
    const subs = [
      listen<{ job_id: number; index: number; duration: number }>("segment-ready", (e) => {
        if (e.payload.job_id !== jobId) return;
        ready[e.payload.index] = e.payload.duration;
        if (playing && waiting && e.payload.index === current) void playIndex(current);
      }),
      listen<{ job_id: number; message: string }>("synth-error", (e) => {
        if (e.payload.job_id === jobId) fail(e.payload.message);
      }),
      listen<[number, number]>("export-progress", (e) => (exporting = { done: e.payload[0], total: e.payload[1] })),
      listen<string>("read-clipboard", (e) => {
        if (!e.payload?.trim()) return app.notify("Le presse-papiers est vide : copiez d'abord un texte.");
        app.page = "read";
        draft = e.payload;
        isMarkdown = false;
        title = "presse-papiers";
        void startReading(e.payload, false);
      }),
      getCurrentWebview().onDragDropEvent((e) => {
        if (e.payload.type === "over" || e.payload.type === "enter") dragging = true;
        else if (e.payload.type === "leave") dragging = false;
        else if (e.payload.type === "drop") {
          dragging = false;
          const p = e.payload.paths[0];
          if (p) void loadFile(p);
        }
      }),
    ];
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      subs.forEach((p) => void p.then((f) => f()));
      resetAudio();
    };
  });

  const rates = [0.75, 0.85, 1, 1.1, 1.25, 1.5, 1.75, 2];
</script>

<div class="reader">
  <header class="top">
    {#if mode === "edit"}
      <h1>Que voulez-vous écouter ?</h1>
      <div class="tools">
        <button onclick={openFile}><Icon name="file" />Ouvrir un fichier</button>
        <button onclick={pasteText}><Icon name="paste" />Coller</button>
        {#if draft}<button class="quiet" onclick={() => (draft = "")}>Effacer</button>{/if}
      </div>
    {:else}
      <h1 class="doc-title">{title === "presse-papiers" ? "Texte copié" : title}</h1>
      <div class="tools">
        <button onclick={editText}><Icon name="edit" />Modifier le texte</button>
        <button onclick={exportAudio} disabled={!!exporting}>
          <Icon name="download" />{exporting ? `Export… ${exporting.done}/${exporting.total}` : "Enregistrer en MP3"}
        </button>
      </div>
    {/if}
  </header>

  <div class="body" bind:this={readerEl}>
    {#if mode === "edit"}
      <div class="column">
        <textarea
          class="input"
          bind:value={draft}
          placeholder="Collez ici un article, une page de cours ou une note…"
          spellcheck="false"
          aria-label="Texte à lire"
        ></textarea>
        <div class="start">
          <button class="primary big" onclick={() => startReading()} disabled={!draft.trim()}>
            <Icon name="play" />Lire
          </button>
          <p class="faint hint">
            Ailleurs sur votre ordinateur, copiez un texte puis appuyez sur <kbd>{shortcutLabel}</kbd> : LisMoi le lit
            aussitôt. Vous pouvez aussi glisser un PDF, un .docx ou une note Markdown dans cette fenêtre.
          </p>
        </div>
      </div>
    {:else}
      <article class="column text" lang="fr">
        {#each paragraphs as para}
          <p>
            {#each para as seg (seg.index)}
              <span
                class="seg"
                class:current={seg.index === current && !finished}
                class:done={seg.index < current || finished}
                role="button"
                tabindex="0"
                title="Lire à partir d'ici"
                onclick={() => jump(seg.index)}
                onkeydown={(e) => e.key === "Enter" && jump(seg.index)}>{seg.text}</span>{" "}
            {/each}
          </p>
        {/each}
        {#if finished}<p class="end faint">Lecture terminée.</p>{/if}
      </article>
    {/if}
  </div>

  <footer class="player" aria-label="Lecteur">
    <div class="transport">
      <button class="quiet" onclick={() => jump(current - 1)} disabled={mode !== "read" || current <= 0} aria-label="Passage précédent">
        <Icon name="prev" />
      </button>
      <button class="play" onclick={togglePlay} disabled={mode === "edit" && !draft.trim()}
        aria-label={playing ? "Pause" : "Lire"}>
        <Icon name={playing ? "pause" : "play"} size={22} />
      </button>
      <button class="quiet" onclick={() => jump(current + 1)} disabled={mode !== "read" || current >= segments.length - 1} aria-label="Passage suivant">
        <Icon name="next" />
      </button>
    </div>

    <div class="where">
      {#if error}
        <p class="err" role="alert"><Icon name="alert" />{error}</p>
      {:else if mode === "read"}
        <p>
          {#if waiting && app.engine.state === "starting"}Démarrage du moteur…
          {:else if waiting}Préparation du passage {current + 1}…
          {:else}Passage {Math.max(current, 0) + 1} sur {segments.length}{/if}
        </p>
        <div class="track" aria-hidden="true">
          <div class="buffered" style="width: {(readyCount / Math.max(1, segments.length)) * 100}%"></div>
          <div class="pos" style="left: {((Math.max(current, 0) + 0.5) / Math.max(1, segments.length)) * 100}%"></div>
        </div>
      {:else}
        <p class="faint">Prêt à lire</p>
      {/if}
    </div>

    <label class="field">
      <span class="faint">Voix</span>
      <select value={s.voice_id} onchange={(e) => changeVoice(e.currentTarget.value)}>
        {#each app.voices as v (v.id)}<option value={v.id}>{v.name}</option>{/each}
      </select>
    </label>
    <label class="field">
      <span class="faint">Vitesse</span>
      <select value={s.playback_rate} onchange={(e) => changeRate(Number(e.currentTarget.value))}>
        {#each rates as r}<option value={r}>{String(r).replace(".", ",")}×</option>{/each}
      </select>
    </label>
  </footer>

  {#if dragging}
    <div class="drop" aria-hidden="true"><p>Déposez le fichier pour l'importer</p></div>
  {/if}
</div>

<style>
  .reader { height: 100%; display: grid; grid-template-rows: auto 1fr auto; position: relative; }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 1rem; padding: 1.25rem 2rem 0.75rem; flex-wrap: wrap; }
  .doc-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 60%; }
  .tools { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .body { overflow-y: auto; padding: 0.5rem 2rem 3rem; }
  .column { max-width: 68ch; margin: 0 auto; }

  .input {
    width: 100%; min-height: 42vh; resize: vertical; padding: 1.1rem 1.25rem; border-radius: var(--r-md);
    font-family: var(--reading-font); font-size: var(--reading-size); line-height: var(--reading-leading);
  }
  .start { display: flex; gap: 1.25rem; align-items: flex-start; margin-top: 1rem; }
  .big { padding: 0.75rem 1.4rem; font-size: 1.1rem; flex: none; }
  .hint { font-size: 0.9rem; max-width: 44ch; }
  kbd { font-family: inherit; font-weight: 700; color: var(--ink); background: var(--surface); border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 4px; padding: 0 0.3rem; }

  .text { font-family: var(--reading-font); font-size: var(--reading-size); line-height: var(--reading-leading); word-spacing: 0.06em; }
  .text p { margin: 0 0 1.1em; }
  .seg { cursor: pointer; border-radius: 4px; padding: 0.12em 0; transition: background-color 0.25s, color 0.25s; -webkit-box-decoration-break: clone; box-decoration-break: clone; }
  .seg:hover { background: color-mix(in srgb, var(--ruler) 45%, transparent); }
  .seg.done { color: var(--ink-soft); }
  /* La réglette de lecture. */
  .seg.current { background: var(--ruler); box-shadow: 0 2px 0 var(--ruler-edge); color: var(--ink); padding: 0.12em 0.15em; }
  .end { font-size: 0.95rem; margin-top: 2rem; }

  .player {
    display: grid; grid-template-columns: auto 1fr auto auto; align-items: center; gap: 1.25rem;
    padding: 0.85rem 2rem; border-top: 1px solid var(--line); background: var(--surface);
  }
  .transport { display: flex; align-items: center; gap: 0.35rem; }
  .play { width: 48px; height: 48px; border-radius: 50%; justify-content: center; padding: 0; background: var(--accent); border-color: var(--accent); color: var(--accent-ink); }
  .play:hover:not(:disabled) { filter: brightness(1.06); }
  .where { min-width: 0; display: grid; gap: 0.35rem; font-size: 0.9rem; }
  .err { color: var(--danger); display: flex; gap: 0.4rem; align-items: flex-start; }
  .track { position: relative; height: 6px; background: var(--sunken); border-radius: var(--r-pill); }
  .buffered { position: absolute; inset: 0 auto 0 0; background: color-mix(in srgb, var(--accent) 55%, transparent); border-radius: inherit; transition: width 0.4s; }
  .pos { position: absolute; top: -3px; width: 4px; height: 12px; border-radius: 2px; background: var(--accent-strong); transition: left 0.3s; }
  .field { display: grid; gap: 0.15rem; font-size: 0.8rem; }
  .field select { font-size: 0.95rem; max-width: 15rem; }

  .drop { position: absolute; inset: 0.75rem; border: 3px dashed var(--accent-strong); border-radius: var(--r-md); background: color-mix(in srgb, var(--paper) 85%, transparent); display: grid; place-items: center; font-size: 1.3rem; font-weight: 700; pointer-events: none; }

  @media (max-width: 820px) {
    .player { grid-template-columns: auto 1fr; padding: 0.75rem 1rem; }
    .field { display: none; }
    .top, .body { padding-left: 1rem; padding-right: 1rem; }
    .start { flex-direction: column; }
  }
</style>
