// How each locale writes numbers and dates, from CLDR data. Date patterns use CLDR symbols: MM is two digits and text
// in single quotes is printed as is. A locale without `names` can only write dates with numbers.
const NBSP = '\u00a0';

const list = (text) => text.split(' ');
const MONTHS = list('January February March April May June July August September October November December');
const SHORT_MONTHS = list('Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec');
const ENGLISH = {
  month: { long: MONTHS, short: SHORT_MONTHS, narrow: MONTHS.map((name) => name[0]) },
  weekday: {
    long: list('Sunday Monday Tuesday Wednesday Thursday Friday Saturday'),
    short: list('Sun Mon Tue Wed Thu Fri Sat'),
    narrow: list('S M T W T F S'),
  },
};
const BRITISH = { ...ENGLISH, month: { ...ENGLISH.month, short: SHORT_MONTHS.with(8, 'Sept') } };
const numbered = (prefix) => MONTHS.map((_, at) => `${prefix}${at + 1}`);
const VIETNAMESE = {
  month: { long: numbered('tháng '), short: numbered('thg '), narrow: numbered('') },
  // A month standing alone, without day or year.
  aloneMonth: { long: numbered('Tháng '), short: numbered('Tháng '), narrow: numbered('') },
  weekday: {
    long: ['Chủ Nhật', 'Thứ Hai', 'Thứ Ba', 'Thứ Tư', 'Thứ Năm', 'Thứ Sáu', 'Thứ Bảy'],
    short: ['CN', 'Thứ 2', 'Thứ 3', 'Thứ 4', 'Thứ 5', 'Thứ 6', 'Thứ 7'],
    narrow: list('CN T2 T3 T4 T5 T6 T7'),
  },
};

const SYMBOLS = {
  AUD: 'A$', BRL: 'R$', CAD: 'CA$', CNY: 'CN¥', EUR: '€', GBP: '£', HKD: 'HK$', ILS: '₪', INR: '₹', JPY: 'JP¥', KRW: '₩',
  MXN: 'MX$', NZD: 'NZ$', PHP: '₱', TWD: 'NT$', USD: '$', VND: '₫', XAF: 'FCFA', XCD: 'EC$', XOF: 'F\u202fCFA', XPF: 'CFPF',
};
const US_ZONES = /^(America|US|Canada)\/|^Pacific\/Honolulu$/;

const LOCALES = {
  'en-US': {
    names: ENGLISH,
    zones: [US_ZONES, /^([ECMPA]|AK)[SD]T$|^HST$/],
    is12Hour: true,
    dates: { yMd: 'M/d/y', yM: 'M/y', Md: 'M/d', yMMMd: 'MMM d, y', MMMd: 'MMM d', yMMM: 'MMM y', Ed: 'd E', short: 'M/d/yy' },
    joins: { usual: ', ', long: ' at ', weekday: ' ', weekdayHour: ' ' },
    symbols: { ...SYMBOLS, JPY: '¥' },
  },
  'en-GB': {
    names: BRITISH,
    zones: [/^Europe\//, /^(BST|W?EE?S?T|CES?T)$/],
    noon: ['am', 'pm'],
    dates: {
      yMd: 'dd/MM/y', yM: 'MM/y', Md: 'dd/MM', MMdd: 'dd/MM', yMMMd: 'd MMM y', MMMd: 'd MMM', yMMM: 'MMM y', Ed: 'E d',
      EMd: 'E dd/MM', EMMMd: 'E d MMM', short: 'dd/MM/y',
    },
    joins: { usual: ', ', long: ' at ', weekday: ' ', weekdayHour: ', ' },
    symbols: { ...SYMBOLS, USD: 'US$' },
  },
  'en-CA': {
    names: ENGLISH,
    zones: [US_ZONES, /^([ECMPAN]|AK)[SD]T$|^HST$/],
    is12Hour: true,
    noon: ['a.m.', 'p.m.'],
    dates: { yMd: 'y-MM-dd', yM: 'y-MM', Md: 'MM-dd', MMdd: 'MM-dd', yMMMd: 'MMM d, y', MMMd: 'MMM d', yMMM: 'MMM y', Ed: 'E d', short: 'y-MM-dd' },
    joins: { usual: ', ', long: ' at ', weekday: ' ', weekdayHour: ' ' },
    symbols: { ...SYMBOLS, CAD: '$', USD: 'US$' },
  },
  'en-IN': {
    names: BRITISH,
    zones: [/^Asia\/(Kolkata|Calcutta)$/, /^IST$/],
    is12Hour: true,
    noon: ['am', 'pm'],
    dates: {
      yMd: 'd/M/y', yM: 'MM/y', Md: 'dd/MM', MMdd: 'dd/MM', yMMMd: 'd MMM y', MMMd: 'd MMM', yMMM: 'MMM y', Ed: 'E d',
      EyMMMd: 'E, d MMM, y', short: 'dd/MM/yy',
    },
    joins: { usual: ', ', long: ' at ', weekday: ', ', weekdayHour: ' ' },
    group: ',',
    // After the last three digits, groups are of two.
    grouping: /\B(?=(\d{2})*\d{3}$)/g,
    symbols: SYMBOLS,
  },
  'vi-VN': {
    names: VIETNAMESE,
    zones: [US_ZONES, /^([ECMPA]|AK)[SD]T$/],
    zoneNames: { UTC: 'Giờ Phối hợp Quốc tế', 'Indochina Time': 'Giờ Đông Dương' },
    noon: ['SA', 'CH'],
    dates: {
      yMd: 'd/M/y', yM: 'M/y', yMM: "'tháng' MM, y", Md: 'd/M', MMdd: 'dd-MM', yMMMd: 'd MMM, y', MMMd: 'd MMM', yMMM: 'MMM y',
      yMMMM: "MMMM 'năm' y", Ed: "E, 'ngày' d", short: 'd/M/yy',
    },
    hour: "HH 'giờ'",
    isHourShort: true,
    isTimeFirst: true,
    joins: { usual: ' ', long: ' ', weekday: ' ', weekdayHour: ' ' },
    beforeTime: 'lúc ',
    group: '.',
    decimal: ',',
    isSymbolLast: true,
    symbols: { ...SYMBOLS, AUD: 'AU$', JPY: '¥', PHP: undefined, THB: '฿', USD: 'US$' },
  },
  'de-DE': {
    dates: { yMd: 'd.M.y', yM: 'M/y', Md: 'd.M.', MMd: 'dd.MM.', short: 'dd.MM.yy', medium: 'dd.MM.y' },
    hour: "HH 'Uhr'",
    joins: { usual: ', ' },
    group: '.',
    decimal: ',',
    percent: `${NBSP}%`,
    isSymbolLast: true,
    symbols: { ...SYMBOLS, AUD: 'AU$', JPY: '¥', PHP: undefined, THB: '฿' },
  },
  'fr-FR': {
    dates: { yMd: 'dd/MM/y', yM: 'MM/y', Md: 'dd/MM', short: 'dd/MM/y' },
    hour: "HH 'h'",
    gmt: 'UTC',
    zoneMinus: '\u2212',
    joins: { usual: ' ' },
    group: '\u202f',
    decimal: ',',
    percent: `${NBSP}%`,
    isSymbolLast: true,
    symbols: {
      AUD: '$AU', BRL: 'R$', CAD: '$CA', EUR: '€', GBP: '£GB', ILS: '₪', INR: '₹', KRW: '₩', MXN: '$MX', NZD: '$NZ', SGD: '$SG',
      USD: '$US', VND: '₫', XAF: 'FCFA', XOF: 'F\u202fCFA', XPF: 'FCFP',
    },
  },
  'it-IT': {
    dates: { yMd: 'dd/MM/y', yM: 'MM/y', Md: 'dd/MM', short: 'dd/MM/yy' },
    hour: 'H',
    joins: { usual: ', ' },
    group: '.',
    decimal: ',',
    // A number with exactly four digits is not grouped.
    minGroup: 2,
    isSymbolLast: true,
    symbols: { AUD: 'A$', CAD: 'CA$', CNY: 'CN¥', EUR: '€', GBP: '£', ILS: '₪', NZD: 'NZ$', PHP: '₱', THB: '฿', XAF: 'FCFA', XOF: 'F\u202fCFA' },
  },
  'ja-JP': {
    dates: { yMd: 'y/M/d', yM: 'y/M', Md: 'M/d', y: "y'年'", M: "M'月'", d: "d'日'", short: 'y/MM/dd', medium: 'y/MM/dd' },
    hour: "H'時'",
    isHourShort: true,
    noon: ['午前', '午後'],
    isNoonFirst: true,
    joins: { usual: ' ' },
    symbols: { ...SYMBOLS, CNY: '元', JPY: '￥', PHP: undefined },
  },
  'sv-SE': {
    dates: { yMd: 'y-MM-dd', yM: 'y-MM', Md: 'd/M', MMd: 'd/M', MMdd: 'dd/MM', short: 'y-MM-dd' },
    noon: ['fm', 'em'],
    joins: { usual: ' ' },
    group: NBSP,
    decimal: ',',
    percent: `${NBSP}%`,
    minus: '\u2212',
    zoneMinus: '\u2212',
    isSymbolLast: true,
    symbols: { BRL: 'BR$', CAD: 'CA$', DKK: 'Dkr', EUR: '€', ILS: '₪', MXN: 'MX$', NOK: 'Nkr', SEK: 'kr', USD: 'US$', XAF: 'FCFA', XOF: 'F\u202fCFA' },
  },
};
const DEFAULT = 'en-US';
const REGIONS = Object.fromEntries(Object.keys(LOCALES).toReversed().map((name) => [name.slice(0, 2), name]));

// `gap` receives what is unsupported: the caller decides whether to throw or only warn.
function findLocale(locales, gap) {
  const [asked = DEFAULT] = [locales].flat();
  if (typeof asked !== 'string' && typeof asked !== 'object') throw new TypeError('Incorrect locale information provided');
  const parts = /^([a-z]{2,3}|[a-z]{5,8})(-[a-z]{4})?(-[a-z]{2}|-\d{3})?(-.+)?$/i.exec(String(asked));
  if (!parts) throw new RangeError(`Incorrect locale information provided`);
  const [, language, , region = '', rest] = parts;
  const name = language.toLowerCase() + region.toUpperCase();
  const known = REGIONS[name] ?? name;
  if (rest === undefined && Object.hasOwn(LOCALES, known)) return { name, data: LOCALES[known] };
  gap(`the locale "${asked}"`);
  return { name: DEFAULT, data: LOCALES[DEFAULT] };
}

module.exports = { LOCALES, DEFAULT, NBSP, findLocale };
