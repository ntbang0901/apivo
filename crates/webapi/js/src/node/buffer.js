const vendor = require('vendor/buffer');

// The npm package's version fails on a plain Uint8Array, while digest() and many other functions
// return exactly that.
vendor.Buffer.prototype.equals = function equals(other) {
  return this === other || vendor.Buffer.compare(this, other) === 0;
};

// QuickJS string length limit.
const MAX_STRING_LENGTH = 2 ** 30 - 1;

module.exports = {
  ...vendor,
  kStringMaxLength: MAX_STRING_LENGTH,
  constants: { MAX_LENGTH: vendor.kMaxLength, MAX_STRING_LENGTH },
  atob,
  btoa,
  // Most scripts only need Buffer, so Blob is not loaded until someone asks.
  get Blob() { return require('web/blob').Blob; },
  get File() { return require('web/blob').File; },
};
