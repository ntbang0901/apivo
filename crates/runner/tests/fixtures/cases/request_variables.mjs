// Which scope wins when a variable is disabled, empty, null or declared twice, and which text goes into the request.
import { script } from '../helpers.mjs';

const raw = (text) => ({ item: [{ name: 'A', request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: text } } }] });
const v = (key, value, more) => ({ key, value, ...more });
const off = { disabled: true };

export default [
  {
    name: 'a disabled variable does not shadow a wider scope, empty and null ones do',
    environment: [v('off', 'env', off), v('empty', ''), v('none', null)],
    globals: { off: 'glob', empty: 'glob', none: 'glob' },
    collection: raw('[{{off}}][{{empty}}][{{none}}]'),
  },
  {
    name: 'a name declared twice in one scope',
    warnings: ['undeclared variables: hidden'],
    environment: [v('last', '1'), v('last', '2'), v('first', '1'), v('first', '2', off), v('second', '1', off), v('second', '2')],
    collection: {
      variable: [v('col', '1'), v('col', '2'), v('hidden', '1', off)],
      event: [script('prerequest', "console.log(pm.environment.get('last'), pm.environment.get('first'), pm.environment.get('second'), pm.collectionVariables.get('col'));")],
      ...raw('{{last}} {{first}} {{second}} {{col}} {{hidden}}'),
    },
  },
  {
    name: 'variable names are case and space sensitive, with Vietnamese letters',
    environment: { 'a b': '1', X: '2', ' y ': '3', 'tên đăng nhập': '4', 'a.b-c': '5' },
    collection: raw('{{a b}}|{{x}}|{{ X }}|{{ y }}|{{y}}|{{tên đăng nhập}}|{{a.b-c}}'),
  },
  {
    name: 'nested and cyclic variables, names built from other variables',
    environment: { a: '{{b}}', b: '{{c}}', c: 'cuối', k: 'b', loop: '{{loop2}}', loop2: '{{loop}}', open: '{{', close: '}}' },
    collection: raw('{{a}} {{{{k}}}} {{loop}} {{open}}c}} {{open}}none{{close}} {{{c}}} {{}} {{ }}'),
  },
  {
    name: 'variables nested over 19 levels stop midway',
    environment: { s: 'x{{s}}', v20: 'cuối', ...Object.fromEntries(Array.from({ length: 19 }, (_, at) => [`v${at + 1}`, `{{v${at + 2}}}`])) },
    collection: raw('{{v2}} {{v1}} {{s}}'),
  },
  {
    name: 'dynamic variables: a declared name wins, a wrong name is left alone',
    environment: { $guid: 'của tôi' },
    collection: raw('{{$guid}}|{{$khongCo}}|{{$GUID}}|{{ $timestamp }}|{{$timestamp }}|{{$}}'),
  },
  {
    name: 'dynamic variables: a new value per occurrence, also inside other variables',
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
    name: 'numbers are inserted as JavaScript writes them',
    data: [{ a: 1e21, b: 1e-7, c: 0.1, d: -0, e: 100, f: 1.1, g: 1e20, h: -1.5e-9 }],
    collection: raw('{{a}} {{b}} {{c}} {{d}} {{e}} {{f}} {{g}} {{h}}'),
  },
  {
    name: '$ and backslashes in values are kept',
    environment: { x: "a$&b$1$$'\\n\n\t\"" },
    collection: raw('[{{x}}]'),
  },
  {
    name: 'a variable declared on a folder has no effect',
    collection: { item: [{ name: 'F', variable: [v('x', 'folder')], item: raw('{{x}}').item }] },
  },
];
