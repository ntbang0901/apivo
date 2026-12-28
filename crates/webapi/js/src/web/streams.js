const { define } = require('web/idl');

const { fields, ...streams } = require('vendor/web_streams');

// The library keeps state in ordinary fields like _state. Left alone, JSON.stringify(stream) fails
// on a cycle and console.log prints internals. This setter makes each field non-enumerable at its
// first assignment.
const hidden = Object.fromEntries(fields.map(field => [field, {
  configurable: true,
  set(value) {
    Object.defineProperty(this, field, { value, writable: true, configurable: true });
  },
}]));

for (const C of Object.values(streams)) {
  Object.defineProperties(C.prototype, hidden);
  define(C);
}
module.exports = streams;
