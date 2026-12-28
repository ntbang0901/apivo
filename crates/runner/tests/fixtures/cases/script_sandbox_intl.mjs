// What the sandbox offers in a real run: JavaScript functions, modules, libraries loaded from variables.
import { script } from '../helpers.mjs';

const one = (name, code, extra = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [script('test', ...code)], request: '__BASE__/a' }] },
  ...extra,
});
/** Logs each expression's value; a failing one logs the error name and carries on. */
const probe = (...expressions) =>
  expressions.map((code) => {
    const label = JSON.stringify(code);
    return `try { console.log(${label}, ${code}); } catch (error) { console.log(${label}, 'lỗi', error.name); }`;
  });

export default [
  {
    newman: 'Newman 6.2.3 has no Intl',
    ...one(
      'Intl: numbers, currency and dates the Vietnamese way',
      probe(
        'typeof Intl',
        "new Intl.NumberFormat('vi-VN').format(1234567.5)",
        "new Intl.NumberFormat('vi-VN', { style: 'currency', currency: 'VND' }).format(1234567)",
        "new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Ho_Chi_Minh', year: 'numeric', month: '2-digit', day: '2-digit' }).format(new Date(0))",
        "['đ', 'b', 'á', 'a'].sort(new Intl.Collator('vi').compare).join('')",
      ),
    ),
  },
  {
    ...one('atob rejects base64 with an extra equals sign', probe("atob('YQ=')", "atob('YQ==')")),
    newman: 'Newman 6.2.3 atob silently skips invalid characters',
  },
];
