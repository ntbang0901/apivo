const script = (listen, ...exec) => ({ listen, script: { exec } });
const post = (body) => ({
  line: 'POST /a HTTP/1.1',
  headers: [
    ['Content-Type', 'text/plain'], ['Accept', '*/*'], ['Cache-Control', 'no-cache'], ['Host', '127.0.0.1:4242'],
    ['Accept-Encoding', 'gzip, deflate, br'], ['Connection', 'keep-alive'], ['Content-Length', String(body.length)],
  ],
  body,
});

export default [
  {
    name: 'phạm vi hẹp hơn thắng, vòng lặp sau dùng dòng dữ liệu sau',
    environment: { a: 'env', b: 'env', 'có dấu': 'ổ' },
    globals: [{ key: 'a', value: 'glob' }, { key: 'c', value: 'glob' }, { key: 'd', value: 'tắt', disabled: true }],
    data: [{ b: 'dòng 1' }, { b: 2, c: 'dòng 2' }],
    collection: {
      variable: [{ key: 'a', value: 'col' }, { key: 'c', value: 'col' }, { key: 'd', value: 'col' }],
      item: [
        {
          name: 'A',
          event: [script('prerequest', "pm.variables.set('e', pm.info.iteration);"), script('test', "console.log(pm.variables.toObject());")],
          request: { method: 'GET', url: '__BASE__/{{a}}/{{b}}/{{c}}/{{d}}/{{e}}/{{có dấu}}?none={{khai_bao}}' },
        },
      ],
    },
  },
  {
    name: 'script sửa biến ở mọi phạm vi rồi request sau dùng',
    environment: { base: '__BASE__' },
    collection: {
      variable: [{ key: 'v', value: 1 }],
      item: [
        {
          name: 'A',
          event: [
            script('prerequest', "pm.environment.set('x', 'từ script'); pm.collectionVariables.set('v', 1.5); pm.globals.set('g', true);"),
            script('test', "pm.environment.unset('x'); pm.environment.set('x', pm.response.json().target); pm.test('có x', () => pm.expect(pm.environment.has('x')).to.be.true);"),
          ],
          request: '{{base}}/a?x={{x}}&v={{v}}&g={{g}}',
        },
        { name: 'B', request: { method: 'POST', url: '{{base}}/b', header: [{ key: 'X-X', value: '{{x}}' }], body: { mode: 'raw', raw: '{{v}} {{g}} {{x}}' } } },
      ],
    },
  },
  {
    name: 'giá trị không phải chữ được ghép vào request',
    environment: { none: null },
    data: [{ list: [1, 2.5, -3], nested: [1, [2, [3, null]], true], texts: ['a b', 'c,d', ''], off: false, zero: 0, small: 0.0000015, empty: [] }],
    collection: {
      item: [
        {
          name: 'A',
          event: [script('prerequest', "console.log(pm.variables.replaceIn('{{list}}|{{nested}}|{{texts}}|{{none}}|{{off}}|{{zero}}|{{small}}|{{empty}}'));")],
          request: {
            method: 'POST',
            url: '__BASE__/a?ids={{list}}&none={{none}}&off={{off}}',
            header: [{ key: 'X-None', value: '{{none}}' }, { key: 'X-Empty', value: '{{empty}}' }],
            body: { mode: 'raw', raw: '{"ids": [{{list}}], "nested": [{{nested}}], "texts": "{{texts}}", "none": {{none}}, "off": {{off}}, "zero": {{zero}}, "small": {{small}}}' },
          },
        },
      ],
    },
  },
  {
    name: 'object ra JSON',
    why: '"[object Object]" không dùng được vào việc gì',
    ours: { requests: [post('{"a":{"b":[1,null]}} [{"c":1},2]')], console: [['log', '{"b":[1,null]}']] },
    environment: { a: { b: [1, null] }, list: [{ c: 1 }, 2] },
    collection: {
      item: [{
        name: 'A',
        event: [script('prerequest', "console.log(pm.variables.replaceIn('{{a}}'));")],
        request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '{"a":{{a}}} {{list}}' } },
      }],
    },
  },
  {
    name: 'biến không có value được ghép thành chuỗi rỗng',
    why: 's1post coi biến chưa có giá trị là biến rỗng, nên script đọc ra "" thay vì undefined',
    ours: {
      console: [['log', '', true, '[][][]']],
      environment: [{ key: 'x', value: '' }],
      globals: [{ key: 'z', value: '' }],
      collection: [{ key: 'y', value: '' }],
    },
    environment: [{ key: 'x' }],
    globals: [{ key: 'z' }],
    collection: {
      variable: [{ key: 'y' }],
      item: [{
        name: 'A',
        event: [script('prerequest', "console.log(pm.environment.get('x'), pm.environment.has('x'), pm.variables.replaceIn('[{{x}}][{{y}}][{{z}}]'));")],
        request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '[{{x}}][{{y}}][{{z}}]' } },
      }],
    },
  },
  {
    name: 'null trong một dòng dữ liệu cũng là null',
    why: 'Postman để nguyên {{x}} trong request, trong khi replaceIn và các phạm vi khác đều cho null',
    ours: { requests: [post('{"x": null}')] },
    data: [{ x: null }],
    collection: {
      item: [{
        name: 'A',
        event: [script('prerequest', "console.log(pm.variables.replaceIn('{{x}}'));")],
        request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '{"x": {{x}}}' } },
      }],
    },
  },
];
