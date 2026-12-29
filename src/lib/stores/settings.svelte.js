import { getCurrentWebview } from "@tauri-apps/api/webview";

const STORAGE_KEY = "ffcli_settings_v1";

function loadSaved() {
  if (typeof localStorage === "undefined") return {};
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) || "{}") || {};
  } catch {
    return {};
  }
}

function clamp(val, min, max) {
  return Math.min(max, Math.max(min, val));
}

class SettingsStore {
  #saved = loadSaved();

  workers = $state(clamp(Number(this.#saved.workers) || 1, 1, 16));
  zoom = $state(clamp(Number(this.#saved.zoom) || 100, 70, 150));
  ambientBackdrop = $state(this.#saved.ambientBackdrop ?? true);
  lang = $state(this.#saved.lang === "vi" ? "vi" : "en");
  theme = $state(this.#saved.theme === "light" ? "light" : "dark");
  ambientThumb = $state("");

  #persist() {
    if (typeof localStorage === "undefined") return;
    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          workers: this.workers,
          zoom: this.zoom,
          ambientBackdrop: this.ambientBackdrop,
          lang: this.lang,
          theme: this.theme,
        })
      );
    } catch {
      // ignore storage quota errors
    }
  }

  setTheme(nextTheme) {
    this.theme = nextTheme === "light" ? "light" : "dark";
    this.#persist();
    this.applyTheme();
  }

  applyTheme() {
    if (typeof document !== "undefined") {
      document.documentElement.dataset.theme = this.theme;
    }
  }

  setLang(nextLang) {
    this.lang = nextLang === "vi" ? "vi" : "en";
    this.#persist();
  }

  setAmbientBackdrop(enabled) {
    this.ambientBackdrop = Boolean(enabled);
    this.#persist();
  }

  setWorkers(next) {
    const parsed = Math.round(Number(next) || 1);
    this.workers = clamp(parsed, 1, 16);
    this.#persist();
  }

  async setZoom(nextPercent) {
    const parsed = Math.round(Number(nextPercent) || 100);
    this.zoom = clamp(parsed, 70, 150);
    this.#persist();
    await this.applyZoom();
  }

  async applyZoom() {
    const scale = this.zoom / 100;
    try {
      await getCurrentWebview().setZoom(scale);
    } catch {
      if (typeof document !== "undefined") {
        document.documentElement.style.zoom = String(scale);
      }
    }
  }
}

export const settingsStore = new SettingsStore();

export function tr(en, vi) {
  return settingsStore.lang === "vi" ? vi : en;
}

export function scopeLabel(scope) {
  const key = String(scope ?? "").toLowerCase();
  if (key === "audio") return tr("Audio", "Âm thanh");
  if (key === "image") return tr("Image", "Hình ảnh");
  return "Video";
}
