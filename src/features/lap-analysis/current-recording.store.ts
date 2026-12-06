import { makeAutoObservable, observableRef, runInAction } from 'mobx';

import type {
  CompletedDrive,
  getCurrentRecording,
} from '@shared/api/lap-analysis.service';
import type {
  AnalysisSet,
  RecentSession,
  SessionLaps,
} from '@shared/contracts/generated/bindings';

interface RecordingAccess {
  find: typeof getCurrentRecording;
  addLaps: (session: SessionLaps) => Promise<AnalysisSet | null>;
  acceptSet: (set: AnalysisSet) => void;
}

export class CurrentRecordingStore {
  autoOpen = false;
  drive: CompletedDrive | null = null;
  state: 'idle' | 'loading' | 'waiting' = 'idle';
  selected: { path: string; session: RecentSession } | null = null;
  private handledDrive: CompletedDrive | null = null;
  private searching = false;
  private selectionRevision = 0;

  constructor(private access: RecordingAccess) {
    makeAutoObservable<
      CurrentRecordingStore,
      'access' | 'handledDrive' | 'searching' | 'selectionRevision'
    >(this, {
      access: false,
      drive: observableRef,
      selected: observableRef,
      handledDrive: observableRef,
      searching: false,
      selectionRevision: false,
    });
  }

  setAutoOpen(enabled: boolean) {
    this.autoOpen = enabled;
  }

  setDrive(drive: CompletedDrive | null) {
    this.drive = drive;
    this.state = 'idle';
  }

  get canAutoOpen() {
    return (
      this.autoOpen && this.drive !== null && this.handledDrive !== this.drive
    );
  }

  cancelAutoOpen() {
    this.selectionRevision += 1;
    this.handledDrive = this.drive;
  }

  clearSelection() {
    this.selected = null;
  }

  async open(automatic = false) {
    const drive = this.drive;
    const revision = this.selectionRevision;

    if (drive === null || this.searching || (automatic && !this.canAutoOpen)) {
      return;
    }

    this.searching = true;
    this.state = 'loading';
    let waiting = false;

    try {
      const recording = await this.access.find(drive);

      if (
        this.drive !== drive ||
        revision !== this.selectionRevision ||
        (automatic && !this.autoOpen)
      ) {
        return;
      }

      if (recording === null) {
        waiting = true;

        return;
      }

      const [path, laps] = recording;
      const set =
        this.selected?.path === path ? null : await this.access.addLaps(laps);

      runInAction(() => {
        if (revision !== this.selectionRevision) {
          return;
        }

        if (set !== null) {
          this.access.acceptSet(set);
        }

        if (this.drive === drive) {
          this.selected = { path, session: laps.session };
          this.handledDrive = drive;
        }
      });
    } catch (error) {
      waiting = true;
      console.warn('Current recording not loaded', error);
    } finally {
      runInAction(() => {
        this.searching = false;

        if (this.drive === drive) {
          this.state = waiting ? 'waiting' : 'idle';
        }
      });
    }
  }
}
