const { NBSP, findLocale } = require('#intl/locales');

const NO_CENTS = new Set(['AFN', 'ALL', 'BIF', 'CLP', 'COP', 'DJF', 'GNF', 'HUF', 'IDR', 'IQD', 'IRR', 'ISK', 'JPY', 'KMF', 'KPW', 'KRW', 'LAK', 'LBP',
  'MGA', 'MMK', 'PKR', 'PYG', 'RWF', 'SLL', 'SOS', 'SYP', 'UGX', 'VND', 'VUV', 'XAF', 'XOF', 'XPF', 'YER']);
const THREE_DIGITS = new Set(['BHD', 'JOD', 'KWD', 'LYD', 'OMR', 'TND']);
const NARROW = { AUD: '$', CAD: '$', CNY: '¥', GBP: '£', HKD: '$', JPY: '¥', MXN: '$', NZD: '$', SGD: '$', THB: '฿', TWD: '$', USD: '$' };

// Với mỗi tùy chọn: những giá trị làm được, rồi những giá trị có trong chuẩn mà chưa làm. `ANY` là giá trị nào cũng được.
const ANY = Symbol('giá trị nào cũng được');
const OPTIONS = {
  style: [['decimal', 'percent', 'currency'], ['unit']],
  currencyDisplay: [['symbol', 'code', 'narrowSymbol'], ['name']],
  currencySign: [['standard'], ['accounting']],
  notation: [['standard'], ['scientific', 'engineering', 'compact']],
  numberingSystem: [['latn'], ANY],
  signDisplay: [['auto', 'always', 'never', 'exceptZero', 'negative'], []],
  useGrouping: [[true, false, 'auto', 'always', 'min2', 'true', 'false'], []],
  roundingIncrement: [[1], ANY],
  roundingMode: [['halfExpand'], ANY],
  roundingPriority: [['auto'], ANY],
  trailingZeroDisplay: [['auto'], ANY],
};

// Tùy chọn không có trong chuẩn thì bỏ qua, như trình duyệt.
function checkOptions(options, known, kind, gap) {
  for (const [key, [usable, missing]] of Object.entries(known)) {
    const value = options[key];
    if (value === undefined || usable.includes(value)) continue;
    if (missing === ANY || missing.includes(value)) gap(`Tùy chọn "${key}" với giá trị "${value}"`);
    else throw new RangeError(`Value ${value} out of range for Intl.${kind} options property ${key}`);
  }
}

function count(options, key, [least, most], usual) {
  const value = options[key];
  if (value === undefined) return usual;
  const number = Math.floor(Number(value));
  if (!(number >= least && number <= most)) throw new RangeError(`${key} value is out of range.`);
  return number;
}

function createNumberFormat(locales, options = {}, gap) {
  const { name, data } = findLocale(locales, gap);
  checkOptions(options, OPTIONS, 'NumberFormat', gap);
  const style = OPTIONS.style[0].includes(options.style) ? options.style : 'decimal';
  const isCurrency = style === 'currency';
  if (isCurrency && options.currency === undefined) throw new TypeError('Currency code is required with currency style.');
  const currency = isCurrency ? String(options.currency).toUpperCase() : undefined;
  if (isCurrency && !/^[A-Z]{3}$/.test(currency)) throw new RangeError(`Invalid currency code : ${options.currency}`);

  const cents = NO_CENTS.has(currency) ? 0 : THREE_DIGITS.has(currency) ? 3 : 2;
  const [usualLeast, usualMost] = isCurrency ? [cents, cents] : [0, style === 'percent' ? 0 : 3];
  const askedMost = count(options, 'maximumFractionDigits', [0, 100]);
  const askedLeast = count(options, 'minimumFractionDigits', [0, 100]);
  const least = askedLeast ?? Math.min(usualLeast, askedMost ?? usualLeast);
  const most = askedMost ?? Math.max(usualMost, least);
  const isSignificant = options.minimumSignificantDigits !== undefined || options.maximumSignificantDigits !== undefined;
  if (least > most && !isSignificant) throw new RangeError('maximumFractionDigits value is out of range.');
  const leastSignificant = count(options, 'minimumSignificantDigits', [1, 21], 1);
  const plan = {
    data,
    style,
    currency,
    least,
    most,
    whole: count(options, 'minimumIntegerDigits', [1, 21], 1),
    significant: isSignificant ? [leastSignificant, count(options, 'maximumSignificantDigits', [leastSignificant, 21], 21)] : undefined,
    sign: options.signDisplay ?? 'auto',
    groupFrom: groupFrom(options.useGrouping, data),
    symbol: isCurrency ? symbolOf(currency, options.currencyDisplay, data, gap) : undefined,
  };
  const parts = (value) => numberParts(typeof value === 'bigint' ? value : Number(value), plan);
  return { parts, format: (value) => parts(value).map((part) => part.value).join(''), resolved: () => resolved(name, plan, options) };
}

// Phần nguyên phải dài hơn 3 chữ số ít nhất bao nhiêu thì mới tách nhóm.
function groupFrom(asked, { minGroup = 1 }) {
  if (asked === false) return Infinity;
  if (asked === 'min2') return 2;
  return asked === true || asked === 'always' ? 1 : minGroup;
}

function symbolOf(currency, display, { symbols }, gap) {
  if (display === 'code') return currency;
  const symbol = symbols[currency] ?? currency;
  if (display !== 'narrowSymbol' || symbol.length === 1) return symbol;
  if (!NARROW[currency] && symbol === currency) gap(`Ký hiệu ngắn của "${currency}"`);
  return NARROW[currency] ?? symbol;
}

function numberParts(value, plan) {
  const { data, style, symbol } = plan;
  const digits = digitParts(value, plan);
  const isZero = !digits.some((part) => part.type === 'nan' || part.type === 'infinity' || /[1-9]/.test(part.value));
  const sign = signOf(plan.sign, value < 0 || Object.is(value, -0), isZero, digits[0].type === 'nan', data);
  const literal = (text) => ({ type: 'literal', value: text });
  if (style === 'percent') {
    const { percent = '%' } = data;
    return [...sign, ...digits, ...(percent.length > 1 ? [literal(percent[0])] : []), { type: 'percentSign', value: '%' }];
  }
  if (style !== 'currency') return [...sign, ...digits];
  const money = { type: 'currency', value: symbol };
  if (data.isSymbolLast) return [...sign, ...digits, literal(NBSP), money];
  return [...sign, money, ...(/\p{S}$/u.test(symbol) || digits[0].type !== 'integer' ? [] : [literal(NBSP)]), ...digits];
}

function signOf(display, isNegative, isZero, isNaN, { minus = '-' }) {
  const isHidden = display === 'never' || (display === 'exceptZero' && (isZero || isNaN)) || (display === 'negative' && isZero);
  if (isHidden) return [];
  if (isNegative) return [{ type: 'minusSign', value: minus }];
  return display === 'always' || display === 'exceptZero' ? [{ type: 'plusSign', value: '+' }] : [];
}

function digitParts(value, { data, style, least, most, whole: leastWhole, significant, groupFrom: from }) {
  if (Number.isNaN(value)) return [{ type: 'nan', value: 'NaN' }];
  if (typeof value === 'number' && !Number.isFinite(value)) return [{ type: 'infinity', value: '∞' }];
  const shift = style === 'percent' ? 2 : 0;
  const [whole, part] = significant ? roundedTo(value, shift, significant) : rounded(value, shift, most);
  const integer = whole.padStart(leastWhole, '0');
  const fraction = significant ? part : part.replace(/0+$/, '').padEnd(least, '0');
  const { group = ',', decimal = '.', grouping = /\B(?=(\d{3})+$)/g } = data;
  const groups = integer.length >= 3 + from ? integer.replace(grouping, ' ').split(' ') : [integer];
  const out = groups.flatMap((text, at) => [...(at ? [{ type: 'group', value: group }] : []), { type: 'integer', value: text }]);
  if (fraction) out.push({ type: 'decimal', value: decimal }, { type: 'fraction', value: fraction });
  return out;
}

// Làm tròn trên cách viết thập phân ngắn nhất, vì 1.005 trong máy thật ra nhỏ hơn 1.005 một chút.
// `shift` là số chữ số dời dấu phẩy sang phải, dùng cho phần trăm. `most` âm là làm tròn tới hàng chục, hàng trăm.
function rounded(value, shift, most) {
  const { all, point } = decimals(value, shift);
  const at = point + most;
  if (at < 0) return ['0', '0'.repeat(Math.max(0, most))];
  const isUp = (all[at] ?? '0') >= '5';
  const sum = String(BigInt(all.slice(0, at).padEnd(at, '0') || '0') + (isUp ? 1n : 0n)).padStart(Math.max(0, most) + 1, '0');
  if (most <= 0) return [(sum + '0'.repeat(-most)).replace(/^0+(?=\d)/, ''), ''];
  return [sum.slice(0, sum.length - most), sum.slice(sum.length - most)];
}

// Mọi chữ số của giá trị, và dấu phẩy đứng trước chữ số thứ mấy.
function decimals(value, shift) {
  const [mantissa, exponent = '0'] = String(value).replace(/^-/, '').split('e');
  const [whole, part = ''] = mantissa.split('.');
  const point = whole.length + Number(exponent) + shift;
  const all = '0'.repeat(Math.max(0, -point)) + whole + part;
  return { all, point: Math.max(0, point) };
}

function roundedTo(value, shift, [least, most]) {
  const size = ({ all, point }) => (/[1-9]/.test(all) ? point - all.search(/[1-9]/) : 1);
  const length = size(decimals(value, shift));
  const [whole, part] = rounded(value, shift, most - length);
  // Làm tròn lên có thể thêm một chữ số, như 9,99 thành 10.
  const first = (whole + part).search(/[1-9]/);
  const shown = first < 0 ? 1 : whole.length - first;
  return [whole, part.replace(/0+$/, '').padEnd(Math.max(0, least - shown), '0')];
}

function resolved(locale, plan, options) {
  const { style, currency, significant } = plan;
  return {
    locale,
    numberingSystem: 'latn',
    style,
    ...(currency && { currency, currencyDisplay: options.currencyDisplay ?? 'symbol', currencySign: 'standard' }),
    minimumIntegerDigits: plan.whole,
    ...(significant
      ? { minimumSignificantDigits: significant[0], maximumSignificantDigits: significant[1] }
      : { minimumFractionDigits: plan.least, maximumFractionDigits: plan.most }),
    useGrouping: options.useGrouping === true ? 'always' : (options.useGrouping ?? 'auto'),
    notation: 'standard',
    signDisplay: plan.sign,
    roundingIncrement: 1,
    roundingMode: 'halfExpand',
    roundingPriority: 'auto',
    trailingZeroDisplay: 'auto',
  };
}

module.exports = { createNumberFormat, checkOptions, ANY };
