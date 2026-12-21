// B95. One editor, one open document. Store only successful local attachment reads.
export function previewCache(
  read: (path: string, link: string) => Promise<string>,
  maxChars = 32 * 1024 * 1024,
  maxEntries = 128,
) {
  const ready = new Map<string, string>();
  const pending = new Map<string, Promise<string>>();
  let chars = 0;

  function clear() {
    ready.clear();
    pending.clear();
    chars = 0;
  }

  // Return hits synchronously so a remounted image has its src before first paint.
  function source(path: string, link: string): string | Promise<string> {
    const key = JSON.stringify([path, link]);
    const hit = ready.get(key);
    if (hit !== undefined) {
      ready.delete(key);
      ready.set(key, hit);
      return hit;
    }
    const loading = pending.get(key);
    if (loading) return loading;
    const request = read(path, link).then(data => {
      // A late response cannot repopulate the cache after a reload or site switch.
      if (pending.get(key) === request && data.length <= maxChars && maxEntries > 0) {
        for (const [old, value] of ready) {
          if (ready.size < maxEntries && chars + data.length <= maxChars) break;
          ready.delete(old);
          chars -= value.length;
        }
        ready.set(key, data);
        chars += data.length;
      }
      return data;
    }).finally(() => {
      if (pending.get(key) === request) pending.delete(key);
    });
    pending.set(key, request);
    return request;
  }

  return { source, clear };
}
