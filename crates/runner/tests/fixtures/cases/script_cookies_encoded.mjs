// pm.cookies and pm.cookies.jar() across requests: what is seen, changed and sent next.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: `{{base}}/${name}` });
const after = (...lines) => script('test', ...lines);
const set = (...values) => ({ headers: values.map((value) => ['Set-Cookie', value]), body: '' });
const environment = { base: '__BASE__' };

export default [
  {
    name: 'values with special characters: value is encoded, get is the original',
    environment,
    collection: {
      item: [
        get(
          'login',
          after(
            "console.log(pm.cookies.get('sid'), pm.cookies.one('sid').value, postman.getResponseCookie('sid').value, pm.cookies.toString());",
            "pm.variables.set('sid', pm.cookies.one('sid').value);",
          ),
        ),
        { name: 'b', request: '{{base}}/b?sid={{sid}}' },
      ],
    },
    replies: { '/login': set('sid=ab+cd/ef==; Path=/') },
  },
  {
    name: 'setting a cookie back from its toString',
    environment,
    collection: {
      item: [
        get('login', after("const text = pm.cookies.one('sid').toString(); console.log(text); pm.cookies.jar().set(pm.environment.get('base'), text.replace('sid=1', 'sid=2'), () => {});")),
        get('b'),
      ],
    },
    replies: { '/login': set('sid=1; Path=/; HttpOnly') },
  },
];
