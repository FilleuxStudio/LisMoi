//! Téléchargement des fichiers du modèle depuis Hugging Face.
//!
//! Le dépôt `Zyphra/ZONOS3-Mini` fait environ 30 Go, mais l'essentiel sert à l'entraînement et à la conversion
//! (checkpoints PyTorch, encodeurs, version WebGPU…). Pour lire du texte, il suffit de ~1,2 Go de fichiers GGUF.

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

pub const HF_REPO: &str = "Zyphra/ZONOS3-Mini";
/// Révision figée : les fichiers GGUF doivent correspondre à la version du moteur compilé (voir ENGINE_REV dans la CI).
pub const HF_REVISION: &str = "2921b8821772b0bd10a04456863d21abf9d2f283";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pack {
    /// Indispensable : backbone, décodeur rapide, encodeur de voix, pilotage de la voix, voix par défaut.
    Essential,
    /// Optionnel : décodeur pleine taille, un peu plus fidèle mais plus lent (+2,2 Go).
    HighQuality,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelFile {
    /// Chemin dans le dépôt, sous `gguf/`.
    pub path: &'static str,
    pub size: u64,
    pub pack: Pack,
}

/// Fichiers utilisés par LisMoi.
pub const FILES: &[ModelFile] = &[
    ModelFile { path: "backbone-ptq.gguf", size: 663_150_624, pack: Pack::Essential },
    ModelFile { path: "zac-keep2.gguf", size: 452_325_440, pack: Pack::Essential },
    ModelFile { path: "spk-encoder.gguf", size: 45_385_728, pack: Pack::Essential },
    ModelFile { path: "steer.gguf", size: 204_960, pack: Pack::Essential },
    ModelFile { path: "zac.gguf", size: 2_199_903_264, pack: Pack::HighQuality },
];

/// Voix fournies par Zyphra (empreintes de 896 octets chacune). Seule Gaspard est française ; les autres sont
/// proposées comme timbres de départ pour créer une voix française.
pub const BUILTIN_VOICES: &[(&str, &str, &str)] = &[
    // (identifiant, nom affiché, fichier d'empreinte)
    ("gaspard", "Gaspard (français, homme)", "voices/French/Gaspard_fr_M_1.embedding.npy"),
    ("liesel", "Liesel (allemand, femme)", "voices/German/Liesel_de_F_1.embedding.npy"),
    ("ginevra", "Ginevra (italien, femme)", "voices/Italian/Ginevra_it_F_1.embedding.npy"),
    ("ximena", "Ximena (espagnol, femme)", "voices/Spanish/Ximena_es_F_1.embedding.npy"),
    ("leonor", "Leonor (portugais, femme)", "voices/Portuguese/Leonor_pt_F_1.embedding.npy"),
    ("imogen", "Imogen (anglais, femme)", "voices/English/Imogen_en-British_F_1.embedding.npy"),
    ("savannah", "Savannah (anglais, femme)", "voices/English/Savannah_en-American_F_1.embedding.npy"),
    ("willow", "Willow (anglais, femme, douce)", "voices/English/Willow_en-asrm_F_1.embedding.npy"),
];

pub fn file_url(path: &str) -> String {
    format!("https://huggingface.co/{HF_REPO}/resolve/{HF_REVISION}/gguf/{path}")
}

/// État d'installation du modèle.
#[derive(Debug, Clone, Serialize)]
pub struct ModelStatus {
    pub essential_ready: bool,
    pub high_quality_ready: bool,
    pub essential_bytes: u64,
    pub high_quality_bytes: u64,
    pub dir: PathBuf,
}

fn is_complete(dir: &Path, path: &str, size: Option<u64>) -> bool {
    match std::fs::metadata(dir.join(path)) {
        Ok(m) => size.map(|s| m.len() == s).unwrap_or(m.len() > 0),
        Err(_) => false,
    }
}

pub fn status(dir: &Path) -> ModelStatus {
    let ok = |pack| FILES.iter().filter(|f| f.pack == pack).all(|f| is_complete(dir, f.path, Some(f.size)));
    let voices_ok = BUILTIN_VOICES.iter().all(|(_, _, p)| is_complete(dir, p, None));
    let bytes = |pack| FILES.iter().filter(|f| f.pack == pack).map(|f| f.size).sum();
    ModelStatus {
        essential_ready: ok(Pack::Essential) && voices_ok,
        high_quality_ready: ok(Pack::HighQuality),
        essential_bytes: bytes(Pack::Essential),
        high_quality_bytes: bytes(Pack::HighQuality),
        dir: dir.to_path_buf(),
    }
}

/// Place occupée par le modèle sur le disque (octets).
pub fn disk_usage(dir: &Path) -> u64 {
    fn walk(p: &Path) -> u64 {
        match std::fs::read_dir(p) {
            Ok(rd) => rd
                .flatten()
                .map(|e| match e.file_type() {
                    Ok(t) if t.is_dir() => walk(&e.path()),
                    _ => e.metadata().map(|m| m.len()).unwrap_or(0),
                })
                .sum(),
            Err(_) => 0,
        }
    }
    walk(dir)
}

/// Supprime les fichiers du modèle. Seuls les fichiers que LisMoi a téléchargés sont effacés : si le dossier a été
/// changé (LISMOI_MODELS), le reste de son contenu est conservé.
pub fn remove(dir: &Path) -> Result<()> {
    for f in FILES {
        for p in [dir.join(f.path), dir.join(format!("{}.part", f.path))] {
            if p.exists() {
                std::fs::remove_file(&p).with_context(|| format!("suppression de {}", p.display()))?;
            }
        }
    }
    let voices = dir.join("voices");
    if voices.exists() {
        std::fs::remove_dir_all(&voices)?;
    }
    // Retire le dossier s'il est désormais vide.
    let _ = std::fs::remove_dir(dir);
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub file: String,
    pub downloaded: u64,
    pub total: u64,
}

/// Télécharge un pack (reprise possible grâce aux fichiers `.part`).
pub async fn download<F>(dir: &Path, pack: Pack, mut on_progress: F) -> Result<()>
where
    F: FnMut(Progress) + Send,
{
    tokio::fs::create_dir_all(dir).await?;
    let client = reqwest::Client::builder().user_agent(concat!("LisMoi/", env!("CARGO_PKG_VERSION"))).build()?;

    let mut jobs: Vec<(String, Option<u64>)> =
        FILES.iter().filter(|f| f.pack == pack).map(|f| (f.path.to_string(), Some(f.size))).collect();
    if pack == Pack::Essential {
        jobs.extend(BUILTIN_VOICES.iter().map(|(_, _, p)| (p.to_string(), None)));
    }
    let total: u64 = jobs.iter().map(|(_, s)| s.unwrap_or(1024)).sum();
    let mut done_before: u64 = 0;

    for (path, size) in jobs {
        let dest = dir.join(&path);
        if is_complete(dir, &path, size) {
            done_before += size.unwrap_or(1024);
            on_progress(Progress { file: path.clone(), downloaded: done_before, total });
            continue;
        }
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let part = dest.with_extension(format!("{}.part", dest.extension().and_then(|e| e.to_str()).unwrap_or("")));
        let already = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
        let mut req = client.get(file_url(&path));
        if already > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={already}-"));
        }
        let resp = req.send().await.with_context(|| format!("téléchargement de {path}"))?;
        let status = resp.status();
        if !status.is_success() {
            bail!("téléchargement de {path} : HTTP {status}");
        }
        let resumed = status == reqwest::StatusCode::PARTIAL_CONTENT;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(&part)
            .await?;
        let mut got = if resumed { already } else { 0 };
        let mut stream = resp.bytes_stream();
        let mut last_emit = 0u64;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.with_context(|| format!("connexion interrompue pendant {path}"))?;
            file.write_all(&chunk).await?;
            got += chunk.len() as u64;
            if got - last_emit > 2_000_000 {
                last_emit = got;
                on_progress(Progress { file: path.clone(), downloaded: done_before + got, total });
            }
        }
        file.flush().await?;
        drop(file);
        if let Some(s) = size {
            if got != s {
                bail!("{path} : taille inattendue ({got} octets au lieu de {s}), relancez le téléchargement");
            }
        }
        tokio::fs::rename(&part, &dest).await?;
        done_before += size.unwrap_or(1024);
        on_progress(Progress { file: path.clone(), downloaded: done_before, total });
    }
    Ok(())
}
