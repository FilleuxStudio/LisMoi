// Types et appels vers le cœur Rust. Un seul endroit à modifier si une commande change.
import { invoke } from "@tauri-apps/api/core";
import { ask } from "@tauri-apps/plugin-dialog";

/**
 * Demande une confirmation et ATTEND la réponse. Ne pas utiliser window.confirm() : dans Tauri il ne bloque pas,
 * l'action serait exécutée avant que la personne réponde.
 */
export function confirmAction(message: string, okLabel = "Confirmer", danger = true): Promise<boolean> {
  return ask(message, { title: "LisMoi", kind: danger ? "warning" : "info", okLabel, cancelLabel: "Annuler" });
}

export type Device = "auto" | "gpu" | "cpu";

export interface CleanOptions {
  remove_numeric_citations: boolean;
  remove_author_year_citations: boolean;
  remove_urls: boolean;
  expand_abbreviations: boolean;
  markdown: boolean;
  strip_markup: boolean;
}

export interface GenParams {
  temperature: number;
  top_p: number;
  topk: number;
  repetition_penalty: number;
  seed: number | null;
  speaker_cfg_scale: number;
  speaking_rate: number | null;
  high_quality_decoder: boolean;
  language: string;
}

export interface Settings {
  voice_id: string;
  playback_rate: number;
  sentence_pause_ms: number;
  paragraph_pause_ms: number;
  max_segment_chars: number;
  clean: CleanOptions;
  gen: GenParams;
  device: Device;
  shortcut: string;
  shortcut_enabled: boolean;
  theme: "system" | "light" | "dark";
  dyslexia_font: boolean;
  font_size: number;
  line_height: number;
  follow_reading: boolean;
  mp3_kbps: number;
}

export type VoiceKind = "builtin" | "designed" | "cloned";
export interface Voice {
  id: string;
  name: string;
  kind: VoiceKind;
  base: string | null;
  controls: Record<string, number>;
  consent: boolean;
  description: string;
}

export interface Segment {
  index: number;
  text: string;
  paragraph: number;
  ends_paragraph: boolean;
}

export interface ModelStatus {
  essential_ready: boolean;
  high_quality_ready: boolean;
  essential_bytes: number;
  high_quality_bytes: number;
  dir: string;
}

export interface EngineStatus {
  state: "stopped" | "starting" | "ready" | "error";
  backend: string;
  error: string;
}

export interface AppInfo {
  version: string;
  models: ModelStatus;
  settings: Settings;
  voices: Voice[];
  engine: EngineStatus;
  data_dir: string;
  engine_installed: boolean;
}

export interface Control {
  id: string;
  label: string;
  group: string;
  min: number;
  max: number;
  hint: string;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  downloadModels: (highQuality: boolean) => invoke<void>("download_models", { highQuality }),
  startEngine: () => invoke<EngineStatus>("start_engine"),
  restartEngine: () => invoke<EngineStatus>("restart_engine"),
  prepareText: (text: string, markdown = false) =>
    invoke<{ job_id: number; segments: Segment[] }>("prepare_text", { text, markdown }),
  synthesize: (jobId: number, from: number) => invoke<void>("synthesize", { jobId, from }),
  stopSynthesis: () => invoke<void>("stop_synthesis"),
  segmentAudio: (jobId: number, index: number) => invoke<ArrayBuffer>("segment_audio", { jobId, index }),
  exportAudio: (jobId: number, path: string) => invoke<string>("export_audio", { jobId, path }),
  importFile: (path: string) => invoke<{ text: string; markdown: boolean; title: string }>("import_file", { path }),
  listVoices: () => invoke<Voice[]>("list_voices"),
  previewVoice: (voiceId: string, controls?: Record<string, number>, text?: string) =>
    invoke<ArrayBuffer>("preview_voice", { voiceId, controls, text }),
  saveDesignedVoice: (v: { id?: string; name: string; base: string; controls: Record<string, number>; description?: string }) =>
    invoke<Voice>("save_designed_voice", v),
  cloneVoice: (path: string, name: string, consent: boolean) => invoke<Voice>("clone_voice", { path, name, consent }),
  deleteVoice: (id: string) => invoke<void>("delete_voice", { id }),
  voiceControls: () => invoke<Control[]>("voice_controls"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  resetSettings: () => invoke<Settings>("reset_settings"),
  engineLog: () => invoke<string>("engine_log"),
  storageInfo: () =>
    invoke<{ models_bytes: number; data_bytes: number; models_dir: string; data_dir: string }>("storage_info"),
  deleteData: (what: "models" | "all") => invoke<void>("delete_data", { what }),
};

/** Joue un WAV renvoyé par le cœur. Renvoie l'élément audio pour pouvoir l'arrêter. */
export function playWav(buf: ArrayBuffer, rate = 1): HTMLAudioElement {
  const url = URL.createObjectURL(new Blob([buf], { type: "audio/wav" }));
  const a = new Audio(url);
  a.playbackRate = rate;
  a.preservesPitch = true;
  a.onended = () => URL.revokeObjectURL(url);
  void a.play();
  return a;
}

export function formatBytes(n: number): string {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1).replace(".", ",")} Go`;
  return `${Math.round(n / 1e6)} Mo`;
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
