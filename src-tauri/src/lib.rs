//! Application de bureau LisMoi (Tauri 2).
//!
//! Toute la logique métier est dans `lismoi-core` ; ce fichier expose des commandes à l'interface et gère
//! l'état : moteur lancé, lecture en cours, réglages, raccourci global.

use lismoi_core::engine::{Engine, EngineConfig, VoiceSpec};
use lismoi_core::models::{self, Pack};
use lismoi_core::settings::Settings;
use lismoi_core::text::{self, Segment};
use lismoi_core::voices::{Voice, VoiceKind, VoiceStore};
use lismoi_core::{audio, import, Binaries};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

type CmdResult<T> = Result<T, String>;
fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

struct Paths {
    data: PathBuf,
    models: PathBuf,
    voices: PathBuf,
    settings: PathBuf,
    bins: PathBuf,
}

#[derive(Default)]
struct Job {
    id: u64,
    segments: Vec<Segment>,
    audio: HashMap<usize, Arc<Vec<f32>>>,
    voice_id: String,
}

#[derive(Clone, Serialize, Default)]
struct EngineStatus {
    /// stopped | starting | ready | error
    state: String,
    backend: String,
    error: String,
}

struct AppState {
    paths: Paths,
    settings: Mutex<Settings>,
    engine: tokio::sync::Mutex<Option<Arc<Engine>>>,
    engine_status: Mutex<EngineStatus>,
    job: Mutex<Job>,
    /// Incrémenté à chaque nouvelle synthèse : la boucle précédente s'arrête d'elle-même.
    synth_gen: AtomicU64,
    next_job: AtomicU64,
}

impl AppState {
    fn store(&self) -> VoiceStore {
        VoiceStore::new(self.paths.voices.clone(), self.paths.models.clone())
    }
    fn bins(&self) -> Binaries {
        Binaries::beside(&self.paths.bins)
    }
}

fn set_engine_status(app: &AppHandle, st: EngineStatus) {
    let state = app.state::<AppState>();
    *state.engine_status.lock().unwrap() = st.clone();
    let _ = app.emit("engine-status", st);
}

// ------------------------------------------------------------------------------------------- Infos générales

#[derive(Serialize)]
struct AppInfo {
    version: String,
    models: models::ModelStatus,
    settings: Settings,
    voices: Vec<Voice>,
    engine: EngineStatus,
    data_dir: PathBuf,
    engine_installed: bool,
}

#[tauri::command]
fn app_info(state: State<AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        models: models::status(&state.paths.models),
        settings: state.settings.lock().unwrap().clone(),
        voices: state.store().list(),
        engine: state.engine_status.lock().unwrap().clone(),
        data_dir: state.paths.data.clone(),
        engine_installed: state.bins().server.exists() || state.bins().server_cpu.exists(),
    }
}

// ------------------------------------------------------------------------------------------- Modèle

#[tauri::command]
async fn download_models(app: AppHandle, high_quality: bool) -> CmdResult<()> {
    let dir = app.state::<AppState>().paths.models.clone();
    let packs = if high_quality { vec![Pack::Essential, Pack::HighQuality] } else { vec![Pack::Essential] };
    for pack in packs {
        let a = app.clone();
        models::download(&dir, pack, move |p| {
            let _ = a.emit("download-progress", p);
        })
        .await
        .map_err(err)?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------- Moteur

async fn ensure_engine(app: &AppHandle) -> CmdResult<Arc<Engine>> {
    let state = app.state::<AppState>();
    let mut guard = state.engine.lock().await;
    if let Some(e) = guard.as_ref() {
        return Ok(e.clone());
    }
    if !models::status(&state.paths.models).essential_ready {
        return Err("Le modèle n'est pas encore téléchargé.".into());
    }
    set_engine_status(app, EngineStatus { state: "starting".into(), ..Default::default() });
    let s = state.settings.lock().unwrap().clone();
    let bins = state.bins();
    let cfg = EngineConfig {
        server_bin: bins.server,
        fallback_bin: Some(bins.server_cpu),
        model_dir: state.paths.models.clone(),
        device: s.device,
        high_quality_decoder: s.gen.high_quality_decoder,
        log_file: Some(state.paths.data.join("moteur.log")),
    };
    match Engine::start(&cfg).await {
        Ok(e) => {
            let e = Arc::new(e);
            set_engine_status(app, EngineStatus { state: "ready".into(), backend: e.backend.clone(), error: String::new() });
            *guard = Some(e.clone());
            Ok(e)
        }
        Err(e) => {
            let msg = err(e);
            set_engine_status(app, EngineStatus { state: "error".into(), backend: String::new(), error: msg.clone() });
            Err(msg)
        }
    }
}

async fn stop_engine(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.synth_gen.fetch_add(1, Ordering::SeqCst);
    if let Some(e) = state.engine.lock().await.take() {
        if let Ok(e) = Arc::try_unwrap(e) {
            e.stop().await;
        }
    }
    set_engine_status(app, EngineStatus { state: "stopped".into(), ..Default::default() });
}

#[tauri::command]
async fn start_engine(app: AppHandle) -> CmdResult<EngineStatus> {
    ensure_engine(&app).await?;
    Ok(app.state::<AppState>().engine_status.lock().unwrap().clone())
}

#[tauri::command]
async fn restart_engine(app: AppHandle) -> CmdResult<EngineStatus> {
    stop_engine(&app).await;
    start_engine(app).await
}

// ------------------------------------------------------------------------------------------- Lecture

#[derive(Serialize)]
struct Prepared {
    job_id: u64,
    segments: Vec<Segment>,
}

/// Nettoie et découpe le texte ; démarre une nouvelle lecture (l'audio précédent est oublié).
#[tauri::command]
fn prepare_text(state: State<AppState>, text: String, markdown: bool) -> Prepared {
    let s = state.settings.lock().unwrap().clone();
    let mut opts = s.clean.clone();
    opts.markdown = markdown;
    let segments = text::prepare(&text, &opts, s.max_segment_chars);
    state.synth_gen.fetch_add(1, Ordering::SeqCst);
    let id = state.next_job.fetch_add(1, Ordering::SeqCst) + 1;
    *state.job.lock().unwrap() = Job { id, segments: segments.clone(), audio: HashMap::new(), voice_id: s.voice_id.clone() };
    Prepared { job_id: id, segments }
}


#[derive(Clone, Serialize)]
struct SegmentReady {
    job_id: u64,
    index: usize,
    duration: f32,
}

#[derive(Clone, Serialize)]
struct SynthError {
    job_id: u64,
    index: usize,
    message: String,
}

/// Lance (ou relance) la génération à partir du segment `from`, dans l'ordre, en sautant ce qui est déjà prêt.
#[tauri::command]
async fn synthesize(app: AppHandle, job_id: u64, from: usize) -> CmdResult<()> {
    let engine = ensure_engine(&app).await?;
    let state = app.state::<AppState>();
    let my_gen = state.synth_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let (voice_id, n) = {
        let job = state.job.lock().unwrap();
        if job.id != job_id {
            return Err("lecture périmée".into());
        }
        (job.voice_id.clone(), job.segments.len())
    };
    let voice = state.store().spec(&voice_id).map_err(err)?;
    let gen = state.settings.lock().unwrap().gen.clone();
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app2.state::<AppState>();
        // Ordre : de `from` à la fin, puis le début (si l'utilisateur a cliqué au milieu).
        let order: Vec<usize> = (from.min(n)..n).chain(0..from.min(n)).collect();
        for i in order {
            if state.synth_gen.load(Ordering::SeqCst) != my_gen {
                return;
            }
            let text = {
                let job = state.job.lock().unwrap();
                if job.id != job_id {
                    return;
                }
                if job.audio.contains_key(&i) {
                    continue;
                }
                job.segments[i].text.clone()
            };
            match lismoi_core::synthesize_passage(&engine, &text, &voice, &gen).await {
                Ok(pcm) => {
                    let duration = pcm.len() as f32 / audio::SAMPLE_RATE as f32;
                    {
                        let mut job = state.job.lock().unwrap();
                        if job.id != job_id {
                            return;
                        }
                        job.audio.insert(i, Arc::new(pcm));
                    }
                    let _ = app2.emit("segment-ready", SegmentReady { job_id, index: i, duration });
                }
                Err(e) => {
                    let _ = app2.emit("synth-error", SynthError { job_id, index: i, message: err(e) });
                    return;
                }
            }
        }
        let _ = app2.emit("synth-done", job_id);
    });
    Ok(())
}

#[tauri::command]
fn stop_synthesis(state: State<AppState>) {
    state.synth_gen.fetch_add(1, Ordering::SeqCst);
}

/// Audio d'un segment, en WAV, pour le lecteur de l'interface.
#[tauri::command]
fn segment_audio(state: State<AppState>, job_id: u64, index: usize) -> CmdResult<tauri::ipc::Response> {
    let pcm = {
        let job = state.job.lock().unwrap();
        if job.id != job_id {
            return Err("lecture périmée".into());
        }
        job.audio.get(&index).cloned().ok_or("segment pas encore prêt")?
    };
    Ok(tauri::ipc::Response::new(audio::wav_bytes(&pcm).map_err(err)?))
}

/// Exporte toute la lecture (génère d'abord les segments manquants).
#[tauri::command]
async fn export_audio(app: AppHandle, job_id: u64, path: String) -> CmdResult<String> {
    let engine = ensure_engine(&app).await?;
    let state = app.state::<AppState>();
    state.synth_gen.fetch_add(1, Ordering::SeqCst); // la lecture en arrière-plan laisse la place
    let (segments, voice_id) = {
        let job = state.job.lock().unwrap();
        if job.id != job_id {
            return Err("lecture périmée".into());
        }
        (job.segments.clone(), job.voice_id.clone())
    };
    let voice = state.store().spec(&voice_id).map_err(err)?;
    let s = state.settings.lock().unwrap().clone();
    let mut parts = Vec::with_capacity(segments.len());
    for seg in &segments {
        let existing = state.job.lock().unwrap().audio.get(&seg.index).cloned();
        let pcm = match existing {
            Some(p) => p,
            None => {
                let p = Arc::new(lismoi_core::synthesize_passage(&engine, &seg.text, &voice, &s.gen).await.map_err(err)?);
                let mut job = state.job.lock().unwrap();
                if job.id == job_id {
                    job.audio.insert(seg.index, p.clone());
                }
                let _ = app.emit("segment-ready", SegmentReady { job_id, index: seg.index, duration: p.len() as f32 / 44_100.0 });
                p
            }
        };
        parts.push(((*pcm).clone(), seg.ends_paragraph));
        let _ = app.emit("export-progress", (seg.index + 1, segments.len()));
    }
    let all = lismoi_core::assemble(&parts, s.sentence_pause_ms, s.paragraph_pause_ms);
    let path = PathBuf::from(path);
    let p2 = path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if p2.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("wav")).unwrap_or(false) {
            audio::write_wav(&p2, &all)
        } else {
            audio::write_mp3(&p2, &all, s.mp3_kbps)
        }
    })
    .await
    .map_err(err)?
    .map_err(err)?;
    Ok(path.display().to_string())
}

#[tauri::command]
fn import_file(path: String) -> CmdResult<import::Imported> {
    import::import(&PathBuf::from(path)).map_err(err)
}

// ------------------------------------------------------------------------------------------- Voix

#[tauri::command]
fn list_voices(state: State<AppState>) -> Vec<Voice> {
    state.store().list()
}

/// Écoute d'essai d'une voix (éventuellement avec des réglages de timbre non encore enregistrés).
#[tauri::command]
async fn preview_voice(
    app: AppHandle,
    voice_id: String,
    controls: Option<BTreeMap<String, f32>>,
    text: Option<String>,
) -> CmdResult<tauri::ipc::Response> {
    let engine = ensure_engine(&app).await?;
    let state = app.state::<AppState>();
    let mut spec: VoiceSpec = state.store().spec(&voice_id).map_err(err)?;
    if let Some(c) = controls {
        spec.controls = c;
    }
    let gen = state.settings.lock().unwrap().gen.clone();
    let text = text.unwrap_or_else(|| {
        "Bonjour ! Je vais vous lire vos textes, vos articles et vos notes, à votre rythme. Vous pouvez m'arrêter quand vous voulez.".into()
    });
    let pcm = lismoi_core::synthesize_passage(&engine, &text, &spec, &gen).await.map_err(err)?;
    Ok(tauri::ipc::Response::new(audio::wav_bytes(&pcm).map_err(err)?))
}

#[tauri::command]
fn save_designed_voice(
    state: State<AppState>,
    id: Option<String>,
    name: String,
    base: String,
    controls: BTreeMap<String, f32>,
    description: Option<String>,
) -> CmdResult<Voice> {
    if name.trim().is_empty() {
        return Err("Donnez un nom à la voix.".into());
    }
    let store = state.store();
    let base_voice = store.get(&base).ok_or("voix de base inconnue")?;
    if base_voice.kind == VoiceKind::Designed {
        return Err("Choisissez une voix fournie ou clonée comme base.".into());
    }
    let v = Voice {
        id: id.unwrap_or_else(|| VoiceStore::new_id(&name)),
        name: name.trim().into(),
        kind: VoiceKind::Designed,
        base: Some(base),
        controls: controls.into_iter().filter(|(_, d)| d.abs() > 1e-3).collect(),
        consent: false,
        description: description.unwrap_or_default(),
    };
    store.save(&v, None).map_err(err)?;
    Ok(v)
}

#[tauri::command]
async fn clone_voice(app: AppHandle, path: String, name: String, consent: bool) -> CmdResult<Voice> {
    let state = app.state::<AppState>();
    if name.trim().is_empty() {
        return Err("Donnez un nom à la voix.".into());
    }
    let spk = state.bins().spk_encoder;
    let work = state.paths.data.join("tmp");
    state.store().clone_from_file(&spk, &PathBuf::from(path), &name, consent, &work).await.map_err(err)
}

#[tauri::command]
fn delete_voice(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store().delete(&id).map_err(err)?;
    let mut s = state.settings.lock().unwrap();
    if s.voice_id == id {
        s.voice_id = "claire".into();
        let _ = s.save(&state.paths.settings);
    }
    Ok(())
}

#[derive(Serialize)]
struct Control {
    id: String,
    label: String,
    group: String,
    min: f32,
    max: f32,
    hint: String,
}

/// Réglages de timbre proposés dans le créateur de voix (sous-ensemble lisible de `GET /v2/controls`).
#[tauri::command]
async fn voice_controls(app: AppHandle) -> CmdResult<Vec<Control>> {
    let engine = ensure_engine(&app).await?;
    let raw = engine.controls().await.map_err(err)?;
    let curated: &[(&str, &str, &str, f32, f32, &str)] = &[
        ("identity.gender", "Masculin ↔ Féminin", "Identité", -2.5, 2.5, "Vers la droite : voix plus féminine"),
        ("identity.age", "Jeune ↔ Âgée", "Identité", -2.5, 2.5, "Vers la droite : voix plus âgée"),
        ("accents_l1.fra", "Accent français", "Identité", 0.0, 2.5, "Utile pour une voix de base étrangère"),
        ("pitch.pitch", "Grave ↔ Aiguë", "Timbre", -2.0, 2.0, "Hauteur de la voix"),
        ("pitch.pitch_range", "Mélodie", "Timbre", -2.0, 2.0, "Intonation plus plate ↔ plus chantante"),
        ("texture.soft", "Douceur", "Timbre", 0.0, 3.0, "Voix plus douce, plus feutrée"),
        ("texture.deep", "Profondeur", "Timbre", 0.0, 3.0, "Voix plus profonde"),
        ("texture.husky", "Voix voilée", "Timbre", 0.0, 3.0, ""),
        ("texture.authoritative", "Assurance", "Timbre", 0.0, 3.0, "Ton plus affirmé"),
        ("room.clean", "Son studio", "Timbre", 0.0, 3.0, "Son plus propre, moins de réverbération"),
        ("emotions.serene", "Sérénité", "Diction", 0.0, 3.0, "Lecture plus apaisée"),
        ("expressive.expressive", "Expressivité", "Diction", -2.0, 2.0, "Plus neutre ↔ plus vivante"),
        ("mood.clarity", "Articulation", "Diction", -2.0, 2.0, "Diction plus nette"),
        ("delivery.tempo", "Débit", "Diction", -2.0, 2.0, "Plus lent ↔ plus rapide"),
    ];
    let available = raw.get("directions").and_then(|d| d.as_object()).cloned().unwrap_or_default();
    Ok(curated
        .iter()
        .filter(|(id, ..)| available.contains_key(*id))
        .map(|(id, label, group, min, max, hint)| Control {
            id: id.to_string(),
            label: label.to_string(),
            group: group.to_string(),
            min: *min,
            max: *max,
            hint: hint.to_string(),
        })
        .collect())
}

// ------------------------------------------------------------------------------------------- Réglages

#[tauri::command]
async fn save_settings(app: AppHandle, settings: Settings) -> CmdResult<Settings> {
    let state = app.state::<AppState>();
    let old = state.settings.lock().unwrap().clone();
    settings.save(&state.paths.settings).map_err(err)?;
    *state.settings.lock().unwrap() = settings.clone();
    {
        let mut job = state.job.lock().unwrap();
        if job.voice_id != settings.voice_id {
            job.voice_id = settings.voice_id.clone();
            job.audio.clear();
        }
    }
    #[cfg(desktop)]
    if old.shortcut != settings.shortcut || old.shortcut_enabled != settings.shortcut_enabled {
        register_shortcut(&app, &settings).map_err(err)?;
    }
    let engine_changed = old.device != settings.device || old.gen.high_quality_decoder != settings.gen.high_quality_decoder;
    let gen_changed = serde_json::to_value(&old.gen).ok() != serde_json::to_value(&settings.gen).ok();
    if gen_changed {
        state.job.lock().unwrap().audio.clear();
    }
    if engine_changed && state.engine.lock().await.is_some() {
        stop_engine(&app).await;
    }
    Ok(settings)
}

#[tauri::command]
fn reset_settings(state: State<AppState>) -> CmdResult<Settings> {
    let s = Settings::default();
    s.save(&state.paths.settings).map_err(err)?;
    *state.settings.lock().unwrap() = s.clone();
    Ok(s)
}

#[derive(Serialize)]
struct Storage {
    models_bytes: u64,
    data_bytes: u64,
    models_dir: PathBuf,
    data_dir: PathBuf,
}

#[tauri::command]
fn storage_info(state: State<AppState>) -> Storage {
    let models_bytes = models::disk_usage(&state.paths.models);
    let mut data_bytes = models::disk_usage(&state.paths.data);
    if !state.paths.models.starts_with(&state.paths.data) {
        data_bytes += models_bytes;
    }
    Storage { models_bytes, data_bytes, models_dir: state.paths.models.clone(), data_dir: state.paths.data.clone() }
}

/// Supprime le modèle (`what = "models"`) ou toutes les données de LisMoi (`what = "all"` : modèle, voix créées et
/// clonées, réglages, journaux). À utiliser avant de désinstaller l'application.
#[tauri::command]
async fn delete_data(app: AppHandle, what: String) -> CmdResult<()> {
    stop_engine(&app).await;
    let state = app.state::<AppState>();
    *state.job.lock().unwrap() = Job::default();
    models::remove(&state.paths.models).map_err(err)?;
    if what == "all" {
        for d in [&state.paths.voices, &state.paths.data.join("tmp")] {
            if d.exists() {
                std::fs::remove_dir_all(d).map_err(err)?;
            }
        }
        let _ = std::fs::remove_file(state.paths.data.join("moteur.log"));
        let _ = std::fs::remove_file(&state.paths.settings);
        *state.settings.lock().unwrap() = Settings::default();
        // Les voix par défaut (Claire, Léa, Hélène) sont recréées pour que l'app reste utilisable.
        state.store().ensure_defaults().map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
fn engine_log(state: State<AppState>) -> String {
    std::fs::read_to_string(state.paths.data.join("moteur.log")).unwrap_or_default()
}

// ------------------------------------------------------------------------------------------- Raccourci global

#[cfg(desktop)]
fn register_shortcut(app: &AppHandle, s: &Settings) -> anyhow::Result<()> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if s.shortcut_enabled && !s.shortcut.trim().is_empty() {
        gs.register(s.shortcut.as_str()).map_err(|e| anyhow::anyhow!("raccourci « {} » indisponible : {e}", s.shortcut))?;
    }
    Ok(())
}

#[cfg(desktop)]
fn on_shortcut(app: &AppHandle) {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    let text = app.clipboard().read_text().unwrap_or_default();
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    let _ = app.emit("read-clipboard", text);
}

// ------------------------------------------------------------------------------------------- Démarrage

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }))
            .plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(|app, _shortcut, event| {
                        if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                            on_shortcut(app);
                        }
                    })
                    .build(),
            );
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let config = app.path().app_config_dir()?;
            let bins = std::env::current_exe()?.parent().map(PathBuf::from).unwrap_or_default();
            let paths = Paths {
                models: std::env::var_os("LISMOI_MODELS").map(PathBuf::from).unwrap_or_else(|| data.join("models")),
                voices: data.join("voices"),
                settings: config.join("settings.json"),
                data,
                bins,
            };
            std::fs::create_dir_all(&paths.data)?;
            let settings = Settings::load(&paths.settings);
            let store = VoiceStore::new(paths.voices.clone(), paths.models.clone());
            store.ensure_defaults()?;
            #[cfg(desktop)]
            if let Err(e) = register_shortcut(app.handle(), &settings) {
                eprintln!("{e:#}");
            }
            app.manage(AppState {
                paths,
                settings: Mutex::new(settings),
                engine: tokio::sync::Mutex::new(None),
                engine_status: Mutex::new(EngineStatus { state: "stopped".into(), ..Default::default() }),
                job: Mutex::new(Job::default()),
                synth_gen: AtomicU64::new(0),
                next_job: AtomicU64::new(0),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            download_models,
            start_engine,
            restart_engine,
            prepare_text,
            synthesize,
            stop_synthesis,
            segment_audio,
            export_audio,
            import_file,
            list_voices,
            preview_voice,
            save_designed_voice,
            clone_voice,
            delete_voice,
            voice_controls,
            save_settings,
            reset_settings,
            engine_log,
            storage_info,
            delete_data,
        ])
        .build(tauri::generate_context!())
        .expect("erreur au démarrage de LisMoi")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let app = app.clone();
                tauri::async_runtime::block_on(async move { stop_engine(&app).await });
            }
        });
}
