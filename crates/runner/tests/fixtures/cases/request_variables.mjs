// Phạm vi nào thắng khi biến bị tắt, rỗng, null hay khai hai lần, và chữ nào được ghép vào request.
import { script } from '../helpers.mjs';

const raw = (text) => ({ item: [{ name: 'A', request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: text } } }] });
const v = (key, value, more) => ({ key, value, ...more });
const off = { disabled: true };

export default [
  {
    name: 'biến tắt không che phạm vi rộng hơn, biến rỗng và null thì có',
    environment: [v('off', 'env', off), v('empty', ''), v('none', null)],
    globals: { off: 'glob', empty: 'glob', none: 'glob' },
    collection: raw('[{{off}}][{{empty}}][{{none}}]'),
  },
  {
    name: 'tên khai hai lần trong một phạm vi',
    warnings: ['biến chưa khai báo: hidden'],
    environment: [v('last', '1'), v('last', '2'), v('first', '1'), v('first', '2', off), v('second', '1', off), v('second', '2')],
    collection: {
      variable: [v('col', '1'), v('col', '2'), v('hidden', '1', off)],
      event: [script('prerequest', "console.log(pm.environment.get('last'), pm.environment.get('first'), pm.environment.get('second'), pm.collectionVariables.get('col'));")],
      ...raw('{{last}} {{first}} {{second}} {{col}} {{hidden}}'),
    },
  },
  {
    name: 'tên biến phân biệt hoa thường và khoảng trắng, có chữ tiếng Việt',
    environment: { 'a b': '1', X: '2', ' y ': '3', 'tên đăng nhập': '4', 'a.b-c': '5' },
    collection: raw('{{a b}}|{{x}}|{{ X }}|{{ y }}|{{y}}|{{tên đăng nhập}}|{{a.b-c}}'),
  },
  {
    name: 'biến lồng nhau, trỏ vòng, ghép tên từ biến khác',
    environment: { a: '{{b}}', b: '{{c}}', c: 'cuối', k: 'b', loop: '{{loop2}}', loop2: '{{loop}}', open: '{{', close: '}}' },
    collection: raw('{{a}} {{{{k}}}} {{loop}} {{open}}c}} {{open}}none{{close}} {{{c}}} {{}} {{ }}'),
  },
  {
    name: 'biến lồng quá 19 tầng thì dừng giữa chừng',
    environment: { s: 'x{{s}}', v20: 'cuối', ...Object.fromEntries(Array.from({ length: 19 }, (_, at) => [`v${at + 1}`, `{{v${at + 2}}}`])) },
    collection: raw('{{v2}} {{v1}} {{s}}'),
  },
  {
    name: 'biến động: tên tự khai thì thắng, tên sai thì để nguyên',
    environment: { $guid: 'của tôi' },
    collection: raw('{{$guid}}|{{$khongCo}}|{{$GUID}}|{{ $timestamp }}|{{$timestamp }}|{{$}}'),
  },
  {
    name: 'biến động: mỗi chỗ một giá trị mới, kể cả khi nằm trong biến khác',
    environment: { id: '{{$guid}}' },
    collection: {
      item: [{
        name: 'A',
        event: [script(
          'test',
          "const sent = pm.response.json().headers.find(([name]) => name === 'X-Random')[1];",
          "const [time, number, ...ids] = sent.split(' ');",
          "console.log(/^[0-9]{10}$/.test(time), /^[0-9]{1,4}$/.test(number), new Set(ids).size, ids.every((id) => /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(id)), pm.request.headers.get('X-Random') === sent);",
        )],
        request: { method: 'GET', url: '__BASE__/a', header: [v('X-Random', '{{$timestamp}} {{$randomInt}} {{$guid}} {{$guid}} {{id}} {{id}}')] },
      }],
    },
  },
  {
    name: 'số được ghép như JavaScript viết ra',
    data: [{ a: 1e21, b: 1e-7, c: 0.1, d: -0, e: 100, f: 1.1, g: 1e20, h: -1.5e-9 }],
    collection: raw('{{a}} {{b}} {{c}} {{d}} {{e}} {{f}} {{g}} {{h}}'),
  },
  {
    name: 'ký tự $ và dấu gạch chéo trong giá trị giữ nguyên',
    environment: { x: "a$&b$1$$'\\n\n\t\"" },
    collection: raw('[{{x}}]'),
  },
  {
    name: 'biến khai ở folder không có tác dụng',
    collection: { item: [{ name: 'F', variable: [v('x', 'folder')], item: raw('{{x}}').item }] },
  },
];
