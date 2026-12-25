const { URL, URLSearchParams } = require('web/url');
const vendor = require('vendor/url');

const format = (value, options = {}) => {
  if (!(value instanceof URL)) return vendor.format(value);
  const url = new URL(value);
  if (options.auth === false) url.username = url.password = '';
  if (options.fragment === false) url.hash = '';
  if (options.search === false) url.search = '';
  return url.href;
};

module.exports = { ...vendor, format, URL, URLSearchParams };
