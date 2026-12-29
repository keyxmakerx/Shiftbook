// Work still on its way to the app (every call through `attempt`), so that locking or closing
// can wait for a save that has just been started.

const calls = new Set<Promise<unknown>>();

/** Count `call` until it settles. */
export function track<T>(call: Promise<T>): Promise<T> {
  calls.add(call);
  const done = () => void calls.delete(call);
  call.then(done, done);
  return call;
}

/** Wait until nothing is on its way, including what a finished call starts next. */
export async function settled(): Promise<void> {
  do {
    await Promise.allSettled([...calls]);
    await new Promise((next) => setTimeout(next, 0));
  } while (calls.size > 0);
}
