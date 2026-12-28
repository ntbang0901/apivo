// Scripts fill fields into a body the user left empty.
import { script } from '../helpers.mjs';

const edit = (name, body, ...lines) => ({ name, event: [script('prerequest', ...lines)], request: { method: 'POST', url: '__BASE__/a', body } });
const add = (mode) => `pm.request.body.${mode}.add({ key: 'a', value: '1' });`;

export default [
  {
    name: 'add fields to an empty list and to a body without a list',
    collection: {
      item: ['urlencoded', 'formdata'].flatMap((mode) => [
        edit(`${mode} rỗng`, { mode, [mode]: [] }, add(mode)),
        edit(`${mode} thiếu`, { mode }, add(mode)),
      ]),
    },
  },
  {
    name: 'body: null in the collection can still be updated',
    collection: { item: [edit('A', null, "console.log(typeof pm.request.body, pm.request.body.isEmpty()); pm.request.body.update({ mode: 'raw', raw: 'x' });")] },
  },
  {
    name: 'unusual request shapes',
    collection: {
      item: [
        {
          name: 'A',
          event: [
            script(
              'prerequest',
              "console.log(pm.request.headers.get('X-Thieu'), Object.keys(pm.request).includes('to'), pm.request.url.getRemote(true), request.data);",
              'try { pm.request.body.update(undefined); } catch (error) { console.log(error.name); }',
            ),
            script('test', "console.log(pm.request.headers.get('X-Thieu'), Object.keys(pm.response).includes('to'));"),
          ],
          request: { method: 'POST', url: 'http://127.0.0.1/a', header: [{ key: 'X-Thieu' }], body: { mode: 'raw', raw: '' } },
        },
      ],
    },
  },
];
