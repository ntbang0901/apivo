// Method nào gửi body, method nào không, và khi body trống hay bị tắt.
const url = '__BASE__/a';
const raw = { mode: 'raw', raw: 'x=1' };
const send = (methods, body, more) => ({ item: methods.map((method) => ({ name: String(method), ...more, request: { method, url, ...(body && { body }) } })) });
const post = (...bodies) => ({ item: bodies.map((body, at) => ({ name: `${at + 1}`, request: { method: 'POST', url, body } })) });
const pair = [{ key: 'a', value: '1' }];

export default [
  { name: 'GET, HEAD và vài method khác không gửi body', collection: send(['GET', 'HEAD', 'COPY', 'PURGE', 'UNLOCK', 'get'], raw) },
  { name: 'DELETE, OPTIONS và method lạ vẫn gửi body', collection: send(['PUT', 'PATCH', 'DELETE', 'OPTIONS', 'LINK', 'PROPFIND', 'LOCK', 'VIEW', 'FOO', 'M-SEARCH'], raw) },
  { name: 'không body: method nào có Content-Length 0', collection: send(['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS', 'TRACE', 'PURGE', 'FOO']) },
  { name: 'method viết thường, viết lẫn, thiếu, null', collection: send(['post', 'Patch', 'delete', null, undefined], raw) },
  { name: 'disableBodyPruning giữ body của GET và HEAD', collection: send(['GET', 'HEAD', 'POST'], raw, { protocolProfileBehavior: { disableBodyPruning: true } }) },
  {
    name: 'disableBodyPruning đặt ở folder, với các kiểu body khác',
    collection: {
      item: [
        {
          name: 'F',
          protocolProfileBehavior: { disableBodyPruning: true },
          item: [
            { mode: 'urlencoded', urlencoded: pair },
            { mode: 'formdata', formdata: pair },
            { mode: 'graphql', graphql: { query: '{a}' } },
          ].map((body) => ({ name: body.mode, request: { method: 'GET', url, body } })),
        },
      ],
    },
  },
  {
    name: 'disableBodyPruning bật ở collection, tắt lại ở request',
    collection: { protocolProfileBehavior: { disableBodyPruning: true }, ...send(['GET'], raw, { protocolProfileBehavior: { disableBodyPruning: false } }) },
  },
  {
    name: 'GET bỏ body nhưng giữ Content-Type gõ tay',
    collection: { item: [{ name: 'A', request: { method: 'GET', url, header: [{ key: 'Content-Type', value: 'application/json' }], body: { mode: 'raw', raw: '{}', options: { raw: { language: 'json' } } } } }] },
  },
  {
    name: 'body null, rỗng, thiếu mode, thiếu nội dung, bị tắt',
    collection: post(null, {}, { mode: 'raw' }, { mode: 'urlencoded' }, { mode: 'formdata' }, { mode: 'file' }, { mode: 'none' }, { ...raw, disabled: true }, { mode: 'urlencoded', urlencoded: pair, disabled: true }, { ...raw, disabled: false }),
  },
  {
    name: 'chỉ gửi kiểu body đang chọn khi các kiểu khác còn dữ liệu',
    collection: post(
      { mode: 'raw', raw: 'x', urlencoded: pair, formdata: pair, graphql: { query: '{a}' } },
      { mode: 'urlencoded', raw: 'x', urlencoded: pair, options: { raw: { language: 'json' } } },
      { mode: 'graphql', graphql: { query: '{a}' }, raw: 'x', options: { raw: { language: 'text' } } },
    ),
  },
];
