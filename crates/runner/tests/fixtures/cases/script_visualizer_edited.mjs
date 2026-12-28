// pm.visualizer: which template, data and options reach each request's view.
import { script } from '../helpers.mjs';

const get = (name, ...codes) => ({ name, event: codes.map((code) => script('test', code)), request: `__BASE__/${name}` });
const one = (name, ...codes) => ({ name, collection: { item: [get('a', ...codes)] } });

export default [
  {
    ...one('edit data after the call', "const shown = { a: 1 }; pm.visualizer.set('một', shown); shown.a = 2;"),
    why: 'The table shows the data at the time of pm.visualizer.set; Postman keeps the object itself, so later edits change the table',
    ours: ({ visualizers }) => { visualizers[0].data.a = 1; },
  },
];
