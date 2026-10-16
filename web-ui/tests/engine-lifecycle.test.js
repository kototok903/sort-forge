import { describe, expect, mock, spyOn, test } from "bun:test";
import { readFileSync } from "node:fs";
import { AnimationController } from "@/controller/AnimationController";
import { PregenEngine } from "@/engines/PregenEngine";
import { LiveEngine } from "@/engines/LiveEngine";
import { initSync, LiveStepper } from "../../rust-core/pkg/sort_forge_core.js";

initSync({
  module: readFileSync(
    new URL("../../rust-core/pkg/sort_forge_core_bg.wasm", import.meta.url)
  ),
});

function deferred() {
  let resolve, reject;
  const promise = new Promise((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

function fixture(preparation = Promise.resolve()) {
  const events = [
    { type: "Compare", i: { arrId: 0, idx: 0 }, j: { arrId: 0, idx: 1 } },
    { type: "Swap", i: { arrId: 0, idx: 0 }, j: { arrId: 0, idx: 1 } },
    { type: "Done" },
  ];
  let position = 0;
  return {
    name: "Lifecycle fixture",
    canSeek: true,
    initialize: mock(async () => {
      await preparation;
      position = 0;
    }),
    dispose: mock(() => {}),
    reset: mock(() => {
      position = 0;
    }),
    getTotalEvents: () => events.length,
    getAllEvents: () => events,
    getEventAt: (idx) => events[idx] ?? null,
    getCurrentPosition: () => position,
    getNextEvents(count) {
      const batch = events.slice(position, position + count);
      position += batch.length;
      return batch;
    },
    seek(next) {
      position = next;
    },
    isDone: () => position === events.length,
  };
}

describe("controller engine ownership", () => {
  test("a playing run pauses during failed replacement and can resume", async () => {
    const request = globalThis.requestAnimationFrame;
    const cancel = globalThis.cancelAnimationFrame;
    globalThis.requestAnimationFrame = mock(() => 1);
    globalThis.cancelAnimationFrame = mock(() => {});
    const controller = new AnimationController();
    try {
      const previous = fixture();
      await controller.initialize(previous, "fixture", [2, 1]);
      controller.stepForward();
      controller.play();
      const gate = deferred();
      const pending = controller.initialize(
        fixture(gate.promise),
        "fixture",
        [4, 3]
      );
      expect(controller.getState().playbackState).toBe("paused");
      expect(controller.getState().currentStep).toBe(1);
      expect(globalThis.cancelAnimationFrame).toHaveBeenCalledTimes(1);
      gate.reject(new Error("failed replacement"));
      await expect(pending).rejects.toThrow("failed replacement");
      controller.play();
      expect(controller.getState().playbackState).toBe("playing");
      expect(globalThis.requestAnimationFrame).toHaveBeenCalledTimes(2);
      expect(previous.reset).not.toHaveBeenCalled();
    } finally {
      controller.dispose();
      globalThis.requestAnimationFrame = request;
      globalThis.cancelAnimationFrame = cancel;
    }
  });

  test("a subscriber can supersede preparation before the candidate starts", async () => {
    const controller = new AnimationController();
    await controller.initialize(fixture(), "fixture", [2, 1]);
    const candidate = fixture();
    const latest = fixture();
    let replacement;
    let requested = false;
    controller.subscribe(() => {
      if (requested) return;
      requested = true;
      replacement = controller.initialize(latest, "fixture", [4, 3]);
    });
    expect(await controller.initialize(candidate, "fixture", [9, 8])).toBe(
      false
    );
    expect(await replacement).toBe(true);
    expect(candidate.initialize).not.toHaveBeenCalled();
    expect(candidate.dispose).toHaveBeenCalledTimes(1);
    expect(controller.getState().workspace.arrays.get(0).values).toEqual([
      4, 3,
    ]);
    controller.dispose();
  });

  test("replacement preserves the old run until commit and never regenerates it", async () => {
    const controller = new AnimationController();
    const previous = fixture();
    await controller.initialize(previous, "fixture", [2, 1]);
    controller.stepForward();
    const before = structuredClone(controller.getState());
    const gate = deferred();
    const next = fixture(gate.promise);
    const input = [4, 3];
    const pending = controller.initialize(next, "fixture", input);
    input[0] = 99;
    expect(controller.getState()).toEqual(before);
    expect(previous.dispose).not.toHaveBeenCalled();
    expect(previous.reset).not.toHaveBeenCalled();
    gate.resolve();
    expect(await pending).toBe(true);
    expect(previous.dispose).toHaveBeenCalledTimes(1);
    expect(previous.reset).not.toHaveBeenCalled();
    expect(controller.getState().workspace.arrays.get(0).values).toEqual([
      4, 3,
    ]);
    expect(controller.getState().currentStep).toBe(0);
    expect(controller.getState().direction).toBe("forward");
    controller.reset();
    expect(next.reset).toHaveBeenCalledTimes(1);
    controller.dispose();
    controller.dispose();
    expect(next.dispose).toHaveBeenCalledTimes(1);
  });

  test("failed preparation frees the candidate and leaves the previous run usable", async () => {
    const controller = new AnimationController();
    const previous = fixture();
    await controller.initialize(previous, "fixture", [2, 1]);
    controller.stepForward();
    const before = structuredClone(controller.getState());
    const gate = deferred();
    const next = fixture(gate.promise);
    const pending = controller.initialize(next, "fixture", [9, 8]);
    gate.reject(new Error("generation failed"));
    await expect(pending).rejects.toThrow("generation failed");
    expect(controller.getState()).toEqual(before);
    expect(next.dispose).toHaveBeenCalledTimes(1);
    expect(previous.dispose).not.toHaveBeenCalled();
    expect(previous.reset).not.toHaveBeenCalled();
    controller.stepForward();
    expect(controller.getState().workspace.arrays.get(0).values).toEqual([
      1, 2,
    ]);
    controller.dispose();
  });

  for (const rejectStale of [false, true]) {
    test(`superseded ${rejectStale ? "failure" : "success"} cannot replace the newer run`, async () => {
      const controller = new AnimationController();
      const previous = fixture();
      await controller.initialize(previous, "fixture", [2, 1]);
      const gate = deferred();
      const stale = fixture(gate.promise);
      const pending = controller.initialize(stale, "fixture", [9, 8]);
      const latest = fixture();
      expect(await controller.initialize(latest, "fixture", [4, 3])).toBe(true);
      expect(stale.dispose).toHaveBeenCalledTimes(1);
      if (rejectStale) gate.reject(new Error("stale error"));
      else gate.resolve();
      expect(await pending).toBe(false);
      expect(stale.dispose).toHaveBeenCalledTimes(1);
      expect(previous.dispose).toHaveBeenCalledTimes(1);
      expect(latest.dispose).not.toHaveBeenCalled();
      expect(controller.getState().workspace.arrays.get(0).values).toEqual([
        4, 3,
      ]);
      controller.dispose();
    });
  }

  for (const action of ["stop", "reset", "dispose"]) {
    test(`${action} cancels pending replacement without late revival`, async () => {
      const controller = new AnimationController();
      const previous = fixture();
      await controller.initialize(previous, "fixture", [2, 1]);
      controller.stepForward();
      const gate = deferred();
      const next = fixture(gate.promise);
      const pending = controller.initialize(next, "fixture", [9, 8]);
      controller[action]();
      expect(next.dispose).toHaveBeenCalledTimes(1);
      gate.resolve();
      expect(await pending).toBe(false);
      expect(next.dispose).toHaveBeenCalledTimes(1);
      expect(controller.getState().currentStep).toBe(action === "stop" ? 1 : 0);
      expect(previous.reset).toHaveBeenCalledTimes(action === "reset" ? 1 : 0);
      expect(previous.dispose).toHaveBeenCalledTimes(
        action === "dispose" ? 1 : 0
      );
      controller.dispose();
    });
  }

  test("a failed newer request does not reactivate a superseded candidate", async () => {
    const controller = new AnimationController();
    await controller.initialize(fixture(), "fixture", [2, 1]);
    const firstGate = deferred();
    const first = fixture(firstGate.promise);
    const firstPending = controller.initialize(first, "fixture", [6, 5]);
    const secondGate = deferred();
    const second = fixture(secondGate.promise);
    const secondPending = controller.initialize(second, "fixture", [4, 3]);
    secondGate.reject(new Error("newer request failed"));
    await expect(secondPending).rejects.toThrow("newer request failed");
    firstGate.resolve();
    expect(await firstPending).toBe(false);
    expect(controller.getState().workspace.arrays.get(0).values).toEqual([
      2, 1,
    ]);
    expect(first.dispose).toHaveBeenCalledTimes(1);
    expect(second.dispose).toHaveBeenCalledTimes(1);
    controller.dispose();
  });

  test("cleanup allows effect reconnection with a fresh engine", async () => {
    const controller = new AnimationController();
    const gate = deferred();
    const first = fixture(gate.promise);
    const pending = controller.initialize(first, "fixture", [2, 1]);
    controller.dispose();
    const listener = mock(() => {});
    controller.subscribe(listener);
    await controller.initialize(fixture(), "fixture", [4, 3]);
    gate.resolve();
    expect(await pending).toBe(false);
    expect(controller.getState().workspace.arrays.get(0).values).toEqual([
      4, 3,
    ]);
    expect(listener).toHaveBeenCalled();
    controller.dispose();
  });

  test("an active engine cannot be mutated in place during replacement", async () => {
    const controller = new AnimationController();
    const engine = fixture();
    await controller.initialize(engine, "fixture", [2, 1]);
    await expect(
      controller.initialize(engine, "fixture", [9, 8])
    ).rejects.toThrow("fresh engine instance");
    expect(engine.initialize).toHaveBeenCalledTimes(1);
    expect(engine.dispose).not.toHaveBeenCalled();
    controller.dispose();
  });
});

describe("real engine resource cleanup", () => {
  for (const Engine of [LiveEngine, PregenEngine]) {
    test(`${Engine.name}: disposal clears data and cancels initialization before allocation`, async () => {
      const engine = new Engine();
      const pending = engine.initialize("bubble", [3, 2, 1]);
      engine.dispose();
      await expect(pending).rejects.toThrow("cancelled");
      expect(engine.getAllEvents()).toEqual([]);
      expect(engine.isDone()).toBe(false);
      await engine.initialize("bubble", [3, 2, 1]);
      expect(engine.getAllEvents().length).toBeGreaterThan(0);
      engine.dispose();
      engine.dispose();
      engine.reset();
      expect(engine.getAllEvents()).toEqual([]);
      expect(engine.getNextEvents(1)).toEqual([]);
      expect(engine.getTotalEvents()).toBe(0);
      expect(engine.getCurrentPosition()).toBe(0);
    });
  }

  test("Live Wasm storage is freed once on replacement, without resetting the old engine", async () => {
    const free = spyOn(LiveStepper.prototype, "free");
    const controller = new AnimationController();
    const engine = new LiveEngine();
    const reset = spyOn(engine, "reset");
    try {
      await controller.initialize(engine, "bubble", [3, 2, 1]);
      await controller.initialize(new PregenEngine(), "bubble", [2, 1]);
      expect(free).toHaveBeenCalledTimes(1);
      expect(reset).not.toHaveBeenCalled();
      engine.dispose();
      expect(free).toHaveBeenCalledTimes(1);
    } finally {
      controller.dispose();
      reset.mockRestore();
      free.mockRestore();
    }
  });

  test("a failed Live constructor preserves its existing valid stepper", async () => {
    const engine = new LiveEngine();
    await engine.initialize("bubble", [3, 2, 1]);
    const events = [...engine.getAllEvents()];
    await expect(engine.initialize("unknown", [9, 8])).rejects.toBe(
      "Unknown live algorithm: unknown"
    );
    expect(engine.getNextEvents(1)).toEqual(events.slice(0, 1));
    engine.dispose();
  });
});
