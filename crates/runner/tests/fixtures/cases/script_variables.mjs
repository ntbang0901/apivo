// Variables of every scope changed by scripts across requests and iterations: what survives and with which type.
import { script } from '../helpers.mjs';

const get = (name, events, request = `__BASE__/${name}`) => ({
  name,
  event: Object.entries(events).map(([listen, code]) => script(listen, ...[code].flat())),
  request,
});
const scopes = "for (const scope of ['environment', 'collectionVariables', 'globals', 'variables'])";
const names = ['so', 'dung', 'rong', 'chuoi', 'mang', 'doi_tuong', 'khong', 'lon', 'nan', 'ngay'];

export default [
  {
    name: 'value types are kept into the next request, in every scope',
    collection: {
      item: [
        get('a', {
          prerequest: [
            "const values = { so: 1.5, dung: false, rong: '', chuoi: '1', mang: [1, { a: 2 }], doi_tuong: { b: [1] }, khong: null, lon: 12345678901234567890, nan: NaN, ngay: new Date(0) };",
            `${scopes} for (const [key, value] of Object.entries(values)) pm[scope].set(scope + '_' + key, value);`,
          ],
        }),
        get('b', { prerequest: `${scopes} console.log(scope, ${JSON.stringify(names)}.map((key) => pm[scope].get(scope + '_' + key)));` }),
      ],
    },
  },
  {
    name: 'local variables live to the end of the run, across iterations too',
    iterations: 2,
    collection: {
      item: [
        get('a', { prerequest: "console.log(pm.variables.get('tam'), pm.variables.has('tam')); pm.variables.set('tam', (pm.variables.get('tam') || 0) + 1);", test: 'console.log(pm.variables.toObject());' }, '__BASE__/a?tam={{tam}}'),
        get('b', { prerequest: "pm.variables.unset('tam');", test: "console.log(pm.variables.has('tam'));" }, '__BASE__/b?tam={{tam}}'),
        get('c', { test: "pm.variables.set('tam', 10);" }, '__BASE__/c?tam={{tam}}'),
      ],
    },
  },
  {
    name: 'locals shadow data, data shadows environment, then collection and globals; remove layer by layer',
    environment: { x: 'env' },
    globals: { x: 'glob' },
    data: [{ x: 'data' }, { y: 'dòng này không có x' }],
    collection: {
      variable: [{ key: 'x', value: 'col' }],
      item: [
        get(
          'a',
          {
            prerequest: [
              "pm.variables.set('x', 'tam'); console.log(pm.variables.get('x'), pm.iterationData.get('x'), pm.environment.get('x'), pm.collectionVariables.get('x'), pm.globals.get('x'));",
              "pm.variables.unset('x'); console.log(pm.variables.get('x'));",
            ],
          },
          '__BASE__/a?x={{x}}',
        ),
        get('b', { prerequest: "pm.environment.unset('x'); console.log(pm.variables.get('x'));", test: "pm.collectionVariables.unset('x'); console.log(pm.variables.get('x'));" }, '__BASE__/b?x={{x}}'),
        get('c', { prerequest: "pm.globals.unset('x'); console.log(pm.variables.get('x'), pm.variables.has('x'));" }, '__BASE__/c?x={{x}}'),
      ],
    },
  },
  {
    name: 'unset and clear only touch their scope; setting after clear works',
    environment: { a: 1, b: 'env' },
    globals: { a: 2, b: 'glob' },
    collection: {
      variable: [{ key: 'a', value: 3 }, { key: 'b', value: 'col' }],
      item: [
        get('a', { prerequest: "pm.environment.unset('a'); pm.collectionVariables.unset('a'); pm.environment.unset('khong_co'); console.log(pm.variables.get('a'));" }, '__BASE__/a?a={{a}}&b={{b}}'),
        get(
          'b',
          {
            prerequest: [
              "for (const scope of ['environment', 'collectionVariables', 'globals']) { console.log(pm.variables.get('b')); pm[scope].clear(); }",
              "console.log(pm.variables.get('b')); pm.environment.set('sau', 1);",
            ],
          },
          '__BASE__/b?a={{a}}&b={{b}}&sau={{sau}}',
        ),
      ],
    },
  },
  {
    name: 'a disabled variable: scripts do not see it, set adds a new one',
    environment: [{ key: 'e', value: 'cu', disabled: true }, { key: 'b', value: 1 }],
    globals: [{ key: 'g', value: 'cu', disabled: true }],
    collection: {
      variable: [{ key: 'c', value: 'cu', disabled: true }],
      item: [
        get(
          'a',
          {
            prerequest: [
              "console.log(pm.environment.get('e'), pm.environment.has('e'), pm.variables.get('g'));",
              "pm.environment.set('e', 'moi'); pm.collectionVariables.set('c', 'moi'); pm.globals.set('g', 'moi'); console.log(pm.environment.get('e'));",
            ],
          },
          '__BASE__/a?e={{e}}&c={{c}}&g={{g}}',
        ),
      ],
    },
  },
  {
    name: 'nested variables: get returns the raw text, replaceIn resolves fully with the just set values',
    environment: { base: '__BASE__', url: 'x-{{ten}}.vn', ten: 'uat' },
    globals: { chung: 'g' },
    collection: {
      item: [
        get(
          'a',
          {
            prerequest: [
              "console.log(pm.environment.get('url'), pm.variables.replaceIn('{{url}}/{{thieu}}'), pm.environment.replaceIn('{{ten}}-{{chung}}'));",
              "pm.environment.set('ten', 'dev'); console.log(pm.variables.replaceIn('{{url}}'));",
            ],
          },
          '{{base}}/{{ten}}?u={{url}}',
        ),
      ],
    },
  },
];
