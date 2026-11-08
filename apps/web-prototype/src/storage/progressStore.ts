import {
  PROGRESS_STORAGE_KEY,
  createEmptyProgress,
  parseProgress,
  serializeProgress,
  type ProgressState,
} from "../domain/progress.ts";

export interface ProgressStore {
  load(): ProgressState;
  save(state: ProgressState): void;
  clear(): void;
}

function getStorage(): Storage | null {
  try {
    if (typeof window === "undefined") return null;
    return window.localStorage;
  } catch {
    return null;
  }
}

/**
 * Device-local persistence for the prototype. Kept behind an interface so a
 * future IndexedDB / account-backed store can replace it without touching UI.
 */
export const browserProgressStore: ProgressStore = {
  load() {
    const storage = getStorage();
    if (!storage) return createEmptyProgress();

    const raw = storage.getItem(PROGRESS_STORAGE_KEY);
    const parsed = parseProgress(raw);

    if (raw && storage.getItem(`${PROGRESS_STORAGE_KEY}.corrupt`) === null) {
      try {
        const decoded: unknown = JSON.parse(raw);
        const looksValid =
          typeof decoded === "object" && decoded !== null && "version" in decoded;
        if (!looksValid) {
          storage.setItem(`${PROGRESS_STORAGE_KEY}.corrupt`, raw);
        }
      } catch {
        storage.setItem(`${PROGRESS_STORAGE_KEY}.corrupt`, raw);
      }
    }

    return parsed;
  },

  save(state) {
    const storage = getStorage();
    if (!storage) return;
    try {
      storage.setItem(PROGRESS_STORAGE_KEY, serializeProgress(state));
    } catch {
      // Storage can be unavailable in private mode or when the device is full.
      // The in-memory session keeps working; durability is not claimed.
    }
  },

  clear() {
    const storage = getStorage();
    if (!storage) return;
    storage.removeItem(PROGRESS_STORAGE_KEY);
    storage.removeItem(`${PROGRESS_STORAGE_KEY}.corrupt`);
  },
};
