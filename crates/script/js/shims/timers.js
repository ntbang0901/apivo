export const setImmediate = (run, ...args) => globalThis.setImmediate(run, ...args);
export const setTimeout = (run, ms, ...args) => globalThis.setTimeout(run, ms, ...args);
export const clearTimeout = (id) => globalThis.clearTimeout(id);
