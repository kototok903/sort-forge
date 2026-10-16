import type { PlaybackEvent } from "@/types/playback";
import type { ISortEngine } from "@/engines/types";
import type { Highlight, RenderState, IRenderer } from "@/renderer/types";
import { applyWorkspaceEvent, createWorkspace } from "@/workspace/reducer";
import type { WorkspaceState } from "@/workspace/types";
import {
  applyOperationCounts,
  emptyOperationCounts,
  type OperationCounts,
} from "@/types/operation-counts";
import {
  BASE_EVENTS_PER_SECOND,
  COMPLETION_EVENTS_PER_SECOND,
  SPEED_DEFAULT,
  SPEED_MAX,
  SPEED_MIN,
} from "@/config";
import { SoundEngine } from "@/sound/SoundEngine";
import type { SoundConfig } from "@/sound/types";

export type PlaybackState = "idle" | "playing" | "paused" | "done";
export type PlaybackDirection = "forward" | "backward";

export interface ControllerState {
  playbackState: PlaybackState;
  direction: PlaybackDirection;
  currentStep: number;
  totalSteps: number;
  speed: number;
  canSeek: boolean;
  workspace: WorkspaceState;
  completedCount: number;
  operationCounts: OperationCounts;
}

interface PendingInitialization {
  engine: ISortEngine;
}

type StateListener = (state: ControllerState) => void;

/**
 * Animation controller that orchestrates playback of sort events.
 */
export class AnimationController {
  private engine: ISortEngine | null = null;
  private pendingInitialization: PendingInitialization | null = null;
  private renderer: IRenderer | null = null;

  // Workspace state
  private initialArray: number[] = [];
  private workspace: WorkspaceState = createWorkspace([]);
  private operationCounts: OperationCounts = emptyOperationCounts();
  private minValue = 0;
  private maxValue = 1;

  // Playback state
  private playbackState: PlaybackState = "idle";
  private direction: PlaybackDirection = "forward";
  private currentStep = 0;
  private totalSteps = 0;
  // Live streams reveal this boundary after their final event is consumed.
  private sortSteps: number | null = null;
  private speed = SPEED_DEFAULT;

  // Animation
  private animationId: number | null = null;
  private lastFrameTime = 0;
  private accumulatedTime = 0;

  // Visual state tracking
  private highlights: Highlight[] = [];

  // Listeners
  private listeners: Set<StateListener> = new Set();

  // Sound
  private soundEngine: SoundEngine = new SoundEngine();

  /** Set the renderer to use */
  setRenderer(renderer: IRenderer): void {
    this.renderer = renderer;
  }

  /** Prepare a fresh engine, retaining the current run until preparation succeeds.
   * Returns false if a newer request or disposal supersedes this one.
   */
  async initialize(
    engine: ISortEngine,
    algorithm: string,
    array: number[]
  ): Promise<boolean> {
    if (
      engine === this.engine ||
      engine === this.pendingInitialization?.engine
    ) {
      throw new Error("A replacement run requires a fresh engine instance");
    }
    this.cancelPendingInitialization();
    const pending = { engine };
    this.pendingInitialization = pending;
    const initialArray = [...array];
    this.haltPlayback();
    this.notifyListeners();
    if (this.pendingInitialization !== pending) return false;
    try {
      await engine.initialize(algorithm, [...initialArray]);
    } catch (error) {
      if (this.pendingInitialization !== pending) return false;
      this.pendingInitialization = null;
      engine.dispose();
      throw error;
    }
    if (this.pendingInitialization !== pending) return false;
    this.pendingInitialization = null;

    // Playback may have been resumed while the new engine was preparing.
    this.haltPlayback();
    const previous = this.engine;
    this.engine = engine;
    this.initialArray = initialArray;
    this.resetWorkspaceState(initialArray);
    this.updateMinMax(initialArray);
    this.soundEngine.setValueRange(this.minValue, this.maxValue);
    this.sortSteps = engine.canSeek ? engine.getTotalEvents() : null;
    this.currentStep = 0;
    this.direction = "forward";
    this.playbackState = "idle";
    this.updateTotalSteps();
    previous?.dispose();
    this.notifyListeners();
    this.render();
    return true;
  }

  /** Release this controller's runs, pending initialization, and audio resources.
   * It can be initialized again after cleanup (including React Strict Mode replay).
   */
  dispose(): void {
    this.cancelPendingInitialization();
    this.haltPlayback();
    this.engine?.dispose();
    this.engine = null;
    this.initialArray = [];
    this.resetWorkspaceState([]);
    this.currentStep = 0;
    this.totalSteps = 0;
    this.sortSteps = null;
    this.direction = "forward";
    this.playbackState = "idle";
    this.soundEngine.dispose();
    this.renderer = null;
    this.listeners.clear();
  }

  /** Start or resume playback */
  play(): void {
    if (!this.engine) return;
    if (this.playbackState === "done") {
      this.reset();
    }
    if (this.engine) {
      this.seekEngine();
    }
    this.direction = "forward";
    this.playbackState = "playing";
    this.resumeSound();
    this.resetPlaybackTiming();
    this.startAnimationLoop();
    this.notifyListeners();
  }

  /** Start or resume backward playback */
  playBackward(): void {
    if (this.playbackState === "done") {
      // If at the end, just start playing backward from current position
    }
    if (this.currentStep <= 0) {
      // Already at start, nothing to play backward
      return;
    }
    this.direction = "backward";
    this.playbackState = "playing";
    this.resumeSound();
    this.resetPlaybackTiming();
    this.startAnimationLoop();
    this.notifyListeners();
  }

  /** Pause playback */
  pause(): void {
    this.soundEngine.cancelPlayback();
    this.playbackState = "paused";
    this.stopAnimationLoop();
    this.notifyListeners();
  }

  /** Stop playback and cancel preparation without resetting the current run. */
  stop(): void {
    this.cancelPendingInitialization();
    this.haltPlayback();
    this.notifyListeners();
  }

  /** Reset to initial state */
  reset(): void {
    this.cancelPendingInitialization();
    this.resetPlaybackTiming();
    this.resetWorkspaceState(this.initialArray);
    this.currentStep = 0;
    this.engine?.reset();
    if (this.engine) {
      this.sortSteps = this.engine.canSeek
        ? this.engine.getTotalEvents()
        : null;
      this.updateTotalSteps();
    }

    if (this.playbackState === "done") {
      this.playbackState = "idle";
    }

    this.notifyListeners();
    this.render();
  }

  /** Step forward one event */
  stepForward(): void {
    if (!this.engine) return;
    this.resumeSound();
    this.resetPlaybackTiming();

    const event = this.getNextPlaybackEvents(1)[0];
    if (event) {
      this.applyEvent(event);
      this.currentStep++;
    }
    this.checkForwardCompletion();

    this.notifyListeners();
    this.render();
  }

  /** Step backward one event */
  stepBackward(): void {
    if (!this.engine || this.currentStep <= 0) return;

    const targetStep = this.currentStep - 1;
    const event = this.getPlaybackEventAt(targetStep);
    if (!event) return;

    this.resumeSound();
    this.resetPlaybackTiming();
    this.soundEngine.playEvent(event, this.workspace, "backward");
    this.applySortEvent(event, "backward");
    this.currentStep = targetStep;
    this.applyVisualStateForStep(this.currentStep);
    this.seekEngine();

    if (this.playbackState === "done") {
      this.playbackState = "paused";
    }

    this.notifyListeners();
    this.render();
  }

  /** Seek to a specific step */
  seekTo(step: number): void {
    if (!this.engine || !this.engine.canSeek) return;
    this.resetPlaybackTiming();

    const targetStep = Math.max(0, Math.min(step, this.totalSteps));

    this.resetWorkspaceState(this.initialArray);

    for (let i = 0; i < Math.min(targetStep, this.sortSteps ?? 0); i++) {
      const event = this.engine.getEventAt(i);
      if (event) {
        this.applySortEvent(event);
      }
    }

    // Apply visual state for the current event
    if (targetStep > 0 && targetStep <= this.totalSteps) {
      const event = this.getPlaybackEventAt(targetStep - 1);
      if (event) {
        this.applyVisualState(event);
      }
    }

    this.currentStep = targetStep;
    if (this.engine.canSeek) {
      this.seekEngine();
    }

    if (this.currentStep >= this.totalSteps) {
      this.playbackState = "done";
      this.stopAnimationLoop();
    } else if (this.playbackState === "done") {
      this.playbackState = "paused";
    }

    this.notifyListeners();
    this.render();
  }

  /** Set playback speed */
  setSpeed(speed: number): void {
    const nextSpeed = Math.max(SPEED_MIN, Math.min(SPEED_MAX, speed));
    if (nextSpeed !== this.speed) this.resetPlaybackTiming();
    this.speed = nextSpeed;
    this.notifyListeners();
  }

  /** Force a re-render with current state (useful after theme changes) */
  forceRender(): void {
    this.render();
  }

  /** Get current state */
  getState(): ControllerState {
    return {
      playbackState: this.playbackState,
      direction: this.direction,
      currentStep: this.currentStep,
      totalSteps: this.totalSteps,
      speed: this.speed,
      canSeek: this.engine?.canSeek ?? false,
      workspace: this.workspace,
      completedCount: this.getCompletedCount(),
      operationCounts: { ...this.operationCounts },
    };
  }

  /** Initialize sound engine (call after user interaction) */
  initSound(): void {
    this.soundEngine.init();
  }

  /** Resume sound context if suspended */
  resumeSound(): void {
    this.soundEngine.resume();
  }

  /** Update sound configuration */
  setSoundConfig(config: Partial<SoundConfig>): void {
    this.soundEngine.setConfig(config);
  }

  /** Get current sound configuration */
  getSoundConfig(): SoundConfig {
    return this.soundEngine.getConfig();
  }

  /** Subscribe to state changes */
  subscribe(listener: StateListener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  // --- Private methods ---

  private haltPlayback(): void {
    this.soundEngine.cancelPlayback();
    this.stopAnimationLoop();
    if (this.playbackState === "playing") this.playbackState = "paused";
  }

  private cancelPendingInitialization(): void {
    const pending = this.pendingInitialization;
    this.pendingInitialization = null;
    pending?.engine.dispose();
  }

  private resetPlaybackTiming(): void {
    this.lastFrameTime = performance.now();
    this.accumulatedTime = 0;
    this.soundEngine.beginPlayback(this.lastFrameTime);
  }

  private getCompletedCount(): number {
    return this.sortSteps === null
      ? 0
      : Math.max(
          0,
          Math.min(this.initialArray.length, this.currentStep - this.sortSteps)
        );
  }

  private isSweeping(): boolean {
    if (this.sortSteps === null) return false;
    return this.direction === "forward"
      ? this.currentStep >= this.sortSteps
      : this.currentStep > this.sortSteps;
  }

  private updateTotalSteps(): void {
    this.totalSteps =
      (this.sortSteps ?? this.engine?.getTotalEvents() ?? 0) +
      this.initialArray.length;
  }

  private seekEngine(): void {
    this.engine?.seek(
      Math.min(this.currentStep, this.sortSteps ?? this.currentStep)
    );
  }

  private getPlaybackEventAt(step: number): PlaybackEvent | null {
    if (this.sortSteps !== null && step >= this.sortSteps) {
      const idx = step - this.sortSteps;
      return idx < this.initialArray.length
        ? { type: "CompleteElement", idx }
        : null;
    }
    return this.engine?.getEventAt(step) ?? null;
  }

  /** Generate the completion tail on demand without storing another event array. */
  private getNextPlaybackEvents(count: number): PlaybackEvent[] {
    if (!this.engine) return [];
    if (this.sortSteps !== null && this.currentStep >= this.sortSteps) {
      const idx = this.getCompletedCount();
      const length = Math.min(count, this.initialArray.length - idx);
      return Array.from({ length }, (_, offset) => ({
        type: "CompleteElement",
        idx: idx + offset,
      }));
    }

    let batch: PlaybackEvent[];
    if (this.engine.canSeek) {
      const length = Math.min(count, (this.sortSteps ?? 0) - this.currentStep);
      batch = [];
      for (let i = 0; i < length; i++) {
        const event = this.engine.getEventAt(this.currentStep + i);
        if (!event) break;
        batch.push(event);
      }
      this.engine.seek(this.currentStep + batch.length);
    } else {
      batch = this.engine.getNextEvents(count);
      if (this.engine.isDone())
        this.sortSteps = this.currentStep + batch.length;
    }
    this.updateTotalSteps();
    return batch;
  }

  private checkForwardCompletion(): void {
    if (this.sortSteps !== null && this.currentStep >= this.totalSteps) {
      this.playbackState = "done";
      this.stopAnimationLoop();
    }
  }

  private startAnimationLoop(): void {
    if (this.animationId !== null) return;

    const animate = (time: number) => {
      if (this.playbackState !== "playing") return;

      const deltaTime = time - this.lastFrameTime;
      this.lastFrameTime = time;

      const sweeping = this.isSweeping();
      const rate = sweeping
        ? COMPLETION_EVENTS_PER_SECOND
        : BASE_EVENTS_PER_SECOND * this.speed;
      const msPerEvent = 1000 / rate;
      this.accumulatedTime += deltaTime;

      const eventsToProcess = Math.floor(this.accumulatedTime / msPerEvent);
      if (eventsToProcess > 0 && this.engine) {
        const firstEventTime = time - this.accumulatedTime + msPerEvent;
        this.accumulatedTime -= eventsToProcess * msPerEvent;

        if (this.direction === "forward") {
          // Forward playback (apply visuals once per frame)
          const batch = this.getNextPlaybackEvents(eventsToProcess);
          let lastEvent: PlaybackEvent | null = null;
          for (const [i, event] of batch.entries()) {
            this.soundEngine.scheduleEvent(
              event,
              this.workspace,
              "forward",
              firstEventTime + i * msPerEvent
            );
            this.applySortEvent(event);
            this.currentStep++;
            lastEvent = event;
          }
          if (lastEvent) {
            this.applyVisualState(lastEvent);
          }
        } else {
          // Backward playback
          let appliedBackward = false;
          // Stop at the phase boundary so sort events keep their own timing.
          const limit = sweeping ? this.getCompletedCount() : this.currentStep;
          for (let i = 0; i < Math.min(eventsToProcess, limit); i++) {
            const targetStep = this.currentStep - 1;
            const event = this.getPlaybackEventAt(targetStep);
            if (!event) {
              if (!this.engine.canSeek) {
                this.playbackState = "paused";
                this.stopAnimationLoop();
              }
              break;
            }

            this.soundEngine.scheduleEvent(
              event,
              this.workspace,
              "backward",
              firstEventTime + i * msPerEvent
            );
            this.applySortEvent(event, "backward");
            this.currentStep = targetStep;
            appliedBackward = true;
          }
          if (appliedBackward) {
            this.applyVisualStateForStep(this.currentStep);
          }
          this.seekEngine();
        }
      }

      // Start a fresh timing interval when switching between sorting and sweeping.
      if (sweeping !== this.isSweeping()) this.accumulatedTime = 0;
      this.updateTotalSteps();

      // Check for completion
      if (this.direction === "forward") {
        this.checkForwardCompletion();
      } else if (this.direction === "backward" && this.currentStep <= 0) {
        this.playbackState = "paused";
        this.stopAnimationLoop();
      }

      this.notifyListeners();
      this.render();

      if (this.playbackState === "playing") {
        this.animationId = requestAnimationFrame(animate);
      }
    };

    this.animationId = requestAnimationFrame(animate);
  }

  private stopAnimationLoop(): void {
    if (this.animationId !== null) {
      cancelAnimationFrame(this.animationId);
      this.animationId = null;
    }
  }

  private applyEvent(event: PlaybackEvent): void {
    this.soundEngine.playEvent(event, this.workspace);
    this.applySortEvent(event);
    this.applyVisualState(event);
  }

  private applySortEvent(
    event: PlaybackEvent,
    direction: PlaybackDirection = "forward"
  ): void {
    if (event.type === "CompleteElement") return;
    applyWorkspaceEvent(this.workspace, event, direction);
    applyOperationCounts(this.operationCounts, event, direction);
  }

  private applyVisualState(event: PlaybackEvent): void {
    this.highlights = [];

    switch (event.type) {
      case "Compare":
        this.highlights = [
          {
            kind: "comparing",
            elements: [event.i, event.j],
          },
        ];
        break;
      case "Swap":
        this.highlights = [
          {
            kind: "swapping",
            elements: [event.i, event.j],
          },
        ];
        break;
      case "Overwrite":
        this.highlights = [{ kind: "writing", elements: [event.dest] }];
        break;
      case "Copy":
        this.highlights = [
          {
            kind: "writing",
            elements: [event.src, event.dest],
          },
        ];
        break;
    }
  }

  private applyVisualStateForStep(step: number): void {
    if (!this.engine) return;

    if (step <= 0) {
      this.highlights = [];
      return;
    }

    const event = this.getPlaybackEventAt(step - 1);
    if (event) {
      this.applyVisualState(event);
    } else {
      this.highlights = [];
    }
  }

  private render(): void {
    if (!this.renderer) return;

    const state: RenderState = {
      workspace: this.workspace,
      completedCount: this.getCompletedCount(),
      minValue: this.minValue,
      maxValue: this.maxValue,
      highlights: this.highlights,
    };

    this.renderer.render(state);
  }

  private resetWorkspaceState(array: number[]): void {
    this.workspace = createWorkspace(array);
    this.operationCounts = emptyOperationCounts();
    this.highlights = [];
  }

  private updateMinMax(array: number[]): void {
    if (array.length === 0) {
      this.minValue = 0;
      this.maxValue = 1;
      return;
    }

    let min = array[0];
    let max = array[0];
    for (let i = 1; i < array.length; i++) {
      min = Math.min(min, array[i]);
      max = Math.max(max, array[i]);
    }
    this.minValue = min;
    this.maxValue = max;
  }

  private notifyListeners(): void {
    const state = this.getState();
    for (const listener of this.listeners) {
      listener(state);
    }
  }
}
