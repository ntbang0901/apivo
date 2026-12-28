// Calls to the outside (network, cookies, vault). Rust answers later, by sequence number.
// `resume(run)` wraps what runs when the answer arrives, for places that have to remember what the code was doing.
function createHost(native, resume = (run) => run) {
  const waiting = new Map();

  function call(kind, payload) {
    return new Promise((resolve, reject) => {
      waiting.set(native.call(kind, JSON.stringify(payload)), { resolve: resume(resolve), reject: resume(reject) });
    });
  }

  function settle(id, ok, json) {
    const caller = waiting.get(id);
    if (!caller) return;
    waiting.delete(id);
    const value = JSON.parse(json);
    if (ok) caller.resolve(value);
    else caller.reject(toError(value));
  }

  return { call, settle };
}

// A network error lists both name and message, so `JSON.stringify(error)` does not give `{}`.
function toError({ message, code, fields }) {
  if (!code) return new Error(message);
  const Kind = fields?.name === 'RangeError' ? RangeError : Error;
  const error = new Kind(message);
  const shown = { ...fields, code, name: Kind.name, message };
  for (const [key, value] of Object.entries(shown)) {
    Object.defineProperty(error, key, { value, enumerable: true, writable: true, configurable: true });
  }
  return error;
}

// These functions take callback(error, result), or return a Promise without a callback.
function withCallback(promise, callback) {
  if (typeof callback !== 'function') return promise;
  promise.then(
    (value) => callback(null, value),
    (error) => callback(error),
  );
  return undefined;
}

module.exports = { createHost, toError, withCallback };
