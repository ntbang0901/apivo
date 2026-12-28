// The text functions of url, query and body, and path variable substitution. Signing scripts hash these strings.
import { script } from '../helpers.mjs';

const show = (code) => `console.log(${code});`;
const one = (name, request, ...lines) => ({ name, collection: { item: [{ name: 'A', event: [script('prerequest', ...lines)], request }] } });
const path = (name, segment, variable) =>
  one(name, { method: 'GET', url: { raw: `__BASE__/${segment}/b`, host: ['__BASE__'], path: [segment, 'b'], variable } }, show('pm.request.url.getPath(), pm.request.url.toString()'));

export default [
  one(
    '&, # and = in query names and values',
    {
      method: 'GET',
      url: { raw: '__BASE__/a', host: ['__BASE__'], path: ['a'], query: [{ key: 'ten', value: 'a&b=c#d' }, { key: 'k=1&2#', value: 'x=y %26' }] },
    },
    show('pm.request.url.toString(), pm.request.url.getQueryString(), pm.request.url.getPathWithQuery()'),
    show('pm.request.url.query.toString(), pm.request.url.query.idx(0).toString(), pm.request.url.query.get("ten")'),
    "const { QueryParam } = require('postman-collection');",
    show("QueryParam.unparse([{ key: '{{a&=#}}', value: '{{b&=#}}&' }, { key: 'x', value: null }])"),
  ),
  one(
    '& and = in urlencoded bodies',
    { method: 'POST', url: '__BASE__/a', body: { mode: 'urlencoded', urlencoded: [{ key: 'ten', value: 'a&b=c#d' }, { key: 'k=1&2#', value: 'x=y' }] } },
    show('pm.request.body.toString(), pm.request.body.urlencoded.toString()'),
  ),
  path('path variable with an extension', ':id.json', [{ key: 'id', value: '7' }]),
  path('a disabled path variable', ':id', [{ key: 'id', value: '1', disabled: true }]),
  path('an empty path variable', ':id', [{ key: 'id', value: '' }]),
  path('repeated path variables', ':id', [{ key: 'id', value: '1' }, { key: 'id', value: '2' }]),
  path('an undeclared path variable', ':id', []),
  {
    name: 'empty password in the URL, and JSON body comments are not sent',
    collection: {
      item: [
        {
          name: 'a',
          event: [
            script('prerequest', "const { protocol, host, port } = new (require('postman-collection').Url)('__BASE__'); pm.request.url = `http://khoa:@${host.join('.')}:${port}/a`;"),
            script('test', 'console.log(pm.request.url.toString(), pm.request.body.raw);'),
          ],
          request: { method: 'GET', url: '__BASE__/a', body: { mode: 'raw', raw: '/* x */ {}', options: { raw: { language: 'json' } } } },
        },
      ],
    },
  },
  {
    name: 'a disabled body keeps its JSON comments',
    collection: {
      item: [
        {
          name: 'a',
          event: [script('test', 'console.log(pm.request.body.raw);')],
          request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '/* x */ {}', disabled: true, options: { raw: { language: 'json' } } } },
        },
      ],
    },
  },
];
