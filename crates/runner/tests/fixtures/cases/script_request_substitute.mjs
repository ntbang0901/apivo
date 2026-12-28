// Substitution in SDK objects: signing scripts take url, body and headers substituted, then hash.
import { script } from '../helpers.mjs';

const environment = { host: 'may.test', a: 'giá trị', b: '{{a}}!' };
const request = {
  method: 'POST',
  url: {
    raw: 'http://{{host}}/{{a}}/:id?q={{b}}&tat={{a}}#{{a}}',
    protocol: 'http',
    host: ['{{host}}'],
    path: ['{{a}}', ':id'],
    query: [{ key: 'q', value: '{{b}}' }, { key: 'tat', value: '{{a}}', disabled: true }],
    hash: '{{a}}',
    variable: [{ key: 'id', value: '{{a}}' }],
  },
  header: [{ key: 'X-A', value: '{{a}}' }],
  body: { mode: 'raw', raw: '{"v":"{{b}}"}' },
};
// Only check the result in the script, send nothing.
const one = (name, ...lines) => ({ name, environment, collection: { item: [{ name: 'A', event: [script('prerequest', ...lines, 'pm.execution.skipRequest();')], request }] } });
const show = (code) => `console.log(${code});`;

export default [
  one(
    'values.substitute with a url: the result is still a url',
    'const url = pm.environment.values.substitute(pm.request.url, null, false);',
    show('url.toString(), url.getPath(), url.getQueryString(), url.query.get("q"), url.query.count()'),
    show('pm.request.url.toString()'),
  ),
  one(
    'replaceIn with url, body, header list and the whole request',
    show('pm.variables.replaceIn(pm.request.url).toString()'),
    'const body = pm.variables.replaceIn(pm.request.body);',
    show('body.toString(), body.isEmpty(), pm.request.body.toString()'),
    show('pm.variables.replaceIn(pm.request.headers).toString(), pm.request.headers.get("X-A")'),
    'const all = pm.variables.replaceIn(pm.request);',
    show('all.url.getPathWithQuery(), all.body.raw, all.headers.toObject(), all.method, pm.request.body.raw'),
  ),
  one(
    'Property.replaceSubstitutionsIn with SDK objects',
    "const { Property } = require('postman-collection');",
    show("Property.replaceSubstitutionsIn(pm.request.url, [pm.environment.values]).toString()"),
    show("Property.replaceSubstitutionsIn(pm.request.headers.idx(0), [pm.environment.values]).toString(), pm.request.headers.idx(0).toString()"),
  ),
  one(
    'replaceIn with a plain object: nested parts are edited in place',
    "const mau = { a: '{{a}}', trong: { b: '{{b}}' }, list: ['{{a}}', { c: '{{b}}' }], ngay: new Date(0), so: 1 };",
    show('pm.variables.replaceIn(mau)'),
    show('mau'),
  ),
  one(
    'replaceIn with deeply chained variables and a variable set to undefined',
    'for (let i = 0; i < 30; i += 1) pm.variables.set(`t${i}`, `${i}.{{t${i + 1}}}`);',
    show("pm.variables.replaceIn('{{t0}}')"),
    "pm.variables.set('trong', undefined);",
    show("pm.variables.replaceIn('[{{trong}}] [{{chua-co}}]')"),
  ),
];
