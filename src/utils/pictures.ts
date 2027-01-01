/** Loads pictures for `<img>`, a few at once, and remembers the latest. */
export interface Pictures<K> {
  /** `undefined` until it was loaded, `null` when there is none. */
  get: (key: K) => string | null | undefined;
  /** Calls back once it is there, unless the returned function is called first. */
  load: (key: K, done: () => void) => () => void;
  /** What was loaded is out of date. */
  forget: (key: K) => void;
}

interface Options<K> {
  name: (key: K) => string;
  fetch: (key: K) => Promise<ArrayBuffer>;
  toUrl: (bytes: ArrayBuffer) => string;
  release: (url: string) => void;
  /** How many to remember. */
  most: number;
  atOnce: number;
}

interface Waiting {
  start: () => void;
  listeners: Set<() => void>;
  started: boolean;
}

export function createPictures<K>({ name, fetch, toUrl, release, most, atOnce }: Options<K>): Pictures<K> {
  /** The one that was asked for last is at the end. */
  const loaded = new Map<string, string | null>();
  const waiting = new Map<string, Waiting>();
  let running = 0;

  const drop = (id: string) => {
    const url = loaded.get(id);
    if (url) release(url);
    loaded.delete(id);
  };
  const next = () => {
    for (const entry of waiting.values()) {
      if (running >= atOnce) return;
      if (!entry.started) entry.start();
    }
  };
  const start = async (key: K, id: string, entry: Waiting) => {
    entry.started = true;
    running++;
    let url: string | null = null;
    try {
      const bytes = await fetch(key);
      if (bytes.byteLength > 0) url = toUrl(bytes);
    } catch (error) {
      console.warn("A picture could not be loaded", error);
    }
    running--;
    waiting.delete(id);
    drop(id);
    loaded.set(id, url);
    for (const old of loaded.keys()) {
      if (loaded.size <= most) break;
      drop(old);
    }
    for (const done of entry.listeners) done();
    next();
  };

  return {
    get: (key) => loaded.get(name(key)),
    load(key, done) {
      const id = name(key);
      let entry = waiting.get(id);
      if (!entry) {
        const added: Waiting = { start: () => void start(key, id, added), listeners: new Set(), started: false };
        entry = added;
        waiting.set(id, entry);
      }
      const { listeners } = entry;
      listeners.add(done);
      next();
      return () => {
        listeners.delete(done);
        // Scrolled past before its turn came.
        const entry = waiting.get(id);
        if (entry && !entry.started && entry.listeners.size === 0) waiting.delete(id);
      };
    },
    forget: (key) => drop(name(key)),
  };
}

/** The same with what browsers have for it. */
export const browserPictures = <K>(options: Pick<Options<K>, "name" | "fetch" | "most">) =>
  createPictures({
    ...options,
    atOnce: 6,
    toUrl: (bytes) => URL.createObjectURL(new Blob([bytes])),
    release: (url) => URL.revokeObjectURL(url),
  });
