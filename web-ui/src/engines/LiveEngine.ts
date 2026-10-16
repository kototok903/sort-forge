import type { SortEvent } from "@/types/events";
import type { ISortEngine } from "@/engines/types";
import { initWasm } from "@/engines/PregenEngine";

// Will be set after wasm init
let LiveStepperClass: typeof import("sort-forge-core").LiveStepper | null =
  null;
let getLiveAlgorithms:
  | typeof import("sort-forge-core").get_live_algorithms
  | null = null;

/**
 * Initialize Live engine Wasm bindings.
 */
export async function initLiveWasm(): Promise<void> {
  await initWasm();
  const wasm = await import("sort-forge-core");
  LiveStepperClass = wasm.LiveStepper;
  getLiveAlgorithms = wasm.get_live_algorithms;
}

/**
 * Get list of available live algorithms.
 */
export function getAvailableLiveAlgorithms(): string[] {
  if (!getLiveAlgorithms) {
    throw new Error("Live Wasm not initialized. Call initLiveWasm() first.");
  }
  return getLiveAlgorithms() as string[];
}

/**
 * V2 Live Engine.
 *
 * Generates events on-demand via state machine steppers.
 * Suitable for large arrays where pregeneration would use too much memory.
 */
export class LiveEngine implements ISortEngine {
  readonly name = "Live (V2)";
  readonly canSeek = false;

  private stepper: InstanceType<
    typeof import("sort-forge-core").LiveStepper
  > | null = null;
  private originalArray: number[] = [];
  private algorithm: string = "";
  private position = 0;
  private eventBuffer: SortEvent[] = [];
  private bufferStart = 0;
  private totalEventsGenerated = 0;
  private done = false;
  private initialization = 0;

  private readonly BATCH_SIZE = 200;
  private readonly BUFFER_BATCHES = 3;

  async initialize(algorithm: string, array: number[]): Promise<void> {
    const initialization = ++this.initialization;
    await initLiveWasm();
    if (initialization !== this.initialization) {
      throw new Error("Engine initialization was cancelled");
    }

    if (!LiveStepperClass) {
      throw new Error("LiveStepper not available");
    }

    // Construct first so a constructor error never leaves a freed pointer installed.
    const stepper = new LiveStepperClass(algorithm, array);
    const previous = this.stepper;
    this.stepper = stepper;
    previous?.free();
    this.originalArray = [...array];
    this.algorithm = algorithm;
    this.clearBuffer();
    try {
      this.fillBufferAhead();
    } catch (error) {
      this.dispose();
      throw error;
    }
  }

  getNextEvents(count: number): SortEvent[] {
    if (!this.stepper) return [];

    this.ensureBufferAhead();

    const bufferOffset = this.position - this.bufferStart;
    const available = this.eventBuffer.slice(
      bufferOffset,
      bufferOffset + count
    );
    this.position += available.length;

    this.trimBufferBehind();

    return available;
  }

  getAllEvents(): SortEvent[] {
    // Not supported for live engine - would defeat the purpose
    return this.eventBuffer;
  }

  getEventAt(index: number): SortEvent | null {
    if (index < this.bufferStart) return null;
    const bufferOffset = index - this.bufferStart;
    if (bufferOffset >= this.eventBuffer.length) return null;
    return this.eventBuffer[bufferOffset];
  }

  getTotalEvents(): number {
    // For live engine, this is an estimate/current count
    return this.totalEventsGenerated;
  }

  getCurrentPosition(): number {
    return this.position;
  }

  seek(position: number): void {
    // Limited seeking within buffer only
    if (
      position >= this.bufferStart &&
      position <= this.bufferStart + this.eventBuffer.length
    ) {
      this.position = position;
    }
  }

  reset(): void {
    this.initialization++;
    const stepper =
      LiveStepperClass && this.algorithm
        ? new LiveStepperClass(this.algorithm, [...this.originalArray])
        : null;
    const previous = this.stepper;
    this.stepper = stepper;
    previous?.free();
    this.clearBuffer();
    this.fillBufferAhead();
  }

  dispose(): void {
    this.initialization++;
    const stepper = this.stepper;
    this.stepper = null;
    stepper?.free();
    this.originalArray = [];
    this.algorithm = "";
    this.clearBuffer();
  }

  isDone(): boolean {
    return this.done && this.position >= this.totalEventsGenerated;
  }

  // --- Private methods ---

  private clearBuffer(): void {
    this.position = 0;
    this.eventBuffer = [];
    this.bufferStart = 0;
    this.totalEventsGenerated = 0;
    this.done = false;
  }

  private fillBufferAhead(): void {
    if (!this.stepper || this.done) return;

    const targetSize = this.BATCH_SIZE * this.BUFFER_BATCHES;
    const bufferOffset = this.position - this.bufferStart;
    while (
      this.eventBuffer.length - bufferOffset < targetSize &&
      !this.stepper.is_done()
    ) {
      const events = this.stepper.step(this.BATCH_SIZE) as SortEvent[];
      if (events.length === 0) {
        break;
      }
      this.eventBuffer.push(...events);
      this.totalEventsGenerated += events.length;

      if (this.stepper.is_done()) {
        this.done = true;
        break;
      }
    }
  }

  private ensureBufferAhead(): void {
    const bufferOffset = this.position - this.bufferStart;
    const eventsAhead = this.eventBuffer.length - bufferOffset;
    const threshold = this.BATCH_SIZE * 2;

    if (eventsAhead < threshold) {
      this.fillBufferAhead();
    }
  }

  private trimBufferBehind(): void {
    const maxBehind = this.BATCH_SIZE * this.BUFFER_BATCHES;
    const eventsBehind = this.position - this.bufferStart;

    if (eventsBehind > maxBehind) {
      const trimCount = eventsBehind - maxBehind;
      this.eventBuffer = this.eventBuffer.slice(trimCount);
      this.bufferStart += trimCount;
    }
  }
}
