import { compareStructural, reaction, type IReactionDisposer } from 'mobx';
import { getCurrentWindow } from '@tauri-apps/api/window';

import type { MainRoot } from '@app/roots/main-root';
import type { RecordingSession } from '@shared/api/lap-analysis.service';

type AnalysisRoot = Pick<
  MainRoot,
  'lapAnalysis' | 'sim' | 'appSettings' | 'player' | 'session'
>;
const RECORDING_POLL_MS = 1000;
const MS_PER_SECOND = 1000;
const HEADER_CLOCK_MARGIN_SECONDS = 1;
const AUTO_OPEN_PREFERENCE = 'analysis.currentRecording.autoOpen';

/**
 * The lap analysis' telemetry follows its lap set and the game rule: the
 * game running, the main window away and the setting off drop it; focus
 * back loads it again.
 */
export const registerAnalysisSync = async (
  root: AnalysisRoot
): Promise<() => void> => {
  const mainWindow = getCurrentWindow();
  const analysis = root.lapAnalysis;
  let driving: (RecordingSession & { enteredAt: number }) | null = null;
  const refreshRecording = () => {
    if (analysis.currentRecording.canAutoOpen) {
      void analysis.currentRecording.open(true);
    }
  };
  analysis.currentRecording.setAutoOpen(
    localStorage.getItem(AUTO_OPEN_PREFERENCE) === 'true'
  );
  const unlistenFocus = await mainWindow.onFocusChanged(
    ({ payload: focused }) => {
      root.lapAnalysis.setGate({
        ...root.lapAnalysis.gate,
        windowFocused: focused,
      });
    }
  );
  const disposers: IReactionDisposer[] = [
    reaction(
      () => analysis.currentRecording.autoOpen,
      (enabled) => {
        localStorage.setItem(AUTO_OPEN_PREFERENCE, String(enabled));
        refreshRecording();
      }
    ),
    reaction(
      () => ({
        connected: root.sim.isConnected,
        onTrack: root.player.carStatus?.is_on_track,
        subsessionId: root.session.sessionInfo?.subSessionId ?? null,
        sessionNum: root.session.sessionInfo?.currentSessionNum,
        trackId: root.session.sessionInfo?.trackId,
        carId: root.session.playerCar?.carId,
      }),
      ({ connected, onTrack, subsessionId, sessionNum, trackId, carId }) => {
        if (!connected) {
          driving = null;
          analysis.currentRecording.setDrive(null);

          return;
        }

        const now = Math.floor(Date.now() / MS_PER_SECOND);
        if (
          onTrack &&
          sessionNum !== undefined &&
          trackId !== undefined &&
          carId !== undefined
        ) {
          const identity =
            subsessionId !== null && subsessionId > 0 ? subsessionId : null;
          const sameDrive =
            driving !== null &&
            driving.subsessionId === identity &&
            driving.trackId === trackId &&
            driving.carId === carId;
          driving = {
            subsessionId: identity,
            sessionNum,
            trackId,
            carId,
            enteredAt:
              sameDrive && driving !== null
                ? driving.enteredAt
                : now - HEADER_CLOCK_MARGIN_SECONDS,
          };
          analysis.currentRecording.setDrive(null);
        }

        if (onTrack === false && driving !== null) {
          analysis.currentRecording.setDrive({ ...driving, leftAt: now });
          driving = null;
          refreshRecording();
        }
      },
      { fireImmediately: true, equals: compareStructural }
    ),
    reaction(
      () => ({
        simConnected: root.sim.isConnected,
        keepWhileGameRuns:
          root.appSettings.appSettings.analysisKeepWhileGameRuns,
      }),
      (inputs) =>
        root.lapAnalysis.setGate({ ...root.lapAnalysis.gate, ...inputs }),
      { fireImmediately: true, equals: compareStructural }
    ),
    reaction(
      () => ({
        holds: root.lapAnalysis.holdsTelemetry,
        laps: root.lapAnalysis.laps.map(
          (lap) => `${lap.lap.path}|${lap.lap.sessionNum}|${lap.lap.lapNum}`
        ),
      }),
      () => void root.lapAnalysis.syncTelemetry(),
      { fireImmediately: true, equals: compareStructural }
    ),
    // The charts ask for their channels once the laps are in memory.
    reaction(
      () => ({
        telemetry: root.lapAnalysis.telemetry,
        charts: [...root.appSettings.appSettings.analysisChannels],
        laps: root.lapAnalysis.laps.map(
          (lap) => `${lap.lap.path}|${lap.lap.sessionNum}|${lap.lap.lapNum}`
        ),
      }),
      ({ charts }) => void root.lapAnalysis.fetchCharts(charts),
      { fireImmediately: true, equals: compareStructural }
    ),
  ];

  root.lapAnalysis.setGate({
    ...root.lapAnalysis.gate,
    windowFocused: await mainWindow.isFocused(),
  });
  const recordingPoll = setInterval(refreshRecording, RECORDING_POLL_MS);

  return () => {
    clearInterval(recordingPoll);
    unlistenFocus();
    disposers.forEach((dispose) => dispose());
  };
};
