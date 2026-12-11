import { invoke } from "@tauri-apps/api/core";

const AUDIO_EXTS = new Set(["mp3", "wav", "flac", "aac", "ogg", "opus", "m4a", "wma"]);
const IMAGE_EXTS = new Set(["png", "jpg", "jpeg", "webp", "gif", "bmp", "tiff", "avif"]);

export function inferScope(ext) {
  const clean = String(ext ?? "").trim().replace(/^\./, "").toLowerCase();
  if (AUDIO_EXTS.has(clean)) return "Audio";
  if (IMAGE_EXTS.has(clean)) return "Image";
  return "Video";
}

export function normalizeExt(ext) {
  const trimmed = String(ext ?? "").trim();
  if (!trimmed) return ".mp4";
  return trimmed.startsWith(".") ? trimmed : `.${trimmed}`;
}

export function buildPresetPrompt(goal) {
  const promptGoal = String(goal ?? "").trim() || "Describe your goal here";
  return `Create an FFmpeg preset for the "ffcli" app based on this user request:
"${promptGoal}"

Respond with ONLY a single valid JSON object (no markdown fences, no explanation) using this exact schema:
{
  "name": "Short clear preset name",
  "ext": ".mp4",
  "args": "-c:v libx264 -crf 20 ..."
}

Rules:
- "ext" must start with a dot (e.g. ".mp4", ".mp3", ".webp").
- "args" must contain ONLY the FFmpeg output flags (do NOT include "ffmpeg", "-i", input path, or output path).
- Prefer widely compatible codecs and sensible defaults.`;
}

export function parsePresetJson(rawInput) {
  let raw = String(rawInput ?? "").trim();
  if (!raw) {
    return { ok: false, error: "Paste the JSON output from AI first." };
  }

  const fenceMatch = raw.match(/```(?:json)?\s*([\s\S]*?)```/i);
  if (fenceMatch) {
    raw = fenceMatch[1].trim();
  }

  try {
    const parsed = JSON.parse(raw);
    if (!parsed.name || !parsed.ext || !parsed.args) {
      return { ok: false, error: 'JSON must include "name", "ext", and "args".' };
    }
    return {
      ok: true,
      data: {
        name: String(parsed.name).trim(),
        ext: normalizeExt(String(parsed.ext)),
        args: String(parsed.args).trim(),
      },
    };
  } catch {
    return {
      ok: false,
      error: "Invalid JSON format. Make sure you copied the full JSON object.",
    };
  }
}

const DEFAULT_PRESETS = [
  {
    id: "p1",
    name: "Universal H.264 (Play Anywhere)",
    ext: ".mp4",
    args: "-c:v libx264 -profile:v high -level 4.1 -pix_fmt yuv420p -crf 20 -preset medium -movflags +faststart -c:a aac -b:a 192k -ac 2",
    scope: "Video",
  },
  {
    id: "p2",
    name: "Compact HEVC (Max Compression)",
    ext: ".mp4",
    args: "-c:v libx265 -crf 24 -preset slow -tag:v hvc1 -pix_fmt yuv420p -movflags +faststart -c:a aac -b:a 192k",
    scope: "Video",
  },
  {
    id: "p3",
    name: "Extract MP3 (VBR)",
    ext: ".mp3",
    args: "-vn -c:a libmp3lame -q:a 2",
    scope: "Audio",
  },
  {
    id: "p4",
    name: "Compress to JPG (Q85)",
    ext: ".jpg",
    args: "-q:v 4 -pix_fmt yuvj420p",
    scope: "Image",
  },
];

function parseStoredPresets(raw) {
  if (!raw) return null;
  try {
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed) || parsed.length === 0) return null;
    const valid = parsed
      .filter(
        (item) =>
          item &&
          typeof item === "object" &&
          String(item.name ?? "").trim() &&
          String(item.ext ?? "").trim() &&
          String(item.args ?? "").trim()
      )
      .map((item, idx) => {
        const ext = normalizeExt(String(item.ext));
        return {
          id: String(item.id || `p${Date.now()}-${idx}`),
          name: String(item.name).trim(),
          ext,
          args: String(item.args).trim(),
          scope: inferScope(ext),
        };
      });
    return valid.length > 0 ? valid : null;
  } catch {
    return null;
  }
}

class PresetsStore {
  items = $state(DEFAULT_PRESETS);

  constructor() {
    void this.init();
  }

  async init() {
    try {
      const raw = await invoke("load_presets");
      const loaded = parseStoredPresets(raw);
      if (loaded) {
        this.items = loaded;
        return;
      }
      await this.#save();
    } catch {
      // ignore in browser preview without Tauri runtime
    }
  }

  async #save() {
    try {
      await invoke("save_presets", {
        data: JSON.stringify(this.items, null, 2),
      });
    } catch {
      // ignore in browser preview without Tauri runtime
    }
  }

  addPreset({ name, ext, args }) {
    const id = `p${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
    const normalizedExt = normalizeExt(ext);
    const next = {
      id,
      name: String(name).trim(),
      scope: inferScope(normalizedExt),
      ext: normalizedExt,
      args: String(args).trim(),
    };
    this.items = [...this.items, next];
    void this.#save();
    return next;
  }

  updatePreset(id, { name, ext, args }) {
    const normalizedExt = normalizeExt(ext);
    this.items = this.items.map((item) =>
      item.id === id
        ? {
            ...item,
            name: String(name).trim(),
            scope: inferScope(normalizedExt),
            ext: normalizedExt,
            args: String(args).trim(),
          }
        : item
    );
    void this.#save();
  }

  duplicatePreset(id) {
    const source = this.items.find((item) => item.id === id);
    if (!source) return null;
    return this.addPreset({
      name: `${source.name} (Copy)`,
      ext: source.ext,
      args: source.args,
    });
  }

  exportJson() {
    const clean = this.items.map(({ name, ext, args }) => ({ name, ext, args }));
    return JSON.stringify(clean, null, 2);
  }

  importJson(rawInput) {
    let raw = String(rawInput ?? "").trim();
    if (!raw) {
      return { ok: false, error: "Paste JSON or load a .json file first." };
    }
    const fenceMatch = raw.match(/```(?:json)?\s*([\s\S]*?)```/i);
    if (fenceMatch) {
      raw = fenceMatch[1].trim();
    }

    try {
      const parsed = JSON.parse(raw);
      const list = Array.isArray(parsed) ? parsed : [parsed];
      const valid = list.filter(
        (item) =>
          item &&
          typeof item === "object" &&
          String(item.name ?? "").trim() &&
          String(item.ext ?? "").trim() &&
          String(item.args ?? "").trim()
      );
      if (valid.length === 0) {
        return {
          ok: false,
          error: 'No valid presets found. Each item must include "name", "ext", and "args".',
        };
      }
      for (const item of valid) {
        this.addPreset({
          name: String(item.name),
          ext: String(item.ext),
          args: String(item.args),
        });
      }
      return { ok: true, count: valid.length };
    } catch {
      return { ok: false, error: "Invalid JSON format." };
    }
  }
}

export const presetsStore = new PresetsStore();
