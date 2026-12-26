import type { DockPreferences, PreferenceSnapshot } from "../types/ipc";

type Change = Partial<DockPreferences>;

/** Fast enough to follow a slider, slow enough not to flood the disk. */
const INTERVAL = 50;

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Sends changes one batch at a time. Changes made while one is on its way are
 * merged into the next, so a dragged slider never queues up stale values.
 */
export function createPreferenceSender(
  send: (change: Change, revision: number) => Promise<PreferenceSnapshot>,
  show: (preferences: DockPreferences) => void,
) {
  let confirmed: PreferenceSnapshot | null = null;
  let sending: Change = {};
  let waiting: { change: Change; sent: Promise<void> } | null = null;
  let previous: Promise<unknown> = Promise.resolve();
  let pendingResets = 0;

  const refresh = () => {
    if (confirmed) show({ ...confirmed.preferences, ...sending, ...waiting?.change });
  };

  // Events and command replies can arrive in either order, even across windows.
  function confirm(snapshot: PreferenceSnapshot) {
    if (confirmed && snapshot.revision <= confirmed.revision) return;
    if (confirmed && snapshot.resetRevision > confirmed.revision && pendingResets === 0) {
      waiting = null;
    }
    confirmed = snapshot;
    sending = {};
    refresh();
  }

  return {
    confirm,
    /** Discard unsent edits and let the current write finish before resetting.
     * Edits made after the click belong to the next batch. */
    reset(reset: () => Promise<PreferenceSnapshot>): Promise<void> {
      waiting = null;
      pendingResets++;
      refresh();
      const result = previous.then(reset).then(confirm).finally(() => {
        pendingResets--;
      });
      previous = result.catch(() => undefined);
      return result;
    },
    /** Shows the change at once. Rejects if it is refused, after undoing it. */
    change(change: Change): Promise<void> {
      if (waiting) {
        Object.assign(waiting.change, change);
      } else {
        const batch = { change: { ...change }, sent: Promise.resolve() };
        batch.sent = previous.then(async () => {
          if (waiting !== batch) return;
          waiting = null;
          sending = batch.change;
          try {
            confirm(await send(batch.change, confirmed?.revision ?? 0));
          } catch (error) {
            sending = {};
            refresh();
            throw error;
          }
        });
        waiting = batch;
        previous = batch.sent.catch(() => undefined).then(() => pause(INTERVAL));
      }
      refresh();
      return waiting.sent;
    },
  };
}
