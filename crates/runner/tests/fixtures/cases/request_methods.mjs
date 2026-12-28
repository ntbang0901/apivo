// Which methods send a body, which do not, and with an empty or disabled body.
const url = '__BASE__/a';
const raw = { mode: 'raw', raw: 'x=1' };
const send = (methods, body, more) => ({ item: methods.map((method) => ({ name: String(method), ...more, request: { method, url, ...(body && { body }) } })) });
const post = (...bodies) => ({ item: bodies.map((body, at) => ({ name: `${at + 1}`, request: { method: 'POST', url, body } })) });
const pair = [{ key: 'a', value: '1' }];

export default [
  { name: 'GET, HEAD and a few other methods send no body', collection: send(['GET', 'HEAD', 'COPY', 'PURGE', 'UNLOCK', 'get'], raw) },
  { name: 'DELETE, OPTIONS and unknown methods still send a body', collection: send(['PUT', 'PATCH', 'DELETE', 'OPTIONS', 'LINK', 'PROPFIND', 'LOCK', 'VIEW', 'FOO', 'M-SEARCH'], raw) },
  { name: 'no body: which methods get Content-Length 0', collection: send(['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS', 'TRACE', 'PURGE', 'FOO']) },
  { name: 'method in lowercase, mixed case, missing, null', collection: send(['post', 'Patch', 'delete', null, undefined], raw) },
  { name: 'disableBodyPruning keeps the body of GET and HEAD', collection: send(['GET', 'HEAD', 'POST'], raw, { protocolProfileBehavior: { disableBodyPruning: true } }) },
  {
    name: 'disableBodyPruning on a folder, with other body modes',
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
    name: 'disableBodyPruning on the collection, off again on the request',
    collection: { protocolProfileBehavior: { disableBodyPruning: true }, ...send(['GET'], raw, { protocolProfileBehavior: { disableBodyPruning: false } }) },
  },
  {
    name: 'GET drops the body but keeps a typed Content-Type',
    collection: { item: [{ name: 'A', request: { method: 'GET', url, header: [{ key: 'Content-Type', value: 'application/json' }], body: { mode: 'raw', raw: '{}', options: { raw: { language: 'json' } } } } }] },
  },
  {
    name: 'body null, empty, without mode, without content, disabled',
    collection: post(null, {}, { mode: 'raw' }, { mode: 'urlencoded' }, { mode: 'formdata' }, { mode: 'file' }, { mode: 'none' }, { ...raw, disabled: true }, { mode: 'urlencoded', urlencoded: pair, disabled: true }, { ...raw, disabled: false }),
  },
  {
    name: 'only the selected body mode is sent when others hold data',
    collection: post(
      { mode: 'raw', raw: 'x', urlencoded: pair, formdata: pair, graphql: { query: '{a}' } },
      { mode: 'urlencoded', raw: 'x', urlencoded: pair, options: { raw: { language: 'json' } } },
      { mode: 'graphql', graphql: { query: '{a}' }, raw: 'x', options: { raw: { language: 'text' } } },
    ),
  },
];
