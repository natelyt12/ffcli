import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { settingsStore } from "$lib/stores/settings.svelte.js";

class QueueStore {
  jobs = $state([]);
  isRunning = $state(false);
  newlyCreatedPaths = $state(new Set());
  completedEntries = $state([]);

  #listenerReady = false;

  lockedPaths = $derived(
    new Set(
      this.jobs
        .filter((j) => j.status === "pending" || j.status === "running")
        .map((j) => j.inputPath)
    )
  );

  runningCount = $derived(this.jobs.filter((j) => j.status === "running").length);
  pendingCount = $derived(this.jobs.filter((j) => j.status === "pending").length);
  activeCount = $derived(this.runningCount + this.pendingCount);
  hasFinished = $derived(
    this.jobs.some(
      (j) => j.status === "completed" || j.status === "failed" || j.status === "interrupted"
    )
  );

  async ensureListener() {
    if (this.#listenerReady) return;
    this.#listenerReady = true;
    try {
      await listen("ffmpeg-progress", (event) => {
        const { jobId, progress, speed, eta } = event.payload ?? {};
        const job = this.jobs.find((j) => j.id === jobId);
        if (job && job.status === "running") {
          job.progress = progress ?? job.progress;
          job.speed = speed ?? job.speed;
          job.eta = eta ?? job.eta;
        }
      });
    } catch {
      this.#listenerReady = false;
    }
  }

  enqueue(items) {
    const added = items.map((item, idx) => ({
      id: `job_${Date.now()}_${idx}_${Math.random().toString(36).slice(2, 6)}`,
      fileName: item.fileName,
      inputPath: item.inputPath,
      outputDir: item.outputDir,
      ext: item.ext,
      args: item.args,
      presetName: item.presetName || "Custom",
      overrideExisting: Boolean(item.overrideExisting),
      status: "pending",
      progress: 0,
      speed: "-",
      eta: "-",
      outputPath: "",
      error: "",
    }));
    this.jobs = [...this.jobs, ...added];
    if (this.isRunning) {
      this.pump();
    }
  }

  async start() {
    if (this.pendingCount === 0 && this.runningCount === 0) return;
    await this.ensureListener();
    this.isRunning = true;
    this.pump();
  }

  async stopAll() {
    this.isRunning = false;
    const running = this.jobs.filter((j) => j.status === "running");
    await Promise.all(
      running.map((job) =>
        invoke("interrupt_ffmpeg_job", { jobId: job.id }).catch(() => false)
      )
    );
  }

  async cancelAll() {
    this.isRunning = false;
    const running = this.jobs.filter((j) => j.status === "running");
    for (const job of this.jobs) {
      if (job.status === "pending") {
        job.status = "interrupted";
        job.speed = "-";
        job.eta = "-";
      }
    }
    await Promise.all(
      running.map((job) =>
        invoke("interrupt_ffmpeg_job", { jobId: job.id }).catch(() => false)
      )
    );
  }

  async interruptJob(jobId) {
    const job = this.jobs.find((j) => j.id === jobId);
    if (!job) return;
    if (job.status === "pending") {
      job.status = "interrupted";
      job.speed = "-";
      job.eta = "-";
      if (this.isRunning && this.runningCount === 0 && this.pendingCount === 0) {
        this.isRunning = false;
      }
      return;
    }
    if (job.status === "running") {
      await invoke("interrupt_ffmpeg_job", { jobId }).catch(() => false);
    }
  }

  retryJob(jobId) {
    const job = this.jobs.find((j) => j.id === jobId);
    if (!job) return;
    if (job.status === "failed" || job.status === "interrupted") {
      job.status = "pending";
      job.progress = 0;
      job.speed = "-";
      job.eta = "-";
      job.outputPath = "";
      job.error = "";
      if (this.isRunning) {
        this.pump();
      }
    }
  }

  removeJob(jobId) {
    this.jobs = this.jobs.filter((j) => !(j.id === jobId && j.status !== "running"));
  }

  clearCompleted() {
    this.jobs = this.jobs.filter((j) => j.status === "pending" || j.status === "running");
  }

  markOutputSeen(path) {
    if (!this.newlyCreatedPaths.has(path)) return;
    const next = new Set(this.newlyCreatedPaths);
    next.delete(path);
    this.newlyCreatedPaths = next;
  }

  pump() {
    if (!this.isRunning) return;
    const maxWorkers = Math.max(1, Number(settingsStore.workers) || 1);

    while (this.isRunning && this.runningCount < maxWorkers) {
      const nextJob = this.jobs.find((j) => j.status === "pending");
      if (!nextJob) break;
      this.#runOne(nextJob);
    }

    if (this.runningCount === 0 && this.pendingCount === 0) {
      this.isRunning = false;
    }
  }

  async #runOne(job) {
    job.status = "running";
    job.progress = 0;
    job.error = "";

    try {
      const res = await invoke("run_ffmpeg_job", {
        jobId: job.id,
        inputPath: job.inputPath,
        outputDir: job.outputDir,
        ext: job.ext,
        args: job.args,
        overrideExisting: job.overrideExisting,
      });

      job.status = res.status;
      job.outputPath = res.outputPath || "";
      job.error = res.error || "";
      job.eta = res.status === "completed" ? "00:00" : "-";
      if (res.status === "completed") {
        job.progress = 100;
        if (res.entry) {
          const nextPaths = new Set(this.newlyCreatedPaths);
          nextPaths.add(res.entry.path);
          this.newlyCreatedPaths = nextPaths;
          this.completedEntries = [...this.completedEntries, res.entry];
        }
      }
    } catch (err) {
      job.status = "failed";
      job.error = String(err);
      job.eta = "-";
    } finally {
      this.pump();
    }
  }
}

export const queueStore = new QueueStore();
