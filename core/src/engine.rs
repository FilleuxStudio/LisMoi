//! Pilotage du moteur ZONOS3 (`zonos3-server`, C++/ggml) lancé en processus local.
//!
//! LisMoi ne réimplémente pas le réseau de neurones : il lance le serveur natif de Zyphra sur 127.0.0.1 et lui
//! parle en HTTP (`POST /v2/generate`). Changer de modèle plus tard = changer ce module, pas l'application.

use anyhow::{anyhow, bail, Context, Result};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};

/// Où calculer : carte graphique (Metal sur Mac, Vulkan ailleurs) ou processeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    #[default]
    Auto,
    Gpu,
    Cpu,
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// Exécutable principal (build GPU).
    pub server_bin: PathBuf,
    /// Exécutable de secours (build CPU seul), utilisé si le premier ne démarre pas (pas de pilote Vulkan…).
    pub fallback_bin: Option<PathBuf>,
    pub model_dir: PathBuf,
    pub device: Device,
    /// Charge aussi le décodeur pleine taille s'il est présent.
    pub high_quality_decoder: bool,
    pub log_file: Option<PathBuf>,
}

/// Paramètres de génération exposés dans les réglages avancés.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GenParams {
    pub temperature: f32,
    pub top_p: f32,
    pub topk: u32,
    pub repetition_penalty: f32,
    /// Graine fixe : même voix et même rendu d'un segment à l'autre. `None` = aléatoire.
    pub seed: Option<u64>,
    /// Guidage vers la voix (1 = désactivé ; 1,5 renforce la ressemblance mais double le calcul).
    pub speaker_cfg_scale: f32,
    /// Débit de parole visé, en octets UTF-8 par seconde (None = naturel).
    pub speaking_rate: Option<f32>,
    /// Utilise le décodeur pleine taille (si téléchargé).
    pub high_quality_decoder: bool,
    pub language: String,
}

impl Default for GenParams {
    fn default() -> Self {
        Self {
            temperature: 0.75,
            top_p: 0.69,
            topk: 80,
            repetition_penalty: 2.4,
            seed: Some(1234),
            speaker_cfg_scale: 1.0,
            speaking_rate: None,
            high_quality_decoder: false,
            language: "fr_fr".into(),
        }
    }
}

/// Une voix prête à l'emploi pour le moteur : une empreinte (192 flottants) + des réglages de timbre optionnels.
#[derive(Debug, Clone, Default)]
pub struct VoiceSpec {
    pub embedding_npy: Vec<u8>,
    pub controls: BTreeMap<String, f32>,
}

pub struct Engine {
    child: Child,
    base: String,
    http: reqwest::Client,
    pub backend: String,
    pub decoders: Vec<String>,
    pub controls_available: bool,
}

fn free_port() -> Result<u16> {
    let l = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(l.local_addr()?.port())
}

impl Engine {
    /// Lance le moteur et attend qu'il soit prêt (chargement du modèle : quelques secondes).
    pub async fn start(cfg: &EngineConfig) -> Result<Engine> {
        match Self::start_with(&cfg.server_bin, cfg).await {
            Ok(e) => Ok(e),
            Err(first) => match &cfg.fallback_bin {
                Some(fb) if fb.exists() && fb != &cfg.server_bin => Self::start_with(fb, cfg)
                    .await
                    .map_err(|second| anyhow!("{first:#}\nEssai en mode processeur : {second:#}")),
                _ => Err(first),
            },
        }
    }

    async fn start_with(bin: &Path, cfg: &EngineConfig) -> Result<Engine> {
        if !bin.exists() {
            bail!("moteur introuvable : {}", bin.display());
        }
        let backbone = cfg.model_dir.join("backbone-ptq.gguf");
        if !backbone.exists() {
            bail!("modèle non téléchargé ({})", backbone.display());
        }
        let port = free_port()?;
        let mut cmd = Command::new(bin);
        cmd.arg(&backbone).args(["--host", "127.0.0.1", "--port", &port.to_string()]);
        // Deux emplacements : permet le guidage vers la voix (speaker_cfg_scale > 1).
        cmd.args(["--batch", "2"]);
        match cfg.device {
            Device::Gpu => {
                cmd.arg("--gpu");
            }
            Device::Cpu => {
                cmd.arg("--cpu");
            }
            Device::Auto => {
                cmd.arg("--gpu"); // carte graphique si disponible, sinon repli automatique sur le processeur
            }
        }
        let keep2 = cfg.model_dir.join("zac-keep2.gguf");
        cmd.arg("--zac").arg(&keep2);
        let full = cfg.model_dir.join("zac.gguf");
        if cfg.high_quality_decoder && full.exists() {
            cmd.arg("--zac").arg(&full);
        }
        let log = match &cfg.log_file {
            Some(p) => Stdio::from(std::fs::File::create(p)?),
            None => Stdio::null(),
        };
        cmd.stdout(Stdio::null()).stderr(log).stdin(Stdio::null()).kill_on_drop(true);
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().with_context(|| format!("lancement de {}", bin.display()))?;
        let base = format!("http://127.0.0.1:{port}");
        let http = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(600)).build()?;

        let t0 = Instant::now();
        let caps: Value = loop {
            if let Some(status) = child.try_wait()? {
                let tail = cfg.log_file.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
                let tail: String = tail.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
                bail!("le moteur s'est arrêté ({status}).\n{tail}");
            }
            if let Ok(r) = http.get(format!("{base}/v2/capabilities")).timeout(Duration::from_secs(2)).send().await {
                if r.status().is_success() {
                    break r.json().await.unwrap_or(Value::Null);
                }
            }
            if t0.elapsed() > Duration::from_secs(180) {
                let _ = child.kill().await;
                bail!("le moteur ne répond pas après 3 minutes");
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        };
        let decoders = caps
            .get("decoders")
            .and_then(|d| d.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from).or_else(|| x.get("id")?.as_str().map(String::from))).collect())
            .unwrap_or_default();
        let log_text = cfg.log_file.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let backend = log_text
            .lines()
            .find_map(|l| l.split("backend = ").nth(1).map(|s| s.trim().to_string()))
            .unwrap_or_else(|| "inconnu".into());
        let controls_available = caps.get("controls").map(|c| !c.is_null() && c != &json!(false)).unwrap_or(true);
        Ok(Engine { child, base, http, backend, decoders, controls_available })
    }

    /// Lit un segment de texte et renvoie l'audio (mono, 44,1 kHz).
    pub async fn generate(&self, text: &str, voice: &VoiceSpec, p: &GenParams) -> Result<Vec<f32>> {
        let mut body = Map::new();
        body.insert("text".into(), json!(text));
        body.insert("language".into(), json!(p.language));
        body.insert("stream".into(), json!(false));
        body.insert("format".into(), json!("pcm"));
        body.insert("temperature".into(), json!(p.temperature));
        body.insert("top_p".into(), json!(p.top_p));
        body.insert("topk".into(), json!(p.topk));
        body.insert("repetition_penalty".into(), json!(p.repetition_penalty));
        if let Some(seed) = p.seed {
            body.insert("seed".into(), json!(seed));
        }
        if !voice.embedding_npy.is_empty() {
            body.insert(
                "speaker_embedding_base64".into(),
                json!(base64::engine::general_purpose::STANDARD.encode(&voice.embedding_npy)),
            );
            body.insert("speaker_mode".into(), json!("embedding"));
            if p.speaker_cfg_scale > 1.0 {
                body.insert("speaker_cfg_scale".into(), json!(p.speaker_cfg_scale));
            }
        }
        if !voice.controls.is_empty() && self.controls_available {
            body.insert("controls".into(), json!(voice.controls));
        }
        if let Some(rate) = p.speaking_rate {
            body.insert("condition_values".into(), json!({ "speaking_rate": rate }));
        }
        if p.high_quality_decoder && self.decoders.iter().any(|d| d == "full_mr") {
            body.insert("decoder".into(), json!("full_mr"));
        }
        let r = self
            .http
            .post(format!("{}/v2/generate", self.base))
            .json(&Value::Object(body))
            .send()
            .await
            .context("le moteur ne répond pas")?;
        let status = r.status();
        let bytes = r.bytes().await?;
        if !status.is_success() {
            let detail = serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|v| v.get("detail").map(|d| d.to_string()))
                .unwrap_or_else(|| String::from_utf8_lossy(&bytes).into_owned());
            bail!("erreur du moteur ({status}) : {detail}");
        }
        Ok(crate::audio::pcm_f32le(&bytes))
    }

    /// Liste brute des réglages de timbre disponibles (`GET /v2/controls`).
    pub async fn controls(&self) -> Result<Value> {
        Ok(self.http.get(format!("{}/v2/controls", self.base)).send().await?.json().await?)
    }

    pub async fn stop(mut self) {
        let _ = self.child.kill().await;
    }
}

/// Calcule l'empreinte d'une voix (192 flottants, .npy) à partir d'un enregistrement, avec `spk-encoder-cli`.
pub async fn embed_voice(spk_cli: &Path, model_dir: &Path, samples_44k: &[f32], work_dir: &Path) -> Result<Vec<u8>> {
    if !spk_cli.exists() {
        bail!("outil d'empreinte vocale introuvable : {}", spk_cli.display());
    }
    tokio::fs::create_dir_all(work_dir).await?;
    let id = uuid::Uuid::new_v4();
    let input = work_dir.join(format!("{id}-ref.npy"));
    let output = work_dir.join(format!("{id}-emb.npy"));
    tokio::fs::write(&input, crate::audio::npy_f32_bytes(samples_44k)).await?;
    let mut cmd = Command::new(spk_cli);
    cmd.arg(model_dir.join("spk-encoder.gguf")).arg("--audio").arg(&input).arg(&output).arg("--cpu");
    cmd.stdout(Stdio::null()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().await.context("lancement de spk-encoder-cli")?;
    let _ = tokio::fs::remove_file(&input).await;
    if !out.status.success() {
        bail!("échec du calcul de l'empreinte vocale : {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or(""));
    }
    let bytes = tokio::fs::read(&output).await?;
    let _ = tokio::fs::remove_file(&output).await;
    let v = crate::audio::read_npy_f32(&bytes)?;
    if v.len() != 192 {
        bail!("empreinte vocale inattendue ({} valeurs)", v.len());
    }
    Ok(bytes)
}
