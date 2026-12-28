// Runs every time an environment is opened, so only getters may be defined here. The heavy part
// sits behind internal().
module.exports = (global, load, native, registryName) => {
  const cache = Object.create(null);
  const groups = Object.create(null);
  const rust = group => (groups[group] ??= native(group));

  // A Node module that needs additions has a file in node/; the others use the library in vendor/
  // directly.
  const adapted = new Set(['buffer', 'querystring', 'timers', 'url', 'util']);

  const internal = name => {
    const id = name.includes('/') ? name : (adapted.has(name) ? 'node/' : 'vendor/') + name;
    let mod = cache[id];
    if (!mod) {
      mod = cache[id] = { exports: {} };
      try {
        load(id)(mod, mod.exports, internal, rust);
      } catch (e) {
        // Possibly out of memory or out of time. Drop the half-loaded state so the next call loads
        // from scratch.
        delete cache[id];
        throw e;
      }
    }
    return mod.exports;
  };

  const lazy = (name, id, enumerable = false) => {
    let made;
    Object.defineProperty(global, name, {
      configurable: true,
      enumerable,
      // The getter stays after the first read: whoever opens the environment finds the original
      // through it once a script has overwritten it.
      get() {
        made ??= internal(id)[name];
        return made;
      },
      set(value) {
        Object.defineProperty(global, name, { value, writable: true, enumerable, configurable: true });
      },
    });
  };

  const globals = {
    'web/event': ['AbortController', 'AbortSignal', 'CustomEvent', 'Event', 'EventTarget'],
    'web/encoding': ['TextDecoder', 'TextEncoder'],
    'web/url': ['URL', 'URLSearchParams'],
    'web/blob': ['Blob', 'File'],
    'web/form_data': ['FormData'],
    'web/streams': [
      'ByteLengthQueuingStrategy', 'CountQueuingStrategy', 'ReadableByteStreamController', 'ReadableStream',
      'ReadableStreamBYOBReader', 'ReadableStreamBYOBRequest', 'ReadableStreamDefaultController',
      'ReadableStreamDefaultReader', 'TransformStream', 'TransformStreamDefaultController', 'WritableStream',
      'WritableStreamDefaultController', 'WritableStreamDefaultWriter',
    ],
    'web/transform_streams': ['CompressionStream', 'DecompressionStream', 'TextDecoderStream', 'TextEncoderStream'],
    'web/crypto': ['Crypto', 'CryptoKey', 'SubtleCrypto'],
    'node/buffer': ['Buffer'],
  };
  for (const id in globals) for (const name of globals[id]) lazy(name, id);
  lazy('crypto', 'web/crypto', true);
  lazy('structuredClone', 'web/structured_clone', true);
  lazy('process', 'web/process');

  // The engine already has performance, but make it look like an ordinary object.
  Object.defineProperty(performance, Symbol.toStringTag, { value: 'Performance', configurable: true });

  let registry = global[registryName];
  if (registry === undefined) {
    registry = {};
    Object.defineProperty(global, registryName, { value: registry, writable: true, configurable: true });
  }
  const names = [
    'assert', 'buffer', 'events', 'path', 'punycode', 'querystring', 'stream', 'string_decoder', 'timers', 'url', 'util',
  ];
  for (const name of names) {
    registry[name] = registry['node:' + name] = module => {
      module.exports = internal(name);
    };
  }
};
