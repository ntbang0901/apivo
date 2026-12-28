// Loads the files in js/src by `#name`, each once, then enters the entry point.
// `kept` is passed in by build.rs: the framework's own copies of the built-in globals.
module.exports = function boot(native, registryName) {
  const cache = new Map();
  // A script may replace even the functions inside `JSON`, so a separate copy is needed.
  kept.JSON = { parse: JSON.parse, stringify: JSON.stringify };
  const load = (name) => {
    const known = cache.get(name);
    if (known) return known.exports;
    const module = { exports: {} };
    // Written into the cache before running: some files require each other.
    cache.set(name, module);
    native.load(name)(module, module.exports, load, kept);
    return module.exports;
  };
  return load('#main')(native, registryName);
};
