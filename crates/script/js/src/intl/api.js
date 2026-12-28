// The `Intl` object, the parts scripts use. What is not done throws a clear error, because returning a guess
// would differ silently.
const { LOCALES, findLocale } = require('#intl/locales');
const { createNumberFormat } = require('#intl/numbers');
const { createDateFormat } = require('#intl/dates');
const { createCollator } = require('#intl/collate');

const MISSING = ['DisplayNames', 'DurationFormat', 'ListFormat', 'Locale', 'RelativeTimeFormat', 'Segmenter'];

function gap(what) {
  throw new RangeError(`not supported by s1post in Intl yet: ${what}`);
}

function createIntl(zones) {
  const made = new WeakMap();
  const own = (value, name, method) => {
    const found = made.get(value);
    if (!found) throw new TypeError(`Method Intl.${name}.prototype.${method} called on incompatible receiver ${String(value)}`);
    return found;
  };

  // `create` returns the working part; each function in `methods` receives it followed by the arguments.
  function define(name, create, methods, getters = {}) {
    const Class = {
      [name]: function (locales, options) {
        const self = new.target ? this : Object.create(Class.prototype);
        made.set(self, create(locales, options === undefined ? {} : Object(options)));
        return self;
      },
    }[name];
    const put = (target, key, value) => Object.defineProperty(target, key, { value, writable: true, configurable: true });
    for (const [key, run] of Object.entries(methods)) {
      put(Class.prototype, key, { [key](...values) { return run(own(this, name, key), ...values); } }[key]);
    }
    // `format` and `compare` are getters, so they can go straight into `map` or `sort` without `bind`.
    for (const [key, run] of Object.entries(getters)) {
      const bound = new WeakMap();
      const get = function () {
        const found = own(this, name, key);
        if (!bound.has(found)) bound.set(found, (...values) => run(found, ...values));
        return bound.get(found);
      };
      Object.defineProperty(Class.prototype, key, { get, configurable: true });
    }
    put(Class.prototype, 'resolvedOptions', function resolvedOptions() {
      return own(this, name, 'resolvedOptions').resolved();
    });
    put(Class, 'supportedLocalesOf', supportedLocalesOf);
    Object.defineProperty(Class.prototype, Symbol.toStringTag, { value: `Intl.${name}`, configurable: true });
    return Class;
  }

  const time = (date) => {
    const value = date === undefined ? Date.now() : Number(date);
    if (!Number.isFinite(value) || Math.abs(value) > 8.64e15) throw new RangeError('Invalid time value');
    return Math.trunc(value);
  };

  const classes = {
    NumberFormat: define(
      'NumberFormat',
      (locales, options) => createNumberFormat(locales, options, gap),
      { formatToParts: (own, value) => own.parts(value) },
      { format: (own, value) => own.format(value) },
    ),
    DateTimeFormat: define(
      'DateTimeFormat',
      (locales, options) => createDateFormat(locales, options, 'any', zones, gap),
      { formatToParts: (own, date) => own.parts(time(date)) },
      { format: (own, date) => own.format(time(date)) },
    ),
    Collator: define('Collator', (locales, options) => createCollator(locales, options, gap), {}, { compare: (own, left, right) => own.compare(left, right) }),
    PluralRules: define('PluralRules', createPlural, { select: (own, value) => own.select(value) }),
  };
  for (const name of MISSING) {
    classes[name] = { [name]: function () { return gap(`Intl.${name}`); } }[name];
  }
  const Intl = {};
  for (const [key, value] of Object.entries({ ...classes, getCanonicalLocales })) {
    Object.defineProperty(Intl, key, { value, writable: true, configurable: true });
  }
  Object.defineProperty(Intl, Symbol.toStringTag, { value: 'Intl', configurable: true });
  return Intl;
}

function supportedLocalesOf(locales) {
  return getCanonicalLocales(locales).filter((name) => Object.keys(LOCALES).some((known) => known === name || known.slice(0, 2) === name));
}

function getCanonicalLocales(locales) {
  const names = locales === undefined ? [] : [locales].flat();
  return [...new Set(names.map(canonical))];
}

function canonical(asked) {
  const name = String(asked);
  // Only to throw on a misspelt name; an unsupported locale is still a correct name.
  findLocale(name, () => {});
  return name.replace(/^[a-z]+/i, (part) => part.toLowerCase()).replace(/-[a-z]{2}(?=-|$)/i, (part) => part.toUpperCase());
}

function createPlural(locales, { type = 'cardinal', ...options }) {
  const { name } = findLocale(locales, gap);
  if (type !== 'cardinal' && type !== 'ordinal') throw new RangeError(`Value ${type} out of range for Intl.PluralRules options property type`);
  const isVietnamese = name.startsWith('vi');
  if (!isVietnamese && !name.startsWith('en')) gap(`plural rules for the locale "${name}"`);
  const numbers = createNumberFormat('en-US', { ...options, style: 'decimal', useGrouping: false, signDisplay: 'never' }, gap);
  const cardinal = (text) => (!isVietnamese && text === '1' ? 'one' : 'other');
  const ordinal = (text) => {
    if (isVietnamese) return text === '1' ? 'one' : 'other';
    if (!/^\d+$/.test(text) || /1[123]$/.test(text)) return 'other';
    return { 1: 'one', 2: 'two', 3: 'few' }[text.at(-1)] ?? 'other';
  };
  const pluralCategories = type === 'cardinal' ? (isVietnamese ? ['other'] : ['one', 'other']) : isVietnamese ? ['one', 'other'] : ['few', 'one', 'two', 'other'];
  return {
    select: (value) => (type === 'cardinal' ? cardinal : ordinal)(numbers.format(Number(value))),
    resolved: () => {
      const { minimumIntegerDigits, minimumFractionDigits, maximumFractionDigits } = numbers.resolved();
      return { locale: name, type, minimumIntegerDigits, minimumFractionDigits, maximumFractionDigits, pluralCategories };
    },
  };
}

module.exports = { createIntl };
