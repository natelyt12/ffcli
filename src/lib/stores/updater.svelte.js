import { invoke } from "@tauri-apps/api/core";

class UpdaterStore {
  checking = $state(false);
  available = $state(null);
  downloading = $state(false);
  progress = $state(0);
  error = $state("");
  statusMsg = $state("");
  popupOpen = $state(false);

  async checkForUpdates({ silent = false } = {}) {
    if (this.checking || this.downloading) return;
    this.checking = true;
    this.error = "";
    if (!silent) {
      this.statusMsg = "";
    }

    try {
      const { check } = await import("@tauri-apps/plugin-updater");
      const update = await check();
      if (update) {
        this.available = update;
        this.popupOpen = true;
        this.statusMsg = "";
      } else {
        this.available = null;
        if (!silent) {
          this.statusMsg = "up-to-date";
        }
      }
    } catch (err) {
      if (!silent) {
        this.error = String(err);
      }
    } finally {
      this.checking = false;
    }
  }

  async downloadAndInstall() {
    if (!this.available || this.downloading) return;
    this.downloading = true;
    this.progress = 0;
    this.error = "";

    let downloaded = 0;
    let contentLength = 0;

    try {
      await this.available.downloadAndInstall((event) => {
        if (event.event === "Started") {
          contentLength = event.data?.contentLength ?? 0;
        } else if (event.event === "Progress") {
          downloaded += event.data?.chunkLength ?? 0;
          if (contentLength > 0) {
            this.progress = Math.min(100, Math.round((downloaded / contentLength) * 100));
          }
        } else if (event.event === "Finished") {
          this.progress = 100;
        }
      });
      await invoke("restart_app");
    } catch (err) {
      this.error = String(err);
      this.downloading = false;
    }
  }
}

export const updaterStore = new UpdaterStore();
