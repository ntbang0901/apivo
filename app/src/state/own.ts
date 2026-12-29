/**
 * What belongs only to this window. Two windows on one workspace still have their own tabs, selected
 * environment and panel sizes, even after reloading.
 */

/** Tells this window from others when hearing news. */
export const WINDOW: string = crypto.randomUUID();

const PREFIX = 's1post ';

export function readOwn(key: string): string | null {
  return sessionStorage.getItem(PREFIX + key);
}

export function writeOwn(key: string, value: string | null): void {
  try {
    if (value === null) sessionStorage.removeItem(PREFIX + key);
    else sessionStorage.setItem(PREFIX + key, value);
  } catch {
    // Out of space the window still works right, only reloading takes the shared state.
  }
}
