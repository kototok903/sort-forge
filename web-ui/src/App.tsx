import { useState, useEffect, useMemo, useCallback, useRef } from "react";
import { Canvas } from "@/components/Canvas";
import { Controls } from "@/components/Controls";
import { Header } from "@/components/Header";
import { Sidebar } from "@/components/Sidebar";
import { CanvasRenderer } from "@/renderer/CanvasRenderer";
import {
  AnimationController,
  type ControllerState,
} from "@/controller/AnimationController";
import {
  PregenEngine,
  initWasm,
  getAvailableAlgorithms,
  getPregenAlgorithmMetadata,
} from "@/engines/PregenEngine";
import {
  LiveEngine,
  initLiveWasm,
  getAvailableLiveAlgorithms,
} from "@/engines/LiveEngine";
import {
  type ValueMode,
  type ArrayOrder,
  type EngineType,
  SPEED_DEFAULT,
} from "@/config";
import { generateArray } from "@/lib/array-generation";
import { shouldHandlePlaybackShortcut } from "@/lib/shortcuts";
import { adjustSpeed } from "@/lib/playback-speed";
import {
  getPregenArraySizeMax,
  type PregenAlgorithmMetadata,
} from "@/lib/algorithm-limits";
import { usePointerFocus } from "@/hooks/use-pointer-focus";
import { SidebarProvider } from "@/components/ui/sidebar";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Alert, AlertTitle, AlertDescription } from "@/components/ui/alert";
import { Spinner } from "@/components/ui/spinner";
import { THEMES, applyTheme } from "@/themes/themes";
import { useSettings } from "@/settings/useSettings";
import type { SoundWaveform } from "@/sound/types";
import { createWorkspace } from "@/workspace/reducer";
import { emptyOperationCounts } from "@/types/operation-counts";

function App() {
  usePointerFocus();
  // Wasm initialization state
  const [wasmReady, setWasmReady] = useState(false);
  const [wasmError, setWasmError] = useState<string | null>(null);

  // Available algorithms (loaded from Wasm)
  const [pregenAlgorithms, setPregenAlgorithms] = useState<string[]>([]);
  const [pregenAlgorithmMetadata, setPregenAlgorithmMetadata] = useState<
    PregenAlgorithmMetadata[]
  >([]);
  const [liveAlgorithms, setLiveAlgorithms] = useState<string[]>([]);

  // Persisted settings
  const validationContext = useMemo(
    () => ({ pregenAlgorithms, pregenAlgorithmMetadata, liveAlgorithms }),
    [pregenAlgorithms, pregenAlgorithmMetadata, liveAlgorithms]
  );
  const { settings, setSettings } = useSettings(validationContext);

  // Derived state from settings
  const engineType = settings.engineType;
  const algorithms =
    engineType === "pregen" ? pregenAlgorithms : liveAlgorithms;
  const selectedAlgorithm =
    engineType === "pregen" ? settings.pregenAlgorithm : settings.liveAlgorithm;
  const arraySize =
    engineType === "pregen" ? settings.pregenArraySize : settings.liveArraySize;

  // Controller state (synced from AnimationController)
  const [controllerState, setControllerState] = useState<ControllerState>({
    playbackState: "idle",
    direction: "forward",
    currentStep: 0,
    totalSteps: 0,
    speed: SPEED_DEFAULT,
    canSeek: false,
    workspace: createWorkspace([]),
    completedCount: 0,
    operationCounts: emptyOperationCounts(),
  });

  // Loading state
  const [isGenerating, setIsGenerating] = useState(false);
  const [generationError, setGenerationError] = useState<string | null>(null);
  const generation = useRef({
    mounted: false,
    busy: false,
    request: 0,
    started: false,
  });

  // Create stable instances of renderer and controller
  const renderer = useMemo(() => new CanvasRenderer(), []);
  const controller = useMemo(() => new AnimationController(), []);

  // Initialize Wasm on mount
  useEffect(() => {
    let active = true;
    Promise.all([initWasm(), initLiveWasm()])
      .then(() => {
        if (!active) return;
        setWasmReady(true);
        setPregenAlgorithms(getAvailableAlgorithms());
        setPregenAlgorithmMetadata(getPregenAlgorithmMetadata());
        setLiveAlgorithms(getAvailableLiveAlgorithms());
      })
      .catch((error) => {
        if (!active) return;
        setWasmError(error instanceof Error ? error.message : String(error));
      });
    return () => {
      active = false;
    };
  }, []);

  // Connect renderer to controller
  useEffect(() => {
    controller.setRenderer(renderer);
  }, [controller, renderer]);

  // Subscribe to controller state changes
  useEffect(() => {
    const unsubscribe = controller.subscribe(setControllerState);
    return unsubscribe;
  }, [controller]);

  // Release runs and pending work on unmount; effects can reconnect in Strict Mode.
  useEffect(() => {
    const state = generation.current;
    state.mounted = true;
    return () => {
      state.mounted = false;
      state.request++;
      state.busy = false;
      state.started = false;
      controller.dispose();
    };
  }, [controller]);

  // Generate and start sort
  const handleGenerate = useCallback(async () => {
    const state = generation.current;
    if (!wasmReady || state.busy) return;
    state.busy = true;
    const request = ++state.request;

    setIsGenerating(true);
    setGenerationError(null);
    try {
      const array = generateArray({
        size: arraySize,
        values: settings.valueMode,
        order: settings.arrayOrder,
      });
      const engine =
        engineType === "pregen" ? new PregenEngine() : new LiveEngine();
      await controller.initialize(engine, selectedAlgorithm, array);
    } catch (error) {
      if (state.mounted && request === state.request) {
        setGenerationError(
          error instanceof Error ? error.message : String(error)
        );
      }
    } finally {
      if (state.mounted && request === state.request) {
        state.busy = false;
        setIsGenerating(false);
      }
    }
  }, [
    wasmReady,
    arraySize,
    selectedAlgorithm,
    controller,
    settings.valueMode,
    settings.arrayOrder,
    engineType,
  ]);

  // Initial generation uses the same loading and error handling as the button.
  useEffect(() => {
    if (
      wasmReady &&
      algorithms.length > 0 &&
      selectedAlgorithm &&
      !generation.current.started
    ) {
      generation.current.started = true;
      void handleGenerate();
    }
  }, [wasmReady, algorithms.length, selectedAlgorithm, handleGenerate]);

  // Apply theme when it changes
  useEffect(() => {
    const theme = THEMES[settings.themeId];
    applyTheme(theme);
    renderer.setTheme(theme.viz);
    controller.forceRender();
  }, [settings.themeId, renderer, controller]);

  // Apply sound settings when they change
  useEffect(() => {
    controller.setSoundConfig({
      waveform: settings.soundWaveform,
      volume: settings.soundMuted ? 0 : settings.soundVolume,
    });
    // Initialize audio context if sound is enabled
    if (settings.soundWaveform !== "none") {
      controller.initSound();
    }
  }, [
    settings.soundWaveform,
    settings.soundVolume,
    settings.soundMuted,
    controller,
  ]);

  // Handle engine type change
  const handleEngineTypeChange = useCallback(
    (type: EngineType) => {
      setSettings({ engineType: type });
    },
    [setSettings]
  );

  // Handle algorithm change
  const handleAlgorithmChange = useCallback(
    (algorithm: string) => {
      if (engineType === "pregen") {
        setSettings({ pregenAlgorithm: algorithm });
      } else {
        setSettings({ liveAlgorithm: algorithm });
      }
    },
    [engineType, setSettings]
  );

  // Handle array size change
  const handleArraySizeChange = useCallback(
    (size: number) => {
      if (engineType === "pregen") {
        setSettings({ pregenArraySize: size });
      } else {
        setSettings({ liveArraySize: size });
      }
    },
    [engineType, setSettings]
  );

  const handleValueModeChange = useCallback(
    (valueMode: ValueMode) => setSettings({ valueMode }),
    [setSettings]
  );

  const handleArrayOrderChange = useCallback(
    (arrayOrder: ArrayOrder) => setSettings({ arrayOrder }),
    [setSettings]
  );

  // Handle theme change
  const handleThemeChange = useCallback(
    (themeId: string) => {
      setSettings({ themeId: themeId as import("@/themes/types").ThemeId });
    },
    [setSettings]
  );

  // Handle sound waveform change
  const handleSoundWaveformChange = useCallback(
    (waveform: SoundWaveform) => {
      if (waveform !== "none") {
        controller.initSound();
        controller.resumeSound();
      }
      controller.setSoundConfig({ waveform });
      setSettings({ soundWaveform: waveform });
    },
    [controller, setSettings]
  );

  // Handle sound volume change
  const handleSoundVolumeChange = useCallback(
    (volume: number) => {
      controller.setSoundConfig({ volume });
      setSettings({ soundVolume: volume, soundMuted: false });
    },
    [controller, setSettings]
  );

  const handleToggleMute = useCallback(() => {
    if (settings.soundWaveform === "none") return;
    const soundMuted = !settings.soundMuted;
    controller.setSoundConfig({
      volume: soundMuted ? 0 : settings.soundVolume,
    });
    if (!soundMuted) controller.resumeSound();
    setSettings({ soundMuted });
  }, [
    controller,
    settings.soundMuted,
    settings.soundVolume,
    settings.soundWaveform,
    setSettings,
  ]);

  // Playback handlers
  const handlePlay = useCallback(() => controller.play(), [controller]);
  const handlePlayBackward = useCallback(
    () => controller.playBackward(),
    [controller]
  );
  const handlePause = useCallback(() => controller.pause(), [controller]);
  const handleStepForward = useCallback(
    () => controller.stepForward(),
    [controller]
  );
  const handleStepBackward = useCallback(
    () => controller.stepBackward(),
    [controller]
  );
  const handleSeek = useCallback(
    (step: number) => controller.seekTo(step),
    [controller]
  );
  const handleSpeedChange = useCallback(
    (speed: number) => controller.setSpeed(speed),
    [controller]
  );
  const handleReset = useCallback(() => controller.reset(), [controller]);

  const handleSidebarOpenChange = useCallback(
    (open: boolean) => {
      setSettings({ sidebarOpen: open });
    },
    [setSettings]
  );
  const handleCanvasResize = useCallback(
    () => controller.forceRender(),
    [controller]
  );

  // Keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (!shouldHandlePlaybackShortcut(e)) return;

      switch (e.code) {
        case "Space":
          e.preventDefault();
          if (controllerState.playbackState === "playing") {
            controller.pause();
          } else if (e.shiftKey) {
            controller.playBackward();
          } else {
            controller.play();
          }
          break;
        case "ArrowRight":
          e.preventDefault();
          controller.stepForward();
          break;
        case "ArrowLeft":
          e.preventDefault();
          controller.stepBackward();
          break;
        case "KeyR":
          e.preventDefault();
          controller.reset();
          break;
        case "ArrowUp":
        case "Equal":
        case "NumpadAdd":
          e.preventDefault();
          controller.setSpeed(adjustSpeed(controller.getState().speed, 1));
          break;
        case "ArrowDown":
        case "Minus":
        case "NumpadSubtract":
          e.preventDefault();
          controller.setSpeed(adjustSpeed(controller.getState().speed, -1));
          break;
        case "KeyM":
          e.preventDefault();
          handleToggleMute();
          break;
        case "KeyG":
          e.preventDefault();
          handleGenerate();
          break;
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    controller,
    controllerState.playbackState,
    handleGenerate,
    handleToggleMute,
  ]);

  // Show loading state
  if (!wasmReady) {
    return (
      <div className="flex h-dvh items-center justify-center bg-background p-4">
        {wasmError ? (
          <Alert variant="destructive" className="max-w-md">
            <AlertTitle>Unable to load SortForge</AlertTitle>
            <AlertDescription>{wasmError}</AlertDescription>
          </Alert>
        ) : (
          <div
            role="status"
            className="flex items-center gap-2 text-muted-foreground"
          >
            <Spinner aria-hidden="true" />
            Initializing…
          </div>
        )}
      </div>
    );
  }

  return (
    <TooltipProvider delay={400}>
      <SidebarProvider
        open={settings.sidebarOpen}
        onOpenChange={handleSidebarOpenChange}
        style={{ "--sidebar-width": "15rem" } as React.CSSProperties}
        className="h-dvh min-h-0 flex-col overflow-hidden bg-background"
        onClick={() => controller.resumeSound()}
      >
        {/* Header */}
        <Header counts={controllerState.operationCounts} />
        {generationError && (
          <Alert variant="destructive">
            <AlertTitle>Generation failed</AlertTitle>
            <AlertDescription>{generationError}</AlertDescription>
          </Alert>
        )}

        {/* Main content area */}
        <div className="flex-1 flex min-h-0">
          {/* Canvas */}
          <main className="flex-1 min-w-0">
            <Canvas renderer={renderer} onResize={handleCanvasResize} />
          </main>

          {/* Sidebar */}
          <Sidebar
            engineType={engineType}
            algorithms={algorithms}
            selectedAlgorithm={selectedAlgorithm}
            valueMode={settings.valueMode}
            arrayOrder={settings.arrayOrder}
            arraySize={arraySize}
            pregenArraySizeMax={getPregenArraySizeMax(
              settings.pregenAlgorithm,
              pregenAlgorithmMetadata
            )}
            themeId={settings.themeId}
            soundWaveform={settings.soundWaveform}
            soundVolume={settings.soundVolume}
            soundMuted={settings.soundMuted}
            onToggleMute={handleToggleMute}
            onEngineTypeChange={handleEngineTypeChange}
            onAlgorithmChange={handleAlgorithmChange}
            onValueModeChange={handleValueModeChange}
            onArrayOrderChange={handleArrayOrderChange}
            onArraySizeChange={handleArraySizeChange}
            onThemeChange={handleThemeChange}
            onSoundWaveformChange={handleSoundWaveformChange}
            onSoundVolumeChange={handleSoundVolumeChange}
            onGenerate={handleGenerate}
            disabled={isGenerating}
          />
        </div>

        {/* Footer controls */}
        <Controls
          playbackState={controllerState.playbackState}
          direction={controllerState.direction}
          currentStep={controllerState.currentStep}
          totalSteps={controllerState.totalSteps}
          speed={controllerState.speed}
          canSeek={controllerState.canSeek}
          onPlayForward={handlePlay}
          onPlayBackward={handlePlayBackward}
          onPause={handlePause}
          onStepForward={handleStepForward}
          onStepBackward={handleStepBackward}
          onSeek={handleSeek}
          onSpeedChange={handleSpeedChange}
          onReset={handleReset}
        />
      </SidebarProvider>
    </TooltipProvider>
  );
}

export default App;
