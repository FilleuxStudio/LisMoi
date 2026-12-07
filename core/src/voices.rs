//! Bibliothèque de voix : voix fournies, voix créées (timbre réglé) et voix clonées (avec consentement).

use crate::models::BUILTIN_VOICES;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceKind {
    /// Fournie avec le modèle.
    Builtin,
    /// Créée dans LisMoi à partir d'une voix de base et de réglages (genre, âge, douceur…).
    Designed,
    /// Clonée à partir d'un enregistrement.
    Cloned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub kind: VoiceKind,
    /// Voix de départ (pour une voix créée).
    #[serde(default)]
    pub base: Option<String>,
    /// Réglages de timbre (identifiants de `GET /v2/controls` → dose).
    #[serde(default)]
    pub controls: BTreeMap<String, f32>,
    /// Pour une voix clonée : la personne a donné son accord.
    #[serde(default)]
    pub consent: bool,
    #[serde(default)]
    pub description: String,
}

/// Voix créées par défaut au premier lancement : des voix françaises féminines construites à partir de
/// Gaspard (seule voix française fournie) en déplaçant le timbre, sans copier la voix de qui que ce soit.
pub fn default_designed() -> Vec<Voice> {
    let mk = |id: &str, name: &str, desc: &str, ctrls: &[(&str, f32)]| Voice {
        id: id.into(),
        name: name.into(),
        kind: VoiceKind::Designed,
        base: Some("gaspard".into()),
        controls: ctrls.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        consent: false,
        description: desc.into(),
    };
    vec![
        mk("claire", "Claire", "Voix féminine posée, idéale pour les longs textes.", &[("identity.gender", 1.6), ("identity.age", -0.3)]),
        mk("lea", "Léa", "Voix féminine jeune et dynamique.", &[("identity.gender", 1.6), ("identity.age", -1.2)]),
        mk("helene", "Hélène", "Voix féminine douce et grave.", &[("identity.gender", 1.3), ("identity.age", 0.6)]),
    ]
}

pub struct VoiceStore {
    pub dir: PathBuf,
    pub model_dir: PathBuf,
}

impl VoiceStore {
    pub fn new(dir: PathBuf, model_dir: PathBuf) -> Self {
        Self { dir, model_dir }
    }

    fn voice_dir(&self, id: &str) -> PathBuf {
        self.dir.join(id)
    }

    /// Crée les voix par défaut si la bibliothèque est vide.
    pub fn ensure_defaults(&self) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        for v in default_designed() {
            if !self.voice_dir(&v.id).join("voice.json").exists() {
                self.save(&v, None)?;
            }
        }
        Ok(())
    }

    pub fn list(&self) -> Vec<Voice> {
        let mut out: Vec<Voice> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                if let Ok(s) = std::fs::read_to_string(e.path().join("voice.json")) {
                    if let Ok(v) = serde_json::from_str::<Voice>(&s) {
                        out.push(v);
                    }
                }
            }
        }
        // Les voix créées d'abord, puis les clonées ; les voix fournies sont ajoutées à la fin.
        out.sort_by_key(|v| {
            let rank = match v.kind {
                VoiceKind::Designed => 0,
                VoiceKind::Cloned => 1,
                VoiceKind::Builtin => 2,
            };
            (rank, v.name.to_lowercase())
        });
        out.extend(BUILTIN_VOICES.iter().map(|(id, name, _)| Voice {
            id: id.to_string(),
            name: name.to_string(),
            kind: VoiceKind::Builtin,
            base: None,
            controls: BTreeMap::new(),
            consent: false,
            description: "Voix fournie avec le modèle.".into(),
        }));
        out
    }

    pub fn get(&self, id: &str) -> Option<Voice> {
        self.list().into_iter().find(|v| v.id == id)
    }

    /// Empreinte .npy d'une voix (en suivant la voix de base pour une voix créée).
    pub fn embedding(&self, id: &str) -> Result<Vec<u8>> {
        if let Some((_, _, p)) = BUILTIN_VOICES.iter().find(|(bid, _, _)| *bid == id) {
            return std::fs::read(self.model_dir.join(p)).with_context(|| format!("empreinte de la voix {id} manquante"));
        }
        let own = self.voice_dir(id).join("embedding.npy");
        if own.exists() {
            return Ok(std::fs::read(own)?);
        }
        let v = self.get(id).with_context(|| format!("voix inconnue : {id}"))?;
        match v.base {
            Some(base) if base != id => self.embedding(&base),
            _ => bail!("la voix {id} n'a pas d'empreinte"),
        }
    }

    pub fn spec(&self, id: &str) -> Result<crate::engine::VoiceSpec> {
        let v = self.get(id).with_context(|| format!("voix inconnue : {id}"))?;
        Ok(crate::engine::VoiceSpec { embedding_npy: self.embedding(id)?, controls: v.controls })
    }

    pub fn save(&self, v: &Voice, embedding_npy: Option<&[u8]>) -> Result<()> {
        if BUILTIN_VOICES.iter().any(|(id, _, _)| *id == v.id) {
            bail!("les voix fournies ne peuvent pas être modifiées");
        }
        let d = self.voice_dir(&v.id);
        std::fs::create_dir_all(&d)?;
        std::fs::write(d.join("voice.json"), serde_json::to_vec_pretty(v)?)?;
        if let Some(e) = embedding_npy {
            std::fs::write(d.join("embedding.npy"), e)?;
        }
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        if BUILTIN_VOICES.iter().any(|(bid, _, _)| *bid == id) {
            bail!("les voix fournies ne peuvent pas être supprimées");
        }
        let d = self.voice_dir(id);
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        Ok(())
    }

    pub fn new_id(name: &str) -> String {
        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let short = &uuid::Uuid::new_v4().to_string()[..6];
        format!("{}-{short}", if slug.is_empty() { "voix".into() } else { slug })
    }

    /// Clone une voix depuis un fichier audio. `consent` doit être vrai : on n'enregistre que sa propre voix ou celle
    /// d'une personne qui a donné son accord.
    pub async fn clone_from_file(
        &self,
        spk_cli: &Path,
        audio_path: &Path,
        name: &str,
        consent: bool,
        work_dir: &Path,
    ) -> Result<Voice> {
        if !consent {
            bail!("le clonage nécessite l'accord de la personne dont c'est la voix");
        }
        let path = audio_path.to_path_buf();
        let samples = tokio::task::spawn_blocking(move || crate::audio::decode_file_mono(&path)).await??;
        let trimmed = crate::audio::trim_silence(&samples, 0.01, 200);
        let secs = trimmed.len() as f32 / crate::audio::SAMPLE_RATE as f32;
        if secs < 3.0 {
            bail!("l'enregistrement est trop court ({secs:.1} s) : il faut au moins 3 secondes de parole, idéalement 10 à 30");
        }
        let max = crate::audio::SAMPLE_RATE as usize * 60; // le modèle utilise au plus 60 s de référence
        let trimmed = &trimmed[..trimmed.len().min(max)];
        let emb = crate::engine::embed_voice(spk_cli, &self.model_dir, trimmed, work_dir).await?;
        let v = Voice {
            id: Self::new_id(name),
            name: name.trim().to_string(),
            kind: VoiceKind::Cloned,
            base: None,
            controls: BTreeMap::new(),
            consent: true,
            description: format!("Clonée depuis un enregistrement de {secs:.0} s."),
        };
        self.save(&v, Some(&emb))?;
        Ok(v)
    }
}
