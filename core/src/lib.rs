//! LisMoi — lecture à voix haute locale, avec une voix naturelle.
//!
//! Ce crate ne dépend pas de Tauri : il est utilisé par l'application de bureau et par `lismoi-cli`.

pub mod audio;
pub mod engine;
pub mod import;
pub mod models;
pub mod settings;
pub mod text;
pub mod voices;

use std::path::PathBuf;

/// Emplacements des binaires du moteur à côté d'un exécutable (disposition des « sidecars » Tauri).
pub struct Binaries {
    pub server: PathBuf,
    pub server_cpu: PathBuf,
    pub spk_encoder: PathBuf,
}

impl Binaries {
    pub fn beside(dir: &std::path::Path) -> Binaries {
        let exe = |n: &str| dir.join(format!("{n}{}", std::env::consts::EXE_SUFFIX));
        Binaries { server: exe("zonos3-server"), server_cpu: exe("zonos3-server-cpu"), spk_encoder: exe("spk-encoder-cli") }
    }
}

/// Assemble des segments audio avec les pauses voulues.
pub fn assemble(segments: &[(Vec<f32>, bool)], sentence_pause_ms: u32, paragraph_pause_ms: u32) -> Vec<f32> {
    let mut out = Vec::new();
    for (i, (pcm, ends_paragraph)) in segments.iter().enumerate() {
        out.extend_from_slice(pcm);
        if i + 1 < segments.len() {
            out.extend(audio::silence(if *ends_paragraph { paragraph_pause_ms } else { sentence_pause_ms }));
        }
    }
    out
}

/// Durée plausible (en secondes) pour lire `text` : on parle français entre ~10 et ~20 caractères par seconde.
fn plausible(text: &str, secs: f32) -> bool {
    let chars = text.chars().filter(|c| c.is_alphanumeric()).count() as f32;
    let min = (chars / 30.0).max(0.4); // deux fois plus rapide qu'une lecture rapide : la génération s'est arrêtée trop tôt
    let max = chars / 4.0 + 6.0; // beaucoup trop long : le modèle s'est emballé (répétitions, bruit)
    secs >= min && secs <= max
}

/// Lit un passage de manière robuste.
///
/// Comme tout modèle génératif, ZONOS3 s'arrête parfois trop tôt (quelques mots lus puis silence) ou s'emballe.
/// Avec une graine fixe, l'échec se reproduit à l'identique. On vérifie donc que la durée obtenue est plausible
/// pour la longueur du texte ; sinon on réessaie avec des graines voisines, puis, en dernier recours, phrase par phrase.
pub async fn synthesize_passage(
    engine: &engine::Engine,
    text: &str,
    voice: &engine::VoiceSpec,
    params: &engine::GenParams,
) -> anyhow::Result<Vec<f32>> {
    let mut best: Option<Vec<f32>> = None;
    for attempt in 0..3u64 {
        let mut p = params.clone();
        p.seed = params.seed.map(|s| s.wrapping_add(attempt * 7919));
        let pcm = tidy_segment(engine.generate(text, voice, &p).await?);
        let secs = pcm.len() as f32 / audio::SAMPLE_RATE as f32;
        if plausible(text, secs) {
            return Ok(pcm);
        }
        if best.as_ref().map(|b| pcm.len() > b.len()).unwrap_or(true) && secs <= text.chars().count() as f32 / 4.0 + 6.0 {
            best = Some(pcm);
        }
    }
    // Dernier recours : phrase par phrase (des textes plus courts échouent beaucoup moins).
    let parts = text::split(text, 120);
    if parts.len() > 1 {
        let mut out = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let mut pcm = Vec::new();
            for attempt in 0..2u64 {
                let mut p = params.clone();
                p.seed = params.seed.map(|s| s.wrapping_add(31 + attempt * 7919));
                pcm = tidy_segment(engine.generate(&part.text, voice, &p).await?);
                if plausible(&part.text, pcm.len() as f32 / audio::SAMPLE_RATE as f32) {
                    break;
                }
            }
            if i > 0 {
                out.extend(audio::silence(180));
            }
            out.extend(pcm);
        }
        return Ok(out);
    }
    Ok(best.unwrap_or_default())
}

/// Post-traitement d'un segment généré : retire les silences en bord et adoucit les raccords.
pub fn tidy_segment(pcm: Vec<f32>) -> Vec<f32> {
    let mut v = audio::trim_silence(&pcm, 0.004, 60).to_vec();
    audio::fade_edges(&mut v, 8);
    v
}
