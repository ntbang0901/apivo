// Intl and toLocale functions with Vietnamese, English and numbers-only languages.
import { script } from '../helpers.mjs';

const shared = (name, ...exec) => ({ name, collection: { item: [{ name: 'A', event: [script('test', ...exec)], request: '__BASE__/a' }] } });
const one = (...given) => ({ ...shared(...given), newman: 'Newman 6.2.3 has no Intl' });
const AT = 'const at = new Date(Date.UTC(2024, 6, 5, 20, 4, 9, 87)); const early = new Date(Date.UTC(2024, 0, 1, 1, 5, 7));';
const LOCALES = "['en-US', 'en-GB', 'en-CA', 'en-IN', 'vi-VN', 'vi']";

export default [
  one(
    'numbers, percentages and currency',
    `for (const locale of ${LOCALES}) console.log(locale, [1234567.891, -0.5, 1000, 12, NaN, -Infinity, 12345678901234567890n].map((n) => new Intl.NumberFormat(locale).format(n)));`,
    `for (const locale of ${LOCALES}) console.log(locale, ['USD', 'VND', 'EUR', 'JPY', 'THB', 'KWD', 'cny'].map((currency) => new Intl.NumberFormat(locale, { style: 'currency', currency }).format(-1234.565)));`,
    "for (const locale of ['de', 'fr', 'it', 'ja', 'sv']) console.log(locale, (1234.5).toLocaleString(locale), (12345.678).toLocaleString(locale), (0.256).toLocaleString(locale, { style: 'percent' }), (99.5).toLocaleString(locale, { style: 'currency', currency: 'EUR' }));",
    "for (const options of [{ minimumFractionDigits: 2 }, { maximumFractionDigits: 0 }, { minimumIntegerDigits: 6 }, { useGrouping: false }, { maximumSignificantDigits: 3 }, { minimumSignificantDigits: 9 }, { signDisplay: 'always' }, { style: 'currency', currency: 'USD', currencyDisplay: 'code' }, { style: 'currency', currency: 'USD', currencyDisplay: 'narrowSymbol' }]) console.log(options, new Intl.NumberFormat('vi', options).format(1234.5678), new Intl.NumberFormat('en', options).format(1234.5678));",
    "console.log(new Intl.NumberFormat('vi-VN', { style: 'currency', currency: 'VND' }).formatToParts(1500000)); console.log(new Intl.NumberFormat('vi-VN', { style: 'currency', currency: 'VND' }).resolvedOptions());",
    "console.log([1, 2, 3].map(Intl.NumberFormat('vi', { minimumFractionDigits: 1 }).format));",
  ),
  one(
    'dates and times',
    AT,
    `for (const locale of ${LOCALES}) { const show = (options) => new Intl.DateTimeFormat(locale, { timeZone: 'Asia/Ho_Chi_Minh', ...options }).format(at); console.log(locale, show(), show({ dateStyle: 'full', timeStyle: 'short' }), show({ dateStyle: 'medium' }), show({ dateStyle: 'short', timeStyle: 'medium' }), show({ weekday: 'long' }), show({ weekday: 'short', day: 'numeric', month: 'short' }), show({ month: 'long', year: 'numeric' }), show({ month: 'long' }), show({ month: '2-digit', day: '2-digit' })); }`,
    `for (const locale of [...${LOCALES}, 'de-DE', 'fr-FR', 'it-IT', 'ja-JP', 'sv-SE']) { const show = (options) => early.toLocaleString(locale, { timeZone: 'UTC', ...options }); console.log(locale, show(), show({ hour: 'numeric', minute: '2-digit' }), show({ hour: '2-digit', minute: '2-digit', hour12: true }), show({ hour: 'numeric' }), show({ hour: 'numeric', minute: 'numeric', second: 'numeric', hour12: false }), show({ year: '2-digit', month: 'numeric', day: '2-digit' }), show({ year: 'numeric', month: '2-digit' }), show({ dateStyle: 'short' })); }`,
    `console.log(new Intl.DateTimeFormat('vi-VN', { dateStyle: 'long', timeStyle: 'long', timeZone: 'Asia/Ho_Chi_Minh' }).formatToParts(at)); console.log(new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Ho_Chi_Minh', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit', fractionalSecondDigits: 3, hour12: false }).formatToParts(at).filter((part) => part.type !== 'literal'));`,
    "console.log(new Intl.DateTimeFormat('en-GB', { timeZone: 'Asia/Ho_Chi_Minh', year: 'numeric', month: 'numeric', day: 'numeric' }).resolvedOptions(), new Intl.DateTimeFormat('en', { timeStyle: 'short', timeZone: 'UTC' }).resolvedOptions());",
  ),
  shared(
    'time zone names',
    AT,
    `for (const timeZone of ['UTC', 'Asia/Ho_Chi_Minh', 'America/New_York', 'Europe/London', 'Asia/Kolkata', '+07:00', '-0330']) console.log(timeZone, ['en-US', 'en-GB', 'en-IN', 'vi'].map((locale) => ['short', 'shortOffset', 'longOffset'].map((timeZoneName) => at.toLocaleTimeString(locale, { timeZone, timeZoneName }))), at.toLocaleString('en-US', { timeZone, timeZoneName: 'long' }));`,
    `console.log(at.toLocaleString('vi', { timeZone: 'Asia/Ho_Chi_Minh', timeZoneName: 'long' }), at.toLocaleString('vi', { timeZone: 'UTC', timeZoneName: 'long' }));`,
  ),
  one(
    'Vietnamese collation',
    "const words = ['đường', 'dương', 'đuong', 'an', 'ăn', 'ân', 'ấn', 'án', 'ạn', 'ản', 'ãn', 'àn', 'ong', 'ông', 'ơng', 'Ánh', 'anh', 'Anh', 'úc', 'ưc', 'zebra', 'Đà Nẵng', 'Da Nang', 'Hà Nội', 'Hạ Long', 'Hải Phòng'];",
    "console.log([...words].sort(new Intl.Collator('vi').compare)); console.log([...words].sort((a, b) => a.localeCompare(b, 'vi'))); console.log([...words].sort(new Intl.Collator('en').compare)); console.log([...words].sort((a, b) => a.localeCompare(b)));",
    "console.log(['file10', 'file9', 'File1'].sort(new Intl.Collator('vi', { numeric: true }).compare), new Intl.Collator('vi', { sensitivity: 'base' }).compare('đa', 'da'), new Intl.Collator('vi', { sensitivity: 'base' }).compare('á', 'A'), new Intl.Collator('en', { sensitivity: 'base' }).compare('á', 'A'), new Intl.Collator('vi').resolvedOptions());",
  ),
  one(
    'plurals',
    "for (const type of ['cardinal', 'ordinal']) for (const locale of ['en', 'vi']) console.log(type, locale, [0, 1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 1.5, 101, 111].map((n) => new Intl.PluralRules(locale, { type }).select(n))); console.log(new Intl.PluralRules('en', { minimumFractionDigits: 1 }).select(1), new Intl.PluralRules('en').resolvedOptions().pluralCategories.length);",
  ),
  one(
    'wrong calls fail as in JavaScript',
    "for (const run of [() => new Intl.NumberFormat('vi_VN'), () => new Intl.NumberFormat('vi', { style: 'currency' }), () => new Intl.NumberFormat('vi', { style: 'currency', currency: 'dong' }), () => new Intl.NumberFormat('vi', { maximumFractionDigits: 101 }), () => new Intl.NumberFormat('vi', { style: 'tien' }), () => new Intl.DateTimeFormat('vi', { timeZone: 'Asia/Hanoi' }), () => new Intl.DateTimeFormat('vi', { month: 'dai' }), () => new Intl.DateTimeFormat('vi').format(NaN), () => new Intl.DateTimeFormat('vi', { dateStyle: 'short', month: 'long' }), () => new Date(0).toLocaleDateString('vi', { timeStyle: 'short' })]) { try { console.log(run()); } catch (error) { console.log(error.name); } }",
    "console.log(new Date(NaN).toLocaleString('vi'), Object.prototype.toString.call(Intl), Object.prototype.toString.call(new Intl.NumberFormat()), new Intl.NumberFormat() instanceof Intl.NumberFormat, Intl.DateTimeFormat() instanceof Intl.DateTimeFormat, Intl.NumberFormat.supportedLocalesOf(['vi-VN', 'en']), Intl.getCanonicalLocales('VI-vn'), Object.keys(Intl), typeof Intl.ListFormat);",
  ),
];
