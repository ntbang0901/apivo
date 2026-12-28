const { TextDecoder, TextEncoder } = require('web/encoding');
const vendor = require('vendor/util');

const { inspect } = vendor;
const json = value => {
  try {
    return JSON.stringify(value);
  } catch (e) {
    if (/circular/.test(e.message)) return '[Circular]';
    throw e;
  }
};
const number = convert => value => {
  if (typeof value === 'bigint') return value + 'n';
  return typeof value === 'symbol' ? 'NaN' : String(convert(value));
};
const directives = {
  s: value => {
    if (typeof value === 'bigint') return value + 'n';
    if (typeof value === 'object' && value !== null && !Object.hasOwn(value, 'toString') && !(value instanceof Error)) {
      return inspect(value, { depth: 0 });
    }
    return String(value);
  },
  d: number(Number),
  i: number(v => parseInt(v, 10)),
  f: number(parseFloat),
  j: json,
  o: value => inspect(value, { showHidden: true, depth: 4 }),
  O: value => inspect(value),
  c: () => '',
};

// The util package's version only knows %s, %d and %j. It leaves %i and %O as they are, shifting
// every argument after.
function format(first, ...rest) {
  if (!arguments.length) return '';
  if (typeof first !== 'string') return [first, ...rest].map(v => (typeof v === 'string' ? v : inspect(v))).join(' ');
  let used = 0;
  let text = first;
  if (rest.length) {
    text = first.replace(/%([sdifjoOc%])/g, (all, kind) => {
      if (kind === '%') return '%';
      return used < rest.length ? directives[kind](rest[used++]) : all;
    });
  }
  return [text, ...rest.slice(used).map(v => (typeof v === 'string' ? v : inspect(v)))].join(' ');
}

module.exports = { ...vendor, format, TextDecoder, TextEncoder };
