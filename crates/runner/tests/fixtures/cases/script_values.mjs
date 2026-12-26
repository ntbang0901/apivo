// Giá trị đủ kiểu đặt vào biến rồi đọc ra ở script, ở {{biến}} và ở request sau.
import { script, setBody } from '../helpers.mjs';

// Mỗi ca một request, script chạy sau khi có response, trừ khi ghi rõ là trước.
const one = (name, exec, { reply, before, next, ...rest } = {}) => ({
  name,
  ...rest,
  ...(reply && { replies: { '/a': reply } }),
  collection: {
    ...(rest.variable && { variable: rest.variable }),
    item: [
      { name: 'A', event: [...(before ? [script('prerequest', ...[before].flat())] : []), ...(exec ? [script('test', ...[exec].flat())] : [])], request: '__BASE__/a' },
      ...(next ? [{ name: 'B', request: { method: 'POST', url: '__BASE__/b', body: { mode: 'raw', raw: next } } }] : []),
    ],
  },
});

const json = (body) => ({ headers: [['Content-Type', 'application/json']], body });

export default [
  one('đặt null rồi dùng ở request sau', "pm.environment.set('x', null); console.log(pm.environment.get('x'), pm.environment.has('x'), pm.variables.replaceIn('[{{x}}]'));", { next: '[{{x}}]' }),
  one('lấy trường không có trong response rồi lưu lại', "const j = pm.response.json(); pm.environment.set('token', j.token); pm.collectionVariables.set('id', j.user && j.user.id); pm.globals.set('g', j.nope);", { reply: json({ user: {} }), next: '[{{token}}][{{id}}][{{g}}]' }),
  one('đặt NaN và Infinity', "pm.environment.set('a', NaN); pm.environment.set('b', Infinity); pm.environment.set('c', -0); console.log(pm.environment.get('a'), pm.environment.get('b'), pm.environment.get('c'), pm.variables.replaceIn('{{a}}|{{b}}|{{c}}'));", { next: '{{a}}|{{b}}|{{c}}' }),
  one('đặt Date', "pm.environment.set('d', new Date(0)); console.log(typeof pm.environment.get('d'), pm.variables.replaceIn('{{d}}') === String(new Date(0)));", { next: '{{d}}' }),
  {
    ...one('đặt mảng', "pm.environment.set('l', [1, 'a', null, [2, 3], { x: 1 }]); console.log(pm.environment.get('l'), pm.variables.replaceIn('{{l}}'));", { next: '{{l}}' }),
    why: 'Mảng có object bên trong thì ghép thành JSON, Postman làm mất object',
    ours: ({ requests, console }) => {
      const text = '[1,"a",null,[2,3],{"x":1}]';
      setBody(requests[1], text);
      console[0][2] = text;
    },
  },
  one('đặt mảng chữ số', "pm.environment.set('l', [1, 2, 3]); console.log(pm.environment.get('l'), pm.variables.replaceIn('{{l}}'));", { next: '{{l}}' }),
  one('đặt hàm', "pm.environment.set('f', function hi(a) { return a + 1; }); console.log(typeof pm.environment.get('f'));", { next: '{{f}}' }),
  one('đặt boolean và số', "pm.environment.set('t', true); pm.environment.set('n', 1.50); pm.environment.set('big', 12345678901234567890); pm.environment.set('e', 1e21); console.log(typeof pm.environment.get('t'), pm.environment.get('n'));", { next: '{{t}} {{n}} {{big}} {{e}}' }),
  one('pm.variables chỉ sống trong một request', "pm.variables.set('v', 'cục bộ'); console.log(pm.variables.get('v'));", { next: '{{v}}' }),
  one('đặt chuỗi có biến lồng nhau', "pm.environment.set('host', 'h1'); pm.environment.set('url', 'x-{{host}}-y'); console.log(pm.environment.get('url'), pm.variables.replaceIn('{{url}}'));", { next: '{{url}}' }),
  one('biến động trong giá trị script đặt', "pm.environment.set('g', '{{$timestamp}}'); console.log(/^\\d{10}$/.test(pm.variables.replaceIn('{{g}}')), /^\\d{10}$/.test(pm.variables.replaceIn('{{$timestamp}}')));"),
  one('unset rồi dùng', "pm.environment.unset('x'); console.log(pm.environment.get('x'), pm.environment.has('x'));", { environment: { x: 1 }, next: '[{{x}}]' }),
  one('clear rồi dùng', "pm.environment.clear(); pm.globals.clear(); console.log(pm.environment.toObject(), pm.globals.toObject(), pm.variables.toObject());", { environment: { x: 1 }, globals: { y: 2 }, next: '[{{x}}][{{y}}]' }),
  one('tắt biến rồi has và get', "console.log(pm.environment.has('off'), pm.environment.get('off'), pm.environment.toObject(), pm.variables.get('off')); pm.environment.set('off', 'mới'); console.log(pm.environment.get('off'));", { environment: [{ key: 'off', value: 1, disabled: true }], next: '[{{off}}]' }),
  one('hai biến trùng tên', "console.log(pm.environment.get('a'), pm.environment.toObject()); pm.environment.set('a', 3); console.log(pm.environment.get('a')); pm.environment.unset('a'); console.log(pm.environment.has('a'), pm.environment.get('a'));", { environment: [{ key: 'a', value: 1 }, { key: 'a', value: 2 }], next: '[{{a}}]' }),
  one('tên biến lạ', "for (const k of ['a b', 'a.b', 'a-b', 'đ', '', '$x', 'a[0]']) { pm.environment.set(k, 'v:' + k); console.log(k, pm.environment.get(k), pm.environment.has(k)); }", { next: '{{a b}}|{{a.b}}|{{a-b}}|{{đ}}|{{}}|{{$x}}|{{a[0]}}' }),
  {
    ...one('tên có sẵn của Object khi chưa đặt', "for (const k of ['__proto__', 'constructor', 'toString']) console.log(k, pm.environment.get(k), pm.environment.has(k), pm.variables.get(k), pm.variables.has(k), pm.variables.replaceIn('{{' + k + '}}'));", { next: '{{__proto__}}|{{constructor}}|{{toString}}' }),
    why: 'Postman tưởng hàm có sẵn của Object là biến đã khai báo',
    ours: ({ requests, console }) => {
      setBody(requests[1], '{{__proto__}}|{{constructor}}|{{toString}}');
      for (const line of console) line.splice(2, 5, 'undefined', false, 'undefined', false, `{{${line[1]}}}`);
    },
  },
  one('khoảng trắng trong ngoặc nhọn', "console.log(pm.variables.replaceIn('{{ a }}|{{a }}|{{{a}}}|{{a}}{{a}}|{{ {{a}} }}|{a}|{{a'));", { environment: { a: 1, ' a ': 2 }, next: '{{ a }}|{{a }}|{{{a}}}|{{a}}{{a}}|{a}|{{a' }),
  one('replaceIn với thứ không phải chữ', "for (const v of [undefined, null, 5, true, { a: '{{a}}', b: ['{{a}}'] }, ['{{a}}', 1]]) { try { console.log(pm.variables.replaceIn(v)); } catch (e) { console.log(e.name, e.message); } }", { environment: { a: 1 } }),
  {
    ...one('đặt giá trị lồng nhiều lớp rồi sửa object đã đọc ra', "pm.environment.set('o', { a: { b: 1 } }); const o = pm.environment.get('o'); o.a.b = 2; o.c = 3; console.log(pm.environment.get('o'), pm.environment.get('o') === o);", { next: '{{o}}' }),
    why: 'Object ghép thành JSON, Postman ghép thành [object Object]',
    ours: ({ requests }) => setBody(requests[1], '{"a":{"b":2},"c":3}'),
  },
  one('vòng lặp trong object', "const o = { a: 1 }; o.self = o; try { pm.environment.set('o', o); console.log(typeof pm.environment.get('o')); } catch (e) { console.log(e.name); }"),
  one('đổi biến của dòng dữ liệu', "console.log(pm.iterationData.get('d'), pm.iterationData.has('d'), pm.iterationData.toObject()); pm.variables.set('d', 'đè'); console.log(pm.variables.get('d'), pm.iterationData.get('d'));", { data: [{ d: 1 }], next: '{{d}}' }),
  {
    ...one('dòng dữ liệu có object', "console.log(typeof pm.iterationData.get('o'), pm.iterationData.get('o').a, data.o.a);", { data: [{ o: { a: [1, 2] } }], next: '{{o}}' }),
    why: 'Object ghép thành JSON, Postman ghép thành [object Object]',
    ours: ({ requests }) => setBody(requests[1], '{"a":[1,2]}'),
  },
  {
    ...one('atob với base64 của JWT', "for (const s of ['Pz8_Pj4-', 'YWI', 'YWI=', 'YW I=', 'YWJj\\nZGVm', '']) { try { console.log(JSON.stringify(atob(s))); } catch (e) { console.log(s, e.name); } }"),
    newman: 'atob của Newman 6.2.3 bỏ qua ký tự sai mà không báo',
  },
  {
    ...one('giải mã JWT có chữ có dấu', ["const token = [Buffer.from('{}').toString('base64'), Buffer.from(JSON.stringify({ sub: 'Nguyễn Văn A?>~', exp: 1900000000 })).toString('base64').replace(/\\+/g, '-').replace(/\\//g, '_').replace(/=+$/, ''), 'x'].join('.');", "const part = token.split('.')[1];", "console.log(JSON.parse(Buffer.from(part, 'base64').toString()));", "try { console.log(JSON.parse(decodeURIComponent(escape(atob(part))))); } catch (e) { console.log(e.name); }", "console.log(JSON.parse(decodeURIComponent(atob(part.replace(/-/g, '+').replace(/_/g, '/')).split('').map((c) => '%' + ('00' + c.charCodeAt(0).toString(16)).slice(-2)).join(''))));"]),
    newman: 'atob của Newman 6.2.3 bỏ qua ký tự sai mà không báo',
  },
];
