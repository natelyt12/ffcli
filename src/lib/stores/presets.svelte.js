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

class PresetsStore {
  items = $state([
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
  ]);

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
