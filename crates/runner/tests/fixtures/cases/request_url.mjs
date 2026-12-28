// How text and object URLs become the request line. Path variables and the query table are in request_path_query.
import { script } from '../helpers.mjs';

const B = '__BASE__';
const get = (...urls) => ({ item: urls.map((url, at) => ({ name: `${at + 1}`, request: { method: 'GET', url } })) });
// "__BASE__" is always the whole address, so a script must split the port into a port variable.
const getWithPort = (...urls) => ({ event: [script('prerequest', "pm.environment.set('port', pm.environment.get('base').split(':')[2]);")], ...get(...urls) });

export default [
  {
    name: 'empty path, trailing / ? # &',
    collection: get(B, `${B}/`, `${B}/a/`, `${B}/a?`, `${B}/a?#x`, `${B}/a#x?y=1`, `${B}?x=1`, `${B}/a?x=1&`, `${B}/a?&x=1&&y=2`, `${B}/a?=`, `${B}/a??x=1?y=2`),
  },
  {
    name: 'leading spaces of the URL are cut, inner and trailing ones encoded',
    collection: get(`  ${B}/a  `, `\n${B}/a\n`, `${B}/a b/ c ?x= 1 &y =2#e f`, `${B}/a\tb\nc?x=\t1`),
  },
  {
    name: 'control characters, invisible characters and BOM in the URL',
    environment: { base: B, v: 'a\tb\nc\u0001' },
    collection: get(`${B}/a\u0001b?x=\u007f&y=\u001f`, `${B}/a\r\nb`, `${B}/\u00a0a\u2028b\ufeffc\u200b`, `\ufeff${B}/a`, '{{base}}/{{v}}?q={{v}}#{{v}}'),
  },
  {
    name: '. .. // and backslashes in the path',
    collection: get(`${B}//a/../b/./c//d/`, `${B}/../a`, `${B}/a/..`, `${B}/a/%2e%2e/b`, `${B}/a/.../b`, `${B}\\a\\b?c\\d`),
  },
  {
    name: 'already encoded parts are not encoded again',
    collection: get(`${B}/a%2Fb%20c?x=%26&y=%2B`, `${B}/a%2fb/%E1%BB%95`, `${B}/50%/a%zzb?x=100%&y=%zz`),
  },
  {
    name: 'Vietnamese, emoji and special characters typed into the URL',
    collection: get(
      `${B}/tìm kiếm/😀?từ khóa=phở bò 😀#mục 1`,
      `${B}/a'b"c<d>e?x'y='"<>[]{}|\\^\``,
      `${B}/a[0]/b{1}/c|d^e\`f`,
      `${B}/a;b,c=d$e!f*g(h)@i+j&k~l:m?x=a;b,c$!*()@+/?:~`,
    ),
  },
  {
    name: 'no protocol means http; uppercase protocol and host work',
    environment: { base: B, ip: '127.0.0.1' },
    collection: getWithPort(
      '127.0.0.1:{{port}}/a',
      '{{ip}}:{{port}}/a?x=http://b.c',
      'HTTP://127.0.0.1:{{port}}/A?B=C',
      'Http://LocalHost:{{port}}/A',
      'http:///127.0.0.1:{{port}}/a',
      'http://127.1:{{port}}/a',
      'http://2130706433:{{port}}/a',
      'http://0x7f.0.0.1:{{port}}/a',
    ),
  },
  {
    name: 'an IPv6 host',
    environment: { base: B },
    collection: getWithPort('http://[::ffff:127.0.0.1]:{{port}}/a', { protocol: 'http', host: ['[::ffff:127.0.0.1]'], port: '{{port}}', path: ['b'] }),
  },
  {
    name: 'user and password in the URL become an Authorization header',
    environment: { base: B, user: 'tên@cty.vn', pass: 'mật khẩu: 1%2B1@' },
    collection: getWithPort(
      'http://user:pa%20ss@127.0.0.1:{{port}}/a',
      'http://{{user}}:{{pass}}@127.0.0.1:{{port}}/a',
      'http://user@127.0.0.1:{{port}}/a',
      'http://user:@127.0.0.1:{{port}}/a',
      'http://:pass@127.0.0.1:{{port}}/a',
      { protocol: 'http', auth: { user: 'u', password: 'p@s:s' }, host: ['127', '0', '0', '1'], port: '{{port}}', path: ['a'] },
    ),
  },
  {
    name: 'a typed Authorization beats the URL\'s user and password',
    environment: { base: B },
    collection: {
      event: getWithPort().event,
      item: ['mine', ''].map((value) => ({ name: `"${value}"`, request: { method: 'GET', url: 'http://user:pass@127.0.0.1:{{port}}/a', header: [{ key: 'authorization', value }] } })),
    },
  },
  {
    name: 'a variable holding part of the URL',
    environment: {
      base: B,
      slash: `${B}/`,
      full: `${B}/v1?k=1`,
      tail: 'a/b?x=1&y=2',
      whole: `${B}/a b?x=1#h`,
      nested: '{{base}}/{{inner}}',
      inner: 'x/{{last}}',
      last: 'z?k=v',
      n: '1',
      a1: 'ghép',
      'a.b-c/d?e#f': 'lạ',
      'có cách': 'ok',
    },
    collection: get('{{base}}/{{tail}}&c=3', '{{whole}}', '{{nested}}', '{{slash}}/a', '{{full}}/a', '{{base}}/{{a{{n}}}}', '{{base}}/{{a.b-c/d?e#f}}/z', '{{base}}/{{có cách}}/{{ base }}', '{{full}}&{{tail}}#{{tail}}'),
  },
  {
    name: 'undeclared, cyclic and unmatched brace variables',
    environment: { base: B, x: '{{y}}', y: '{{x}}', self: '{{self}}', inner: 'ok', empty: '' },
    collection: get('{{base}}/{{none}}/a?x={{none}}#{{none}}', '{{base}}/{{x}}', '{{base}}/{{self}}', '{{base}}/{a}/{{b/}}c/{{{inner}}}/{{}}', '{{base}}/{{empty}}/a?{{empty}}={{empty}}'),
  },
  {
    name: 'special characters inside a variable value',
    environment: { base: B, v: 'a&b=c+e%f g?h', hash: 'a#b', slash: 'a/b\\c', viet: 'Đỗ "Ước"' },
    collection: get('{{base}}/{{v}}?x={{v}}&{{v}}=1', '{{base}}/{{hash}}?x=1', '{{base}}/a?x={{hash}}&y=1', '{{base}}/{{slash}}?x={{slash}}', '{{base}}/{{viet}}?x={{viet}}'),
  },
  {
    name: 'URL object: host and path as arrays or text, empty path, with or without protocol',
    environment: { base: B },
    collection: getWithPort(
      { raw: 'http://khac.test/bo/qua', protocol: 'http', host: ['127', '0', '0', '1'], port: '{{port}}', path: ['a', 'b'], hash: 'mục 1' },
      { protocol: 'HTTP', host: '127.0.0.1', port: '{{port}}', path: '/a/b' },
      { protocol: 'http://', host: ['127', '0', '0', '1:{{port}}'], path: 'a/b' },
      { host: ['{{base}}'], path: [] },
      { host: ['{{base}}'], path: [''] },
      { host: ['{{base}}'] },
      { host: ['{{base}}'], path: ['a', '', 'b', ''] },
      { host: ['{{base}}'], path: ['a b', 'c/d', 'e?f', 'g#h', 'i%20j', 5] },
    ),
  },
  {
    name: 'a script edits the URL',
    environment: { base: B, y: 'a&b' },
    collection: {
      item: [
        "pm.request.url = pm.variables.replaceIn('{{base}}/b?x={{y}}&z=à b');",
        "pm.request.url.addQueryParams('r=a b&s=à'); pm.request.url.query.add({ key: 't', value: 'x&y' }); pm.request.url.path.push('c d');",
        "pm.request.url.query.remove('q'); pm.request.url.path = ['{{y}}'];",
      ].map((code, at) => ({
        name: `${at + 1}`,
        event: [script('prerequest', code)],
        request: { method: 'GET', url: { raw: '{{base}}/a?q=1', host: ['{{base}}'], path: ['a'], query: [{ key: 'q', value: '1' }] } },
      })),
    },
  },
  {
    name: 'with URL encoding off it is sent as is, set on request, folder or collection',
    environment: { base: B, v: 'a&b#c' },
    collection: {
      protocolProfileBehavior: { disableUrlEncoding: true },
      item: [
        { name: 'thừa hưởng từ collection', request: `${B}/a"b<c>{d}|e^f?q="d"&r=<e>[1]'` },
        { name: 'đã mã hóa', request: `${B}/a%20b%2Fc/../d//e?q=%41%zz&&=#x` },
        { name: 'từ biến', request: '{{base}}/{{none}}?q={{v}}&r=1' },
        { name: 'object', request: { method: 'GET', url: { host: ['{{base}}'], path: ['a', ':id', ''], query: [{ key: 'q', value: 'a&b#c+d=e' }, { key: 'n', value: null }, { key: '', value: 'v' }], variable: [{ key: 'id', value: 'x/y?z' }] } } },
        {
          name: 'folder bật lại',
          protocolProfileBehavior: { disableUrlEncoding: false },
          item: [
            { name: 'theo folder', request: `${B}/a"b?q="c"` },
            { name: 'request tắt', protocolProfileBehavior: { disableUrlEncoding: true }, request: `${B}/a"b?q="c"` },
          ],
        },
      ],
    },
  },
  {
    name: 'Authorization from the URL comes after a form\'s Content-Type',
    environment: { base: B },
    collection: {
      event: getWithPort().event,
      item: [
        { mode: 'raw', raw: 'x' },
        { mode: 'raw', raw: '{}', options: { raw: { language: 'json' } } },
        { mode: 'urlencoded', urlencoded: [{ key: 'a', value: '1' }] },
        { mode: 'formdata', formdata: [{ key: 'a', value: '1', type: 'text' }] },
        { mode: 'file', file: { src: 'f.txt' } },
      ].map((body, at) => ({ name: `${body.mode} ${at}`, request: { method: 'POST', url: 'http://user:pass@127.0.0.1:{{port}}/a', body } })),
    },
    files: { 'f.txt': 'nội dung' },
  },
];
