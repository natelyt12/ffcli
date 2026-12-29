use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::{DateTime, Local};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Default)]
struct ProbeCache(Mutex<HashMap<String, MediaProbe>>);

#[derive(Default)]
struct ThumbCache(Mutex<HashMap<String, Option<String>>>);

struct ActiveJobHandle {
    pid: Option<u32>,
    cancelled: Arc<AtomicBool>,
    output_path: Option<String>,
}

#[derive(Default)]
struct ActiveJobs(Mutex<HashMap<String, ActiveJobHandle>>);

#[derive(Default)]
struct AppClosing(AtomicBool);

struct ActiveJobGuard<'a> {
    jobs: &'a ActiveJobs,
    job_id: String,
}

impl Drop for ActiveJobGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.jobs.0.lock() {
            guard.remove(&self.job_id);
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FfmpegProgressPayload {
    job_id: String,
    progress: u8,
    speed: String,
    eta: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct QueueJobResult {
    status: String,
    output_path: String,
    entry: Option<MediaEntry>,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FfmpegStatus {
    ffmpeg_ok: bool,
    ffprobe_ok: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaEntry {
    id: String,
    name: String,
    path: String,
    #[serde(rename = "type")]
    media_type: String,
    date: String,
    modified_ts: u64,
    size: String,
    size_bytes: u64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaProbe {
    video_codec: String,
    audio_codec: String,
    resolution: String,
    duration: String,
    fps: String,
    bitrate: String,
    sample_rate: String,
    channels: String,
}

fn classify_extension(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "flv" | "wmv" | "m4v" | "ts" | "mts" | "m2ts" => {
            Some("video")
        }
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "opus" | "m4a" | "wma" => Some("audio"),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "tiff" | "avif" => Some("image"),
        _ => None,
    }
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

fn format_duration(secs_str: Option<&str>) -> String {
    let Some(raw) = secs_str else {
        return "-".to_string();
    };
    let Ok(total_secs) = raw.parse::<f64>() else {
        return "-".to_string();
    };
    if !total_secs.is_finite() || total_secs <= 0.0 {
        return "-".to_string();
    }
    let secs = total_secs.round() as u64;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{:02}:{:02}:{:02}", h, m, s)
    } else {
        format!("{:02}:{:02}", m, s)
    }
}

fn format_fps(rate: Option<&str>) -> String {
    let Some(raw) = rate else {
        return "-".to_string();
    };
    let Some((num_s, den_s)) = raw.split_once('/') else {
        return raw.to_string();
    };
    let (Ok(num), Ok(den)) = (num_s.parse::<f64>(), den_s.parse::<f64>()) else {
        return "-".to_string();
    };
    if den <= 0.0 || num <= 0.0 {
        return "-".to_string();
    }
    let val = num / den;
    if (val - val.round()).abs() < 0.01 {
        format!("{}", val.round() as u64)
    } else {
        format!("{:.2}", val)
    }
}

fn format_bitrate(bps_str: Option<&str>) -> String {
    let Some(raw) = bps_str else {
        return "-".to_string();
    };
    let Ok(bps) = raw.parse::<f64>() else {
        return "-".to_string();
    };
    if !bps.is_finite() || bps <= 0.0 {
        return "-".to_string();
    }
    if bps >= 1_000_000.0 {
        format!("{:.1} Mbps", bps / 1_000_000.0)
    } else {
        format!("{:.0} kbps", bps / 1_000.0)
    }
}

fn normalize_path(path: PathBuf) -> String {
    let resolved = fs::canonicalize(&path).unwrap_or(path);
    let s = resolved.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        return stripped.to_string();
    }
    s
}

#[tauri::command]
fn get_initial_dir() -> String {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if let Some(arg) = std::env::args().skip(1).find(|a| !a.starts_with('-')) {
        let candidate = PathBuf::from(&arg);
        let full = if candidate.is_absolute() {
            candidate
        } else {
            cwd.join(candidate)
        };
        if full.is_dir() {
            return normalize_path(full);
        }
        if full.is_file() {
            if let Some(parent) = full.parent() {
                return normalize_path(parent.to_path_buf());
            }
        }
    }
    normalize_path(cwd)
}

#[tauri::command]
async fn scan_directory(path: String) -> Result<Vec<MediaEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || scan_directory_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn scan_directory_sync(path: &str) -> Result<Vec<MediaEntry>, String> {
    let dir = Path::new(path);
    if !dir.is_dir() {
        return Err(format!("Directory does not exist: {}", path));
    }

    let entries = fs::read_dir(dir).map_err(|e| format!("Failed to read directory: {}", e))?;
    let mut results = Vec::new();

    for entry in entries.flatten() {
        if let Some(media) = build_media_entry(&entry.path()) {
            results.push(media);
        }
    }

    results.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(results)
}

fn build_media_entry(entry_path: &Path) -> Option<MediaEntry> {
    if !entry_path.is_file() {
        return None;
    }
    let media_type = classify_extension(entry_path)?;
    let meta = fs::metadata(entry_path).ok()?;

    let size_bytes = meta.len();
    let modified_ts = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let date = meta
        .modified()
        .ok()
        .map(|t| {
            let dt: DateTime<Local> = t.into();
            dt.format("%Y-%m-%d %H:%M").to_string()
        })
        .unwrap_or_else(|| "-".to_string());

    let full_path = normalize_path(entry_path.to_path_buf());
    let name = entry_path.file_name()?.to_string_lossy().to_string();

    Some(MediaEntry {
        id: full_path.clone(),
        name,
        path: full_path,
        media_type: media_type.to_string(),
        date,
        modified_ts,
        size: format_size(size_bytes),
        size_bytes,
    })
}

#[tauri::command]
async fn probe_media(path: String, cache: State<'_, ProbeCache>) -> Result<MediaProbe, String> {
    if let Ok(guard) = cache.0.lock() {
        if let Some(cached) = guard.get(&path) {
            return Ok(cached.clone());
        }
    }

    let path_clone = path.clone();
    let probe = tauri::async_runtime::spawn_blocking(move || probe_media_sync(&path_clone))
        .await
        .map_err(|e| format!("Task join error: {}", e))??;

    if let Ok(mut guard) = cache.0.lock() {
        guard.insert(path, probe.clone());
    }

    Ok(probe)
}

fn probe_media_sync(path: &str) -> Result<MediaProbe, String> {
    let mut cmd = Command::new("ffprobe");
    cmd.args([
        "-v",
        "quiet",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        path,
    ]);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to run ffprobe: {}", e))?;

    if !output.status.success() {
        return Err("ffprobe returned a non-zero exit status".to_string());
    }

    let json: Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("Invalid ffprobe JSON: {}", e))?;

    let streams = json["streams"].as_array().map(|v| v.as_slice()).unwrap_or(&[]);
    let video_stream = streams.iter().find(|s| s["codec_type"] == "video");
    let audio_stream = streams.iter().find(|s| s["codec_type"] == "audio");

    let video_codec = video_stream
        .and_then(|s| s["codec_name"].as_str())
        .unwrap_or("-")
        .to_string();

    let audio_codec = audio_stream
        .and_then(|s| s["codec_name"].as_str())
        .unwrap_or("-")
        .to_string();

    let resolution = video_stream
        .and_then(|v| match (v["width"].as_u64(), v["height"].as_u64()) {
            (Some(w), Some(h)) => Some(format!("{}x{}", w, h)),
            _ => None,
        })
        .unwrap_or_else(|| "-".to_string());

    let sample_rate = audio_stream
        .and_then(|a| a["sample_rate"].as_str())
        .map(|sr| {
            if let Ok(hz) = sr.parse::<f64>() {
                format!("{:.1} kHz", hz / 1000.0)
            } else {
                sr.to_string()
            }
        })
        .unwrap_or_else(|| "-".to_string());

    let channels = audio_stream
        .and_then(|a| a["channels"].as_u64())
        .map(|c| match c {
            1 => "Mono".to_string(),
            2 => "Stereo".to_string(),
            n => format!("{} ch", n),
        })
        .unwrap_or_else(|| "-".to_string());

    let duration = format_duration(json["format"]["duration"].as_str());
    let bitrate = format_bitrate(json["format"]["bit_rate"].as_str());
    let fps = video_stream
        .map(|v| format_fps(v["r_frame_rate"].as_str()))
        .unwrap_or_else(|| "-".to_string());

    let probe = MediaProbe {
        video_codec,
        audio_codec,
        resolution,
        duration,
        fps,
        bitrate,
        sample_rate,
        channels,
    };

    Ok(probe)
}

fn run_ffmpeg_thumb(args: &[&str]) -> Option<Vec<u8>> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(args);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);
    let output = cmd.output().ok()?;
    if output.status.success() && !output.stdout.is_empty() {
        Some(output.stdout)
    } else {
        None
    }
}

#[tauri::command]
async fn get_thumbnail(
    path: String,
    media_type: String,
    cache: State<'_, ThumbCache>,
) -> Result<Option<String>, String> {
    if let Ok(guard) = cache.0.lock() {
        if let Some(cached) = guard.get(&path) {
            return Ok(cached.clone());
        }
    }

    let path_clone = path.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        get_thumbnail_sync(&path_clone, &media_type)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?;

    if let Ok(mut guard) = cache.0.lock() {
        guard.insert(path, result.clone());
    }

    Ok(result)
}

fn get_thumbnail_sync(path: &str, media_type: &str) -> Option<String> {
    let bytes = match media_type {
        "video" => run_ffmpeg_thumb(&[
            "-v", "quiet", "-ss", "00:00:01", "-i", path, "-frames:v", "1", "-vf",
            "scale=360:-1", "-q:v", "5", "-f", "image2pipe", "-vcodec", "mjpeg", "pipe:1",
        ])
        .or_else(|| {
            run_ffmpeg_thumb(&[
                "-v", "quiet", "-i", path, "-frames:v", "1", "-vf", "scale=360:-1", "-q:v",
                "5", "-f", "image2pipe", "-vcodec", "mjpeg", "pipe:1",
            ])
        }),
        "image" => run_ffmpeg_thumb(&[
            "-v", "quiet", "-i", path, "-frames:v", "1", "-vf", "scale=360:-1", "-q:v", "5",
            "-f", "image2pipe", "-vcodec", "mjpeg", "pipe:1",
        ]),
        "audio" => run_ffmpeg_thumb(&[
            "-v", "quiet", "-i", path, "-map", "0:v:0", "-frames:v", "1", "-vf", "scale=360:-1",
            "-q:v", "5", "-f", "image2pipe", "-vcodec", "mjpeg", "pipe:1",
        ]),
        _ => None,
    };

    bytes.map(|b| format!("data:image/jpeg;base64,{}", BASE64.encode(b)))
}

#[tauri::command]
fn clear_caches(probe_cache: State<'_, ProbeCache>, thumb_cache: State<'_, ThumbCache>) {
    if let Ok(mut guard) = probe_cache.0.lock() {
        guard.clear();
        guard.shrink_to_fit();
    }
    if let Ok(mut guard) = thumb_cache.0.lock() {
        guard.clear();
        guard.shrink_to_fit();
    }
}

#[tauri::command]
fn open_with_default_app(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .open_path(&path, None::<&str>)
        .map_err(|e| format!("Failed to open file: {}", e))
}

fn check_binary(bin: &str) -> bool {
    let mut cmd = Command::new(bin);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

#[tauri::command]
async fn check_ffmpeg() -> Result<FfmpegStatus, String> {
    tauri::async_runtime::spawn_blocking(|| FfmpegStatus {
        ffmpeg_ok: check_binary("ffmpeg"),
        ffprobe_ok: check_binary("ffprobe"),
    })
    .await
    .map_err(|e| format!("Check error: {}", e))
}

#[tauri::command]
async fn get_audio_waveform(path: String, samples: Option<usize>) -> Result<Vec<f32>, String> {
    let target_buckets = samples.unwrap_or(280).clamp(60, 800);
    tauri::async_runtime::spawn_blocking(move || {
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-v",
            "quiet",
            "-i",
            &path,
            "-vn",
            "-ac",
            "1",
            "-ar",
            "4000",
            "-f",
            "s16le",
            "pipe:1",
        ]);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000);

        let output = cmd
            .output()
            .map_err(|e| format!("Failed to run ffmpeg for waveform: {}", e))?;

        let raw = &output.stdout;
        let total_samples = raw.len() / 2;
        if total_samples == 0 {
            return Ok(Vec::new());
        }

        let bucket_size = (total_samples as f64 / target_buckets as f64).max(1.0);
        let mut peaks = Vec::with_capacity(target_buckets);
        for b in 0..target_buckets {
            let start = (b as f64 * bucket_size) as usize;
            let end = (((b + 1) as f64 * bucket_size) as usize).min(total_samples);
            if start >= total_samples {
                break;
            }
            let mut max_amp: f32 = 0.0;
            for i in start..end.max(start + 1) {
                let idx = i * 2;
                if idx + 1 < raw.len() {
                    let sample = i16::from_le_bytes([raw[idx], raw[idx + 1]]);
                    let amp = (sample as f32).abs() / 32768.0;
                    if amp > max_amp {
                        max_amp = amp;
                    }
                }
            }
            peaks.push(max_amp.clamp(0.0, 1.0));
        }

        Ok(peaks)
    })
    .await
    .map_err(|e| format!("Waveform task error: {}", e))?
}

fn resolve_cut_output_path(input_path: &str) -> Result<PathBuf, String> {
    let input = Path::new(input_path);
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("media");
    let ext = input
        .extension()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("mp4");

    let base_name = format!("{}_cut", stem);
    let first = parent.join(format!("{}.{}", base_name, ext));
    if !first.exists() {
        return Ok(first);
    }

    let mut idx = 1usize;
    loop {
        let candidate = parent.join(format!("{} ({}).{}", base_name, idx, ext));
        if !candidate.exists() {
            return Ok(candidate);
        }
        idx += 1;
    }
}

#[tauri::command]
async fn cut_media(
    input_path: String,
    start_secs: f64,
    end_secs: f64,
    fade_in: f64,
    fade_out: f64,
    reencode: bool,
    override_original: bool,
) -> Result<QueueJobResult, String> {
    if !start_secs.is_finite() || !end_secs.is_finite() || end_secs <= start_secs {
        return Err("End time must be greater than start time.".to_string());
    }

    let duration = (end_secs - start_secs).max(0.05);
    let fade_in_clean = fade_in.max(0.0).min(duration);
    let fade_out_clean = fade_out.max(0.0).min(duration);

    tauri::async_runtime::spawn_blocking(move || {
        let input = Path::new(&input_path);
        let parent = input.parent().unwrap_or_else(|| Path::new("."));
        let stem = input
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("media");
        let ext = input
            .extension()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("mp4");

        let work_out = if override_original {
            parent.join(format!("{}.__cut_tmp.{}", stem, ext))
        } else {
            resolve_cut_output_path(&input_path)?
        };
        let work_out_str = normalize_path(work_out.clone());

        let mut args = vec![
            "-y".to_string(),
            "-ss".to_string(),
            format!("{:.3}", start_secs.max(0.0)),
            "-i".to_string(),
            input_path.clone(),
            "-t".to_string(),
            format!("{:.3}", duration),
        ];

        if fade_in_clean > 0.0 || fade_out_clean > 0.0 {
            let mut filters = Vec::new();
            if fade_in_clean > 0.0 {
                filters.push(format!("afade=t=in:st=0:d={:.3}", fade_in_clean));
            }
            if fade_out_clean > 0.0 {
                let fade_start = (duration - fade_out_clean).max(0.0);
                filters.push(format!(
                    "afade=t=out:st={:.3}:d={:.3}",
                    fade_start, fade_out_clean
                ));
            }
            if !reencode {
                args.extend(["-c:v".to_string(), "copy".to_string()]);
            }
            args.extend(["-af".to_string(), filters.join(",")]);
        } else if !reencode {
            args.extend(["-c".to_string(), "copy".to_string()]);
        }

        args.extend(["-v".to_string(), "error".to_string(), work_out_str]);

        let mut cmd = Command::new("ffmpeg");
        cmd.args(&args);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000);

        let output = cmd
            .output()
            .map_err(|e| format!("Failed to run ffmpeg: {}", e))?;

        if !output.status.success() {
            let _ = fs::remove_file(&work_out);
            let err_msg = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if err_msg.is_empty() {
                "FFmpeg cut failed.".to_string()
            } else {
                err_msg
            });
        }

        let final_path = if override_original {
            #[cfg(target_os = "windows")]
            if input.exists() {
                if let Err(err) = fs::remove_file(input) {
                    let _ = fs::remove_file(&work_out);
                    return Err(format!("Failed to remove original file before overwrite: {}", err));
                }
            }
            if let Err(err) = fs::rename(&work_out, input) {
                let _ = fs::remove_file(&work_out);
                return Err(format!("Failed to overwrite original file: {}", err));
            }
            input.to_path_buf()
        } else {
            work_out
        };

        let final_path_str = normalize_path(final_path.clone());
        Ok(QueueJobResult {
            status: "completed".to_string(),
            output_path: final_path_str,
            entry: build_media_entry(&final_path),
            error: None,
        })
    })
    .await
    .map_err(|e| format!("Cut task error: {}", e))?
}

fn shell_split(input: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escape = false;
    let mut has_token = false;

    for ch in input.chars() {
        if escape {
            current.push(ch);
            escape = false;
            has_token = true;
            continue;
        }
        if ch == '\\' && !in_single {
            escape = true;
            has_token = true;
            continue;
        }
        if ch == '\'' && !in_double {
            in_single = !in_single;
            has_token = true;
            continue;
        }
        if ch == '"' && !in_single {
            in_double = !in_double;
            has_token = true;
            continue;
        }
        if ch.is_whitespace() && !in_single && !in_double {
            if has_token {
                args.push(std::mem::take(&mut current));
                has_token = false;
            }
            continue;
        }
        current.push(ch);
        has_token = true;
    }

    if in_single || in_double {
        return Err("Unclosed quote in FFmpeg arguments.".to_string());
    }
    if has_token {
        args.push(current);
    }
    Ok(args)
}

fn resolve_output_path(
    input_path: &str,
    output_dir: &str,
    ext: &str,
    override_existing: bool,
    reserved_paths: &HashSet<String>,
) -> Result<PathBuf, String> {
    let input = Path::new(input_path);
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("media");
    let clean_ext = ext.trim().trim_start_matches('.');
    let final_ext = if clean_ext.is_empty() { "mp4" } else { clean_ext };

    let out_dir = Path::new(output_dir);
    fs::create_dir_all(out_dir).map_err(|e| format!("Failed to create output folder: {}", e))?;

    if override_existing {
        return Ok(out_dir.join(format!("{}.{}", stem, final_ext)));
    }

    let base_name = format!("{}_output", stem);
    let mut candidate = out_dir.join(format!("{}.{}", base_name, final_ext));

    if candidate == input {
        candidate = out_dir.join(format!("{}_output.{}", base_name, final_ext));
    }

    let candidate_norm = normalize_path(candidate.clone());
    if !candidate.exists() && !reserved_paths.contains(&candidate_norm) {
        return Ok(candidate);
    }

    let mut idx = 1usize;
    loop {
        let numbered = out_dir.join(format!("{} ({}).{}", base_name, idx, final_ext));
        let numbered_norm = normalize_path(numbered.clone());
        if numbered != input && !numbered.exists() && !reserved_paths.contains(&numbered_norm) {
            return Ok(numbered);
        }
        idx += 1;
    }
}

fn probe_duration_secs(path: &str) -> Option<f64> {
    let mut cmd = Command::new("ffprobe");
    cmd.args([
        "-v",
        "quiet",
        "-show_entries",
        "format=duration",
        "-of",
        "default=noprint_wrappers=1:nokey=1",
        path,
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    text.parse::<f64>().ok().filter(|v| *v > 0.0)
}

fn format_eta(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "-".to_string();
    }
    let total = seconds.round() as u64;
    let hrs = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hrs > 0 {
        format!("{:02}:{:02}:{:02}", hrs, mins, secs)
    } else {
        format!("{:02}:{:02}", mins, secs)
    }
}

fn kill_process_pid(pid: u32) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status();
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/F", "/T"]);
        cmd.creation_flags(0x08000000);
        let _ = cmd.status();
    }
}

#[tauri::command]
fn interrupt_ffmpeg_job(active_jobs: State<'_, ActiveJobs>, job_id: String) -> bool {
    let mut found = false;
    let mut pid_opt = None;
    if let Ok(guard) = active_jobs.0.lock() {
        if let Some(handle) = guard.get(&job_id) {
            handle.cancelled.store(true, Ordering::SeqCst);
            pid_opt = handle.pid;
            found = true;
        }
    }

    if let Some(pid) = pid_opt {
        kill_process_pid(pid);
    }
    found
}

#[tauri::command]
async fn run_ffmpeg_job(
    app: AppHandle,
    active_jobs: State<'_, ActiveJobs>,
    job_id: String,
    input_path: String,
    output_dir: String,
    ext: String,
    args: String,
    override_existing: bool,
) -> Result<QueueJobResult, String> {
    let jobs_arc = active_jobs.inner();
    let mut cmd_args = shell_split(&args)?;
    let cancelled = Arc::new(AtomicBool::new(false));

    let (target_path, work_path, same_as_input) = {
        let mut guard = jobs_arc
            .0
            .lock()
            .map_err(|_| "Failed to lock active jobs".to_string())?;
        let reserved: HashSet<String> = guard
            .values()
            .filter_map(|h| h.output_path.clone())
            .collect();
        let resolved =
            resolve_output_path(&input_path, &output_dir, &ext, override_existing, &reserved)?;
        let input_norm = normalize_path(PathBuf::from(&input_path));
        let resolved_norm = normalize_path(resolved.clone());
        let in_place = resolved_norm.eq_ignore_ascii_case(&input_norm);
        let work = if in_place {
            let parent = resolved
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(&output_dir));
            let stem = resolved
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("media");
            let final_ext = resolved
                .extension()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("mp4");
            parent.join(format!("{}.__job_tmp_{}.{}", stem, job_id, final_ext))
        } else {
            resolved.clone()
        };
        let work_norm = normalize_path(work.clone());
        guard.insert(
            job_id.clone(),
            ActiveJobHandle {
                pid: None,
                cancelled: Arc::clone(&cancelled),
                output_path: Some(work_norm),
            },
        );
        (resolved, work, in_place)
    };
    let _job_guard = ActiveJobGuard {
        jobs: jobs_arc,
        job_id: job_id.clone(),
    };

    let target_path_str = normalize_path(target_path.clone());
    let work_path_str = normalize_path(work_path.clone());
    let total_secs = probe_duration_secs(&input_path);

    if cancelled.load(Ordering::SeqCst) {
        return Ok(QueueJobResult {
            status: "interrupted".to_string(),
            output_path: target_path_str,
            entry: None,
            error: None,
        });
    }

    let mut full_args = vec!["-y".to_string(), "-i".to_string(), input_path.clone()];
    full_args.append(&mut cmd_args);
    full_args.extend([
        "-progress".to_string(),
        "pipe:1".to_string(),
        "-nostats".to_string(),
        "-v".to_string(),
        "error".to_string(),
        work_path_str,
    ]);

    let mut cmd = Command::new("ffmpeg");
    cmd.args(&full_args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch ffmpeg: {}", e))?;

    let pid = child.id();
    if let Ok(mut guard) = jobs_arc.0.lock() {
        if let Some(handle) = guard.get_mut(&job_id) {
            handle.pid = Some(pid);
        }
    }
    if cancelled.load(Ordering::SeqCst) {
        kill_process_pid(pid);
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let res = tauri::async_runtime::spawn_blocking(move || {
        let stderr_handle = std::thread::spawn(move || {
            let mut buf = String::new();
            if let Some(mut err_stream) = stderr {
                let _ = err_stream.read_to_string(&mut buf);
            }
            buf
        });

        let mut last_emit = Instant::now();
        let mut cur_speed = "-".to_string();
        let mut cur_progress: u8 = 0;
        let mut cur_out_secs: f64 = 0.0;

        if let Some(out_stream) = stdout {
            let reader = BufReader::new(out_stream);
            for line in reader.lines().map_while(Result::ok) {
                if let Some((key, val)) = line.split_once('=') {
                    match key.trim() {
                        "out_time_us" | "out_time_ms" => {
                            if let Ok(us) = val.trim().parse::<f64>() {
                                cur_out_secs = us / 1_000_000.0;
                                if let Some(total) = total_secs {
                                    let pct = ((cur_out_secs / total) * 100.0).clamp(0.0, 99.0);
                                    cur_progress = pct as u8;
                                }
                            }
                        }
                        "speed" => {
                            let s = val.trim();
                            if !s.is_empty() && s != "N/A" {
                                cur_speed = s.to_string();
                            }
                        }
                        "progress" => {
                            let is_end = val.trim() == "end";
                            if is_end || last_emit.elapsed().as_millis() >= 180 {
                                let eta = match total_secs {
                                    Some(total) => {
                                        let spd = cur_speed
                                            .trim_end_matches('x')
                                            .parse::<f64>()
                                            .ok()
                                            .filter(|v| *v > 0.0)
                                            .unwrap_or(1.0);
                                        format_eta(((total - cur_out_secs).max(0.0)) / spd)
                                    }
                                    None => "-".to_string(),
                                };
                                let _ = app.emit(
                                    "ffmpeg-progress",
                                    FfmpegProgressPayload {
                                        job_id: job_id.clone(),
                                        progress: if is_end { 100 } else { cur_progress },
                                        speed: cur_speed.clone(),
                                        eta,
                                    },
                                );
                                last_emit = Instant::now();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        let status = child.wait();
        let stderr_text = stderr_handle.join().unwrap_or_default().trim().to_string();
        let was_cancelled = cancelled.load(Ordering::SeqCst);

        if was_cancelled {
            let _ = fs::remove_file(&work_path);
            return QueueJobResult {
                status: "interrupted".to_string(),
                output_path: target_path_str,
                entry: None,
                error: None,
            };
        }

        match status {
            Ok(exit) if exit.success() => {
                if same_as_input {
                    #[cfg(target_os = "windows")]
                    if target_path.exists() {
                        if let Err(err) = fs::remove_file(&target_path) {
                            let _ = fs::remove_file(&work_path);
                            return QueueJobResult {
                                status: "failed".to_string(),
                                output_path: target_path_str,
                                entry: None,
                                error: Some(format!(
                                    "Failed to remove original file before overwrite: {}",
                                    err
                                )),
                            };
                        }
                    }
                    if let Err(err) = fs::rename(&work_path, &target_path) {
                        let _ = fs::remove_file(&work_path);
                        return QueueJobResult {
                            status: "failed".to_string(),
                            output_path: target_path_str,
                            entry: None,
                            error: Some(format!("Failed to overwrite original file: {}", err)),
                        };
                    }
                }
                QueueJobResult {
                    status: "completed".to_string(),
                    output_path: target_path_str,
                    entry: build_media_entry(&target_path),
                    error: None,
                }
            }
            Ok(exit) => {
                if same_as_input {
                    let _ = fs::remove_file(&work_path);
                }
                QueueJobResult {
                    status: "failed".to_string(),
                    output_path: target_path_str,
                    entry: None,
                    error: Some(if stderr_text.is_empty() {
                        format!("FFmpeg exited with code {}", exit.code().unwrap_or(-1))
                    } else {
                        stderr_text
                    }),
                }
            }
            Err(e) => {
                if same_as_input {
                    let _ = fs::remove_file(&work_path);
                }
                QueueJobResult {
                    status: "failed".to_string(),
                    output_path: target_path_str,
                    entry: None,
                    error: Some(format!("FFmpeg wait error: {}", e)),
                }
            }
        }
    })
    .await
    .map_err(|e| format!("Task join error: {}", e));

    res
}

fn cleanup_all_active_jobs(active_jobs: &ActiveJobs) {
    let mut to_kill = Vec::new();
    let mut to_remove = Vec::new();

    if let Ok(guard) = active_jobs.0.lock() {
        for handle in guard.values() {
            handle.cancelled.store(true, Ordering::SeqCst);
            if let Some(pid) = handle.pid {
                to_kill.push(pid);
            }
            if let Some(path) = &handle.output_path {
                to_remove.push(path.clone());
            }
        }
    }

    for pid in to_kill {
        kill_process_pid(pid);
    }
    for path in to_remove {
        let _ = fs::remove_file(path);
    }
}

#[tauri::command]
fn confirm_app_exit(
    app: AppHandle,
    active_jobs: State<'_, ActiveJobs>,
    closing: State<'_, AppClosing>,
) {
    closing.0.store(true, Ordering::SeqCst);
    cleanup_all_active_jobs(&active_jobs);
    app.exit(0);
}

#[tauri::command]
fn restart_app(app: AppHandle) {
    app.restart();
}

fn presets_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {}", e))?;
    Ok(dir.join("presets.json"))
}

#[tauri::command]
fn load_presets(app: AppHandle) -> Result<Option<String>, String> {
    let path = presets_file_path(&app)?;
    if !path.exists() {
        return Ok(None);
    }
    let content =
        fs::read_to_string(&path).map_err(|e| format!("Failed to read presets: {}", e))?;
    Ok(Some(content))
}

#[tauri::command]
fn save_presets(app: AppHandle, data: String) -> Result<(), String> {
    let path = presets_file_path(&app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create app data dir: {}", e))?;
    }
    fs::write(&path, data).map_err(|e| format!("Failed to save presets: {}", e))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ProbeCache::default())
        .manage(ThumbCache::default())
        .manage(ActiveJobs::default())
        .manage(AppClosing::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let closing = window.state::<AppClosing>();
                if closing.0.load(Ordering::SeqCst) {
                    return;
                }
                let has_active = window
                    .state::<ActiveJobs>()
                    .0
                    .lock()
                    .map(|g| !g.is_empty())
                    .unwrap_or(false);
                if has_active {
                    api.prevent_close();
                    let _ = window.emit("app-close-requested", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_dir,
            scan_directory,
            probe_media,
            get_thumbnail,
            clear_caches,
            open_with_default_app,
            check_ffmpeg,
            get_audio_waveform,
            cut_media,
            run_ffmpeg_job,
            interrupt_ffmpeg_job,
            confirm_app_exit,
            restart_app,
            load_presets,
            save_presets
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                cleanup_all_active_jobs(&app_handle.state::<ActiveJobs>());
            }
        });
}
