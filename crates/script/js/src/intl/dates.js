const { findLocale } = require('#intl/locales');
const { checkOptions, ANY } = require('#intl/numbers');
const { NAMES, cycleOf, join, datePattern, timePattern } = require('#intl/patterns');

const DATE = ['year', 'month', 'day'];
const TIME = ['hour', 'minute', 'second'];
const WIDTHS = ['numeric', '2-digit'];
const STYLES = ['full', 'long', 'medium', 'short'];
const OPTIONS = {
  weekday: [NAMES, []],
  era: [[], NAMES],
  year: [WIDTHS, []],
  month: [[...WIDTHS, ...NAMES], []],
  day: [WIDTHS, []],
  dayPeriod: [[], NAMES],
  hour: [WIDTHS, []],
  minute: [WIDTHS, []],
  second: [WIDTHS, []],
  fractionalSecondDigits: [[1, 2, 3], []],
  timeZoneName: [['short', 'long', 'shortOffset', 'longOffset'], ['shortGeneric', 'longGeneric']],
  dateStyle: [STYLES, []],
  timeStyle: [STYLES, []],
  hourCycle: [['h11', 'h12', 'h23', 'h24'], []],
  calendar: [['gregory'], ANY],
  numberingSystem: [['latn'], ANY],
};
// Asking for none of the parts in `asked` gives the parts in `usual`. Each toLocale… function cares about one group.
const NEEDS = {
  any: { asked: ['weekday', ...DATE, ...TIME, 'fractionalSecondDigits'], usual: DATE },
  all: { asked: ['weekday', ...DATE, ...TIME, 'fractionalSecondDigits'], usual: [...DATE, ...TIME] },
  date: { asked: ['weekday', ...DATE], usual: DATE },
  time: { asked: [...TIME, 'fractionalSecondDigits'], usual: TIME },
};
const DATE_STYLES = {
  full: { weekday: 'long', year: 'numeric', month: 'long', day: 'numeric' },
  long: { year: 'numeric', month: 'long', day: 'numeric' },
  medium: { year: 'numeric', month: 'short', day: 'numeric' },
  short: {},
};
const TIME_STYLES = {
  full: { minute: 'numeric', second: 'numeric', timeZoneName: 'long' },
  long: { minute: 'numeric', second: 'numeric', timeZoneName: 'short' },
  medium: { minute: 'numeric', second: 'numeric' },
  short: { minute: 'numeric' },
};
// Old names V8 still uses as the main name.
const ZONE_ALIASES = {
  'Asia/Ho_Chi_Minh': 'Asia/Saigon', 'Asia/Kolkata': 'Asia/Calcutta', 'Asia/Kathmandu': 'Asia/Katmandu', 'Asia/Yangon': 'Asia/Rangoon',
  'Europe/Kyiv': 'Europe/Kiev', 'Etc/UTC': 'UTC', 'Etc/GMT': 'UTC', GMT: 'UTC', 'Etc/UCT': 'UTC', UCT: 'UTC', Zulu: 'UTC',
};
const FIELDS = { y: 'year', M: 'month', L: 'month', d: 'day', E: 'weekday', H: 'hour', h: 'hour', K: 'hour', k: 'hour', m: 'minute', s: 'second', S: 'fractionalSecond', a: 'dayPeriod', z: 'timeZoneName' };

const pad = (value, size = 2) => String(value).padStart(size, '0');

// `zones` is the part that knows time zones: `offset(zone, ms)`, `names(zone, ms)` and `local()`.
function createDateFormat(locales, asked = {}, need, zones, gap) {
  const options = { ...asked };
  const { name, data } = findLocale(locales, gap);
  checkOptions(options, OPTIONS, 'DateTimeFormat', gap);
  const timeZone = zoneOf(options.timeZone, zones);
  const pattern = options.dateStyle || options.timeStyle ? styled(options, need, data, gap) : fielded(options, need, data, gap);
  const plan = { data, timeZone, zones, gap, timeZoneName: pattern.timeZoneName };
  const pieces = pattern.text.match(/'[^']*'|([a-zA-Z])\1*|[^a-zA-Z']+/g) ?? [];
  const parts = (time) => dateParts(time, pieces, plan);
  return {
    parts,
    format: (time) => parts(time).map((part) => part.value).join(''),
    resolved: () => ({ locale: name, calendar: 'gregory', numberingSystem: 'latn', timeZone, ...pattern.fields }),
  };
}

function zoneOf(asked, zones) {
  if (asked === undefined) {
    const local = zones.local();
    return ZONE_ALIASES[local] ?? local;
  }
  const text = String(asked);
  const shift = /^([+-])([01]\d|2[0-3])(?::?([0-5]\d))?$/.exec(text);
  if (shift) return `${shift[1]}${shift[2]}:${shift[3] ?? '00'}`;
  if (zones.offset(text, 0) === undefined) throw new RangeError(`Invalid time zone specified: ${text}`);
  return ZONE_ALIASES[text] ?? text;
}

function styled(options, need, data, gap) {
  const { dateStyle, timeStyle } = options;
  const extra = ['weekday', ...DATE, ...TIME, 'fractionalSecondDigits', 'timeZoneName'].find((key) => options[key] !== undefined);
  if (extra) throw new TypeError(`Can't set option ${extra} when ${dateStyle ? 'dateStyle' : 'timeStyle'} is used`);
  if ((need === 'date' && timeStyle) || (need === 'time' && dateStyle)) throw new TypeError(`Invalid option : ${need === 'date' ? 'timeStyle' : 'dateStyle'}`);
  const hour = data.is12Hour || (data.isHourShort && !data.hour.startsWith('HH')) ? 'numeric' : '2-digit';
  const time = timeStyle && { ...TIME_STYLES[timeStyle], hour, hour12: options.hour12, hourCycle: options.hourCycle };
  const date = dateStyle && (data.dates[dateStyle] ?? datePattern(DATE_STYLES[dateStyle], data, gap));
  const text = join(date, time && timePattern(time, data), dateStyle === 'full' || dateStyle === 'long' ? 'long' : 'usual', data);
  return { text, timeZoneName: time?.timeZoneName, fields: { ...(time && hourFields(time, data)), ...(dateStyle && { dateStyle }), ...(timeStyle && { timeStyle }) } };
}

function fielded(options, need, data, gap) {
  const { asked, usual } = NEEDS[need];
  const fields = { ...options };
  if (!asked.some((key) => options[key] !== undefined)) {
    for (const key of usual) fields[key] = 'numeric';
    // An hour added by the function only follows 12 or 24, never counting from 0 or up to 24.
    fields.hourCycle = { h11: 'h12', h24: 'h23' }[options.hourCycle] ?? options.hourCycle;
  }
  const { weekday, year, month, day, hour, minute, second, fractionalSecondDigits, timeZoneName } = fields;
  const hasTime = hour || minute || second || fractionalSecondDigits;
  const isAlone = weekday && !year && !month && !day;
  const time = hasTime && timePattern({ ...fields, isPadded: isAlone }, data);
  const date = (weekday || year || month || day) && datePattern({ weekday, year, month, day }, data, gap);
  const text = join(date, time || (timeZoneName && 'z'), month === 'long' ? 'long' : isAlone ? (hour && !minute ? 'weekdayHour' : 'weekday') : 'usual', data);
  return { text, timeZoneName, fields: { ...(hour && hourFields(fields, data)), ...widthsIn(text), ...(fractionalSecondDigits && { fractionalSecondDigits }), ...(timeZoneName && { timeZoneName }) } };
}

// The actual width of each part in the pattern, which is what `resolvedOptions` returns.
function widthsIn(text) {
  const found = {};
  for (const [piece, letter] of text.matchAll(/'[^']*'|([yMLdEHhKkms])\1*/g)) {
    if (letter) found[FIELDS[letter]] = [, 'numeric', '2-digit', 'short', 'long', 'narrow'][piece.length];
  }
  return Object.fromEntries(['weekday', ...DATE, ...TIME].filter((key) => found[key]).map((key) => [key, found[key]]));
}

function hourFields(options, data) {
  const hourCycle = cycleOf(options, data);
  return { hourCycle, hour12: hourCycle === 'h12' || hourCycle === 'h11' };
}

function dateParts(time, pieces, plan) {
  const { timeZone, zones, data } = plan;
  const shift = /^([+-])(\d\d):(\d\d)$/.exec(timeZone);
  const offset = shift ? Number(`${shift[1]}1`) * (shift[2] * 3600 + shift[3] * 60) : zones.offset(timeZone, time);
  // Local time is read with the UTC functions, so every zone is computed alike.
  const local = new Date(time + offset * 1000);
  const out = [];
  for (const piece of pieces) {
    const type = /^[a-zA-Z]/.test(piece) ? FIELDS[piece[0]] : 'literal';
    const value = type === 'literal' ? piece.replaceAll("'", '') : fieldText(piece, local, { ...plan, offset, time, data });
    if (!value) continue;
    if (type === 'literal' && out.at(-1)?.type === 'literal') out.at(-1).value += value;
    else out.push({ type, value });
  }
  return out;
}

function fieldText(piece, local, plan) {
  const { data } = plan;
  const { names, noon = ['AM', 'PM'] } = data;
  const number = (value) => pad(value, piece.length);
  const kind = ['short', 'long', 'narrow'][piece.length - 3];
  const hours = local.getUTCHours();
  switch (piece[0]) {
    case 'y':
      return piece.length === 2 ? pad(local.getUTCFullYear() % 100) : String(local.getUTCFullYear());
    case 'M':
      return kind ? names.month[kind][local.getUTCMonth()] : number(local.getUTCMonth() + 1);
    case 'L':
      return (names.aloneMonth ?? names.month)[kind][local.getUTCMonth()];
    case 'd':
      return number(local.getUTCDate());
    case 'E':
      return names.weekday[kind][local.getUTCDay()];
    case 'H':
      return number(hours);
    case 'k':
      return number(hours || 24);
    case 'h':
      return number(hours % 12 || 12);
    case 'K':
      return number(hours % 12);
    case 'm':
      return number(local.getUTCMinutes());
    case 's':
      return number(local.getUTCSeconds());
    case 'S':
      return pad(local.getUTCMilliseconds(), 3).slice(0, piece.length);
    case 'a':
      return noon[hours < 12 ? 0 : 1];
    default:
      return zoneText(plan);
  }
}

function zoneText({ data, timeZone, timeZoneName, zones, offset, time, gap }) {
  const minutes = Math.floor(Math.abs(offset) / 60);
  const [whole, rest] = [Math.floor(minutes / 60), minutes % 60];
  const { gmt = 'GMT', zoneMinus = '-', names } = data;
  const sign = offset < 0 ? zoneMinus : '+';
  const short = `${gmt}${sign}${whole}${rest ? `:${pad(rest)}` : ''}`;
  const long = `${gmt}${sign}${pad(whole)}:${pad(rest)}`;
  if (timeZoneName === 'shortOffset') return short;
  if (timeZoneName === 'longOffset' || /^[+-]/.test(timeZone)) return timeZoneName === 'short' ? short : long;
  if (timeZoneName === 'short' && timeZone === 'UTC') return 'UTC';
  const { abbreviation, title } = zones.names(timeZone, time);
  if (timeZoneName === 'long') return longZone(timeZone, title, data, gap);
  if (!names && /^[A-Z]/.test(abbreviation)) gap('time zone names for this locale');
  const [where, known] = data.zones ?? [/^$/, /^$/];
  if (where.test(timeZone) && known.test(abbreviation)) return abbreviation;
  return abbreviation === 'GMT' && names?.month.long[0] === 'January' ? 'GMT' : short;
}

function longZone(timeZone, title, { names, zoneNames }, gap) {
  if (names && !zoneNames) return title;
  const known = zoneNames?.[timeZone === 'UTC' ? 'UTC' : title];
  if (!known) gap(`the long name of the time zone "${timeZone}" in this locale`);
  return known ?? title;
}

module.exports = { createDateFormat };
