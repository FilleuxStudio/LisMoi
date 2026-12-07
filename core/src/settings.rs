//! Réglages de l'application (enregistrés en JSON dans le dossier de configuration).

use crate::engine::{Device, GenParams};
use crate::text::CleanOptions;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub voice_id: String,
    /// Vitesse de lecture dans le lecteur (1 = normal). Ne change pas l'audio exporté.
    pub playback_rate: f32,
    /// Pause entre deux phrases et entre deux paragraphes (ms).
    pub sentence_pause_ms: u32,
    pub paragraph_pause_ms: u32,
    /// Longueur maximale d'un segment lu d'un seul tenant.
    pub max_segment_chars: usize,
    pub clean: CleanOptions,
    pub gen: GenParams,
    pub device: Device,
    /// Raccourci global « lire le presse-papiers ».
    pub shortcut: String,
    pub shortcut_enabled: bool,
    // Affichage
    pub theme: String,
    pub dyslexia_font: bool,
    pub font_size: u32,
    pub line_height: f32,
    pub follow_reading: bool,
    pub mp3_kbps: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            voice_id: "claire".into(),
            playback_rate: 1.0,
            sentence_pause_ms: 250,
            paragraph_pause_ms: 650,
            max_segment_chars: 260,
            clean: CleanOptions::default(),
            gen: GenParams::default(),
            device: Device::Auto,
            shortcut: "CommandOrControl+Shift+L".into(),
            shortcut_enabled: true,
            theme: "system".into(),
            dyslexia_font: true,
            font_size: 20,
            line_height: 1.8,
            follow_reading: true,
            mp3_kbps: 128,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}
