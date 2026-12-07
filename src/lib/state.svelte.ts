// État partagé de l'interface (Svelte 5 runes).
import { api, type AppInfo, type EngineStatus, type Settings, type Voice } from "./api";

export type Page = "read" | "voices" | "settings";

class AppStore {
  info = $state<AppInfo | null>(null);
  settings = $state<Settings | null>(null);
  voices = $state<Voice[]>([]);
  engine = $state<EngineStatus>({ state: "stopped", backend: "", error: "" });
  page = $state<Page>("read");
  toast = $state<string>("");
  #toastTimer: ReturnType<typeof setTimeout> | undefined;
  #saveTimer: ReturnType<typeof setTimeout> | undefined;

  async load() {
    const info = await api.appInfo();
    this.info = info;
    this.settings = info.settings;
    this.voices = info.voices;
    this.engine = info.engine;
  }

  async refreshVoices() {
    this.voices = await api.listVoices();
  }

  get currentVoice(): Voice | undefined {
    return this.voices.find((v) => v.id === this.settings?.voice_id);
  }

  /** Enregistre les réglages (regroupe les changements rapprochés, ex. un curseur qu'on fait glisser). */
  saveSettings(immediate = false) {
    clearTimeout(this.#saveTimer);
    const run = async () => {
      if (!this.settings) return;
      try {
        this.settings = await api.saveSettings($state.snapshot(this.settings) as Settings);
      } catch (e) {
        this.notify(String(e));
      }
    };
    if (immediate) return run();
    this.#saveTimer = setTimeout(run, 350);
  }

  notify(msg: string) {
    this.toast = msg;
    clearTimeout(this.#toastTimer);
    this.#toastTimer = setTimeout(() => (this.toast = ""), 4500);
  }
}

export const app = new AppStore();
