// The methods SugarJS adds to arrays, strings, numbers and dates. They are available to every script although very few
// use them, so only the names are here; the library is loaded the first time a script touches one.
const { defineProperty, deleteProperty, getOwnPropertyDescriptor, ownKeys } = Reflect;

let installed = false;

function install(modules) {
  if (installed) return;
  installed = true;
  const placed = [];

  function load() {
    for (const [target, name, get] of placed.splice(0)) {
      if (getOwnPropertyDescriptor(target, name)?.get === get) deleteProperty(target, name);
    }
    // Sugar overwrites built-ins such as map and trim, and functions the script wrote. Keep those.
    const kept = targets.map((target) => [target, ownKeys(target).map((key) => [key, getOwnPropertyDescriptor(target, key)])]);
    modules.loadVendor('sugar');
    for (const [target, properties] of kept) {
      for (const [key, descriptor] of properties) defineProperty(target, key, descriptor);
    }
  }

  const targets = [];
  for (const [className, lists] of Object.entries(modules.loadVendor('sugar-names'))) {
    const owner = globalThis[className];
    [owner, owner.prototype].forEach((target, at) => {
      targets.push(target);
      for (const name of lists[at]) {
        if (Object.hasOwn(target, name)) continue;
        const get = function () {
          load();
          return this[name];
        };
        const set = function (value) {
          if (this === undefined || this === null || (typeof this !== 'object' && typeof this !== 'function')) return;
          const own = { value, writable: true, configurable: true, enumerable: this !== target };
          if (!defineProperty(this, name, own)) throw new TypeError(`cannot assign "${name}" to a frozen object`);
        };
        defineProperty(target, name, { get, set, configurable: true });
        placed.push([target, name, get]);
      }
    });
  }
}

module.exports = { install };
