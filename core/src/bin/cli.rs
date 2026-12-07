//! `lismoi-cli` : lecture d'un fichier ou d'un texte en ligne de commande (tests, scripts, usage avancé).
//!
//! Exemples :
//!   lismoi-cli --bin-dir ./binaries --models ~/LisMoi/models texte.pdf -o lecture.mp3
//!   lismoi-cli --voice claire --text "Bonjour, je suis Claire." -o bonjour.wav
//!   lismoi-cli --download

use anyhow::{bail, Context, Result};
use lismoi_core::{engine, import, models, settings::Settings, text, voices::VoiceStore, Binaries};
use std::path::PathBuf;
use std::time::Instant;

fn usage() -> ! {
    eprintln!(
        "usage: lismoi-cli [--download [--hq]] [--bin-dir DIR] [--models DIR] [--voices DIR]\n\
         \x20                 [--voice ID] [--cpu|--gpu] [--hq] [--seed N] [--control ID=DOSE]...\n\
         \x20                 [--clone AUDIO --name NOM] [--prepare-only]\n\
         \x20                 (FICHIER | --text \"…\") [-o SORTIE.wav|.mp3]"
    );
    std::process::exit(2)
}

#[tokio::main]
async fn main() -> Result<()> {
    // Même dossier que l'application de bureau, pour partager le modèle et les voix.
    let data = dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("fr.lismoi.app");
    let mut models_dir = std::env::var_os("LISMOI_MODELS").map(PathBuf::from).unwrap_or_else(|| data.join("models"));
    let mut voices_dir = data.join("voices");
    let mut bin_dir = std::env::current_exe()?.parent().unwrap().to_path_buf();
    let (mut input, mut inline, mut out) = (None::<PathBuf>, None::<String>, PathBuf::from("lecture.wav"));
    let mut s = Settings::default();
    let (mut download, mut hq, mut prepare_only) = (false, false, false);
    let mut extra_controls = Vec::<(String, f32)>::new();
    let (mut clone, mut clone_name) = (None::<PathBuf>, None::<String>);

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| usage());
        match a.as_str() {
            "--download" => download = true,
            "--hq" => hq = true,
            "--bin-dir" => bin_dir = val().into(),
            "--models" => models_dir = val().into(),
            "--voices" => voices_dir = val().into(),
            "--voice" => s.voice_id = val(),
            "--cpu" => s.device = engine::Device::Cpu,
            "--gpu" => s.device = engine::Device::Gpu,
            "--seed" => s.gen.seed = Some(val().parse()?),
            "--control" => {
                let v = val();
                let (k, d) = v.split_once('=').context("--control ID=DOSE")?;
                extra_controls.push((k.to_string(), d.parse()?));
            }
            "--clone" => clone = Some(val().into()),
            "--name" => clone_name = Some(val()),
            "--prepare-only" => prepare_only = true,
            "--text" => inline = Some(val()),
            "-o" | "--out" => out = val().into(),
            "-h" | "--help" => usage(),
            _ if !a.starts_with('-') => input = Some(a.into()),
            _ => usage(),
        }
    }

    if download {
        for pack in [Some(models::Pack::Essential), hq.then_some(models::Pack::HighQuality)].into_iter().flatten() {
            models::download(&models_dir, pack, |p| eprint!("\r{:>5.1} %  {}            ", p.downloaded as f64 * 100.0 / p.total as f64, p.file))
                .await?;
            eprintln!();
        }
        eprintln!("Modèle prêt dans {}", models_dir.display());
        if input.is_none() && inline.is_none() {
            return Ok(());
        }
    }

    // Texte → segments
    let (raw, markdown) = match (&input, &inline) {
        (_, Some(t)) => (t.clone(), false),
        (Some(p), None) => {
            let im = import::import(p)?;
            (im.text, im.markdown)
        }
        (None, None) if clone.is_some() => (String::new(), false),
        _ => usage(),
    };
    let mut clean = s.clean.clone();
    clean.markdown = markdown;
    let segments = text::prepare(&raw, &clean, s.max_segment_chars);
    if prepare_only {
        for seg in &segments {
            println!("[{}{}] {}", seg.index, if seg.ends_paragraph { " ¶" } else { "" }, seg.text);
        }
        return Ok(());
    }

    let bins = Binaries::beside(&bin_dir);
    let store = VoiceStore::new(voices_dir, models_dir.clone());
    store.ensure_defaults()?;

    if let Some(audio) = clone {
        let name = clone_name.unwrap_or_else(|| "Ma voix".into());
        eprintln!("Clonage de « {name} » (vous confirmez avoir l'accord de la personne enregistrée)…");
        let v = store.clone_from_file(&bins.spk_encoder, &audio, &name, true, &std::env::temp_dir()).await?;
        eprintln!("Voix créée : {}", v.id);
        s.voice_id = v.id;
        if segments.is_empty() {
            return Ok(());
        }
    }

    if !models::status(&models_dir).essential_ready {
        bail!("modèle absent : lancez d'abord `lismoi-cli --download`");
    }
    let mut voice = store.spec(&s.voice_id)?;
    for (k, d) in extra_controls {
        voice.controls.insert(k, d);
    }
    s.gen.high_quality_decoder = hq;

    let t0 = Instant::now();
    let eng = engine::Engine::start(&engine::EngineConfig {
        server_bin: bins.server.clone(),
        fallback_bin: Some(bins.server_cpu.clone()),
        model_dir: models_dir.clone(),
        device: s.device,
        high_quality_decoder: hq,
        log_file: Some(std::env::temp_dir().join("lismoi-engine.log")),
    })
    .await?;
    eprintln!("Moteur prêt en {:.1} s (calcul : {})", t0.elapsed().as_secs_f32(), eng.backend);

    let mut parts = Vec::new();
    let (mut audio_secs, t1) = (0f32, Instant::now());
    for seg in &segments {
        let ts = Instant::now();
        let pcm = lismoi_core::synthesize_passage(&eng, &seg.text, &voice, &s.gen).await?;
        let d = pcm.len() as f32 / 44_100.0;
        audio_secs += d;
        eprintln!("[{}/{}] {:.1} s d'audio en {:.1} s — {}", seg.index + 1, segments.len(), d, ts.elapsed().as_secs_f32(), seg.text);
        parts.push((pcm, seg.ends_paragraph));
    }
    let wall = t1.elapsed().as_secs_f32();
    eprintln!(
        "Total : {:.1} s d'audio en {:.1} s ({:.2}× le temps réel)",
        audio_secs,
        wall,
        audio_secs / wall.max(0.001)
    );
    let all = lismoi_core::assemble(&parts, s.sentence_pause_ms, s.paragraph_pause_ms);
    match out.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "mp3" => lismoi_core::audio::write_mp3(&out, &all, s.mp3_kbps)?,
        _ => lismoi_core::audio::write_wav(&out, &all)?,
    }
    if let Some(f0) = lismoi_core::audio::median_pitch_hz(&all) {
        eprintln!("Hauteur médiane de la voix : {f0:.0} Hz");
    }
    eprintln!("Écrit : {}", out.display());
    eng.stop().await;
    Ok(())
}
