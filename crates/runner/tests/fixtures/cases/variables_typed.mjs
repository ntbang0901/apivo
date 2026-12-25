// Biến khai kèm type: giá trị trong file là chữ, script và request đọc ra gì.
import { script, setBody } from '../helpers.mjs';

const list = [
  { key: 'n', value: '007', type: 'number' },
  { key: 'b', value: 'false', type: 'boolean' },
  { key: 's', value: '1.50', type: 'string' },
  { key: 't', value: '1.50', type: 'text' },
  { key: 'k', value: 'x y', type: 'secret' },
  { key: 'd', value: 5, type: 'default' },
];
const show = "console.log(['n', 'b', 's', 't', 'k', 'd'].map((key) => pm.variables.get(key)));";
const collection = (more) => ({ ...more, item: [{ name: 'A', event: [script('prerequest', show)], request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '{{n}}|{{b}}|{{s}}|{{t}}|{{k}}|{{d}}' } } }] });

/** Script đọc ra giá trị đã đổi kiểu như Postman, còn request và biến sau lần chạy thì giữ đúng chữ trong file. */
const keepsText = (scope) => ({
  why: 'Postman đổi 007 thành 7 và chữ false thành true ngay trong request',
  ours: (expected) => {
    setBody(expected.requests[0], '007|false|1.50|1.50|x y|5');
    expected[scope][0].value = '007';
    expected[scope][1].value = 'false';
  },
});

export default [
  { name: 'trong environment', environment: list, collection: collection(), ...keepsText('environment') },
  { name: 'trong globals', globals: list, collection: collection(), ...keepsText('globals') },
  { name: 'trong collection', collection: collection({ variable: list }), ...keepsText('collection') },
];
