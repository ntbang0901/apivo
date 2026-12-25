// Phần của Intl mà script hay dùng khi đổi số và ngày ra chữ. Bản có sẵn của QuickJS lặng lẽ bỏ qua cả ngôn ngữ
// lẫn tùy chọn, nên script vẫn chạy mà ra kết quả khác Postman.
const LOCALES = {
  'en-US': { group: ',', decimal: '.', date: ['month', 'day', 'year'], mark: '/', is12Hour: true, percent: '%', dollar: '$' },
  'en-CA': { group: ',', decimal: '.', date: ['year', 'month', 'day'], mark: '-', is12Hour: true, noon: ['a.m.', 'p.m.'], percent: '%', isPadded: true },
  'en-GB': { group: ',', decimal: '.', date: ['day', 'month', 'year'], mark: '/', noon: ['am', 'pm'], percent: '%', isPadded: true },
  'vi-VN': { group: '.', decimal: ',', date: ['day', 'month', 'year'], mark: '/', noon: ['SA', 'CH'], percent: '%', isSymbolLast: true, isTimeFirst: true },
  'de-DE': { group: '.', decimal: ',', date: ['day', 'month', 'year'], mark: '.', percent: '\u00a0%', dollar: '$', isSymbolLast: true },
  'sv-SE': { group: '\u00a0', decimal: ',', date: ['year', 'month', 'day'], mark: '-', percent: '\u00a0%', isPadded: true, isSymbolLast: true, join: ' ', minus: '\u2212' },
};
const DEFAULT = 'en-US';
const SAME_AS = { en: 'en-US', vi: 'vi-VN', de: 'de-DE', sv: 'sv-SE' };

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const WEEKDAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const DATE_FIELDS = ['year', 'month', 'day'];
const TIME_FIELDS = ['hour', 'minute', 'second'];
const DATE_OPTIONS = new Set(['weekday', ...DATE_FIELDS, ...TIME_FIELDS, 'hour12', 'timeZone']);

const SYMBOLS = { EUR: '€', GBP: '£', VND: '₫' };
const NUMBER_OPTIONS = new Set(['style', 'currency', 'useGrouping', 'minimumIntegerDigits', 'minimumFractionDigits', 'maximumFractionDigits']);

const pad = (value) => String(value).padStart(2, '0');

function createLocale({ zoneOffset, warn }) {
  const warned = new Set();
  // Vẫn trả về kết quả theo kiểu Mỹ, nhưng phải nói ra vì nó khác Postman.
  const unsupported = (what) => {
    if (!warned.has(what)) warn(`${what} chưa được hỗ trợ khi đổi số và ngày ra chữ, kết quả có thể khác Postman`);
    warned.add(what);
  };

  function find(locales, options, known) {
    for (const [key, value] of Object.entries(options)) {
      if (value !== undefined && !known.has(key)) unsupported(`Tùy chọn "${key}"`);
    }
    const [asked = DEFAULT] = [locales].flat();
    const name = SAME_AS[asked] ?? asked;
    if (Object.hasOwn(LOCALES, name)) return LOCALES[name];
    unsupported(`Ngôn ngữ "${asked}"`);
    return LOCALES[DEFAULT];
  }

  function formatNumber(value, locales, options = {}) {
    const locale = find(locales, options, NUMBER_OPTIONS);
    const { style = 'decimal' } = options;
    const currency = String(options.currency).toUpperCase();
    if (style === 'currency' && currency !== 'USD' && !SYMBOLS[currency]) unsupported(`Loại tiền "${options.currency}"`);
    const text = digits(value, locale, options, style === 'currency' ? (currency === 'VND' ? [0, 0] : [2, 2]) : [0, style === 'percent' ? 0 : 3]);
    const sign = value < 0 || Object.is(value, -0) ? (locale.minus ?? '-') : '';
    if (style === 'percent') return sign + text + locale.percent;
    if (style !== 'currency') return sign + text;
    const symbol = currency === 'USD' ? (locale.dollar ?? 'US$') : (SYMBOLS[currency] ?? currency);
    return locale.isSymbolLast ? `${sign}${text}\u00a0${symbol}` : sign + symbol + text;
  }

  function formatDate(date, locales, options = {}, defaults) {
    const locale = find(locales, options, DATE_OPTIONS);
    const time = date.getTime();
    if (Number.isNaN(time)) return 'Invalid Date';
    const { timeZone } = options;
    const offset = timeZone === undefined ? -60 * date.getTimezoneOffset() : zoneOffset(String(timeZone), time);
    if (offset === undefined) throw new RangeError(`Invalid time zone specified: ${timeZone}`);
    const fields = { ...options };
    if (!defaults.some((group) => [...group, ...(group === DATE_FIELDS ? ['weekday'] : [])].some((key) => options[key]))) {
      for (const key of defaults.flat()) fields[key] = 'numeric';
    }
    // Giờ địa phương được đọc bằng các hàm UTC, nên múi giờ nào cũng tính như nhau.
    const local = new Date(time + offset * 1000);
    if (locale !== LOCALES[DEFAULT] && (fields.weekday || !['numeric', '2-digit', undefined].includes(fields.month))) {
      unsupported('Tên thứ và tên tháng ngoài tiếng Anh kiểu Mỹ');
    }
    const parts = [dateText(local, fields, locale), timeText(local, fields, locale)].filter(Boolean);
    if (locale.isTimeFirst) return parts.reverse().join(' ');
    if (fields.month === 'long') return parts.join(' at ');
    const isWeekdayOnly = !DATE_FIELDS.some((key) => fields[key]);
    return parts.join(isWeekdayOnly ? ' ' : (locale.join ?? ', '));
  }

  return {
    formatNumber,
    formatDate: (date, locales, options) => formatDate(date, locales, options, [DATE_FIELDS, TIME_FIELDS]),
    formatDay: (date, locales, options) => formatDate(date, locales, options, [DATE_FIELDS]),
    formatTime: (date, locales, options) => formatDate(date, locales, options, [TIME_FIELDS]),
  };
}

function digits(value, locale, options, [usualLeast, usualMost]) {
  if (Number.isNaN(value)) return 'NaN';
  if (typeof value === 'number' && !Number.isFinite(value)) return '∞';
  const { minimumFractionDigits, maximumFractionDigits, minimumIntegerDigits = 1, useGrouping = true } = options;
  const least = minimumFractionDigits ?? Math.min(usualLeast, maximumFractionDigits ?? usualLeast);
  const most = maximumFractionDigits ?? Math.max(usualMost, least);
  if (!(least >= 0 && least <= most && most <= 100)) throw new RangeError('maximumFractionDigits value is out of range.');
  let [whole, part] = rounded(value, options.style === 'percent' ? 2 : 0, most);
  whole = whole.padStart(minimumIntegerDigits, '0');
  if (useGrouping) whole = whole.replace(/\B(?=(\d{3})+$)/g, locale.group);
  part = part.replace(/0+$/, '').padEnd(least, '0');
  return part ? whole + locale.decimal + part : whole;
}

// Làm tròn trên cách viết thập phân ngắn nhất, vì 1.005 trong máy thật ra nhỏ hơn 1.005 một chút.
// `shift` là số chữ số dời dấu phẩy sang phải, dùng cho phần trăm.
function rounded(value, shift, most) {
  const [mantissa, exponent = '0'] = String(value).replace(/^-/, '').split('e');
  const [whole, part = ''] = mantissa.split('.');
  const point = whole.length + Number(exponent) + shift;
  const all = (whole + part).padStart(whole.length + part.length + Math.max(0, -point), '0');
  const at = Math.max(0, point);
  const kept = all.slice(0, at + most).padEnd(at + most, '0');
  const isUp = (all[at + most] ?? '0') >= '5';
  const sum = String(BigInt(kept || '0') + (isUp ? 1n : 0n)).padStart(most + 1, '0');
  return [sum.slice(0, sum.length - most), sum.slice(sum.length - most)];
}

function dateText(local, { weekday, year, month, day }, locale) {
  const isWord = month === 'long' || month === 'short';
  const index = local.getUTCMonth();
  const name = weekday && WEEKDAYS[local.getUTCDay()].slice(0, weekday === 'long' ? undefined : 3);
  const show = (style, value) => (style === '2-digit' || (locale.isPadded && year === 'numeric') ? pad(value) : String(value));
  const values = {
    year: year && (year === '2-digit' ? pad(local.getUTCFullYear() % 100) : String(local.getUTCFullYear())),
    month: month && show(month, index + 1),
    day: day && (isWord && day !== '2-digit' ? String(local.getUTCDate()) : show(day, local.getUTCDate())),
  };
  let text = locale.date.map((key) => values[key]).filter(Boolean).join(locale.mark);
  if (isWord) {
    const word = MONTHS[index].slice(0, month === 'long' ? undefined : 3);
    text = [[word, values.day].filter(Boolean).join(' '), values.year].filter(Boolean).join(day ? ', ' : ' ');
  }
  return [name, text].filter(Boolean).join(', ');
}

function timeText(local, { hour, minute, second, hour12 }, locale) {
  const hours = local.getUTCHours();
  const is12Hour = hour12 ?? locale.is12Hour;
  const shown = is12Hour ? hours % 12 || 12 : hours;
  const parts = [
    hour && (hour === '2-digit' || !is12Hour ? pad(shown) : String(shown)),
    minute && (hour || second ? pad(local.getUTCMinutes()) : String(local.getUTCMinutes())),
    second && (minute ? pad(local.getUTCSeconds()) : String(local.getUTCSeconds())),
  ];
  const text = parts.filter(Boolean).join(':');
  return hour && is12Hour ? `${text} ${(locale.noon ?? ['AM', 'PM'])[hours < 12 ? 0 : 1]}` : text;
}

module.exports = { createLocale };
