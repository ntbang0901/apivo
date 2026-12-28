// No response: which error code, whether the post-response script runs, which request is next.
import { script } from '../helpers.mjs';

const after = script('test', "pm.test('script sau có chạy', () => {});", 'console.log(pm.info.requestName, pm.response.code);');
const get = (name, url, own) => ({ name, request: { method: 'GET', url, ...own } });
const replies = { '/b': { body: 'xong' }, '/c': { body: 'xong' } };
const run = (...item) => ({ replies, collection: { event: [after], item: [...item, get('cuối', '__BASE__/c')] } });
const jump = script('test', "pm.execution.setNextRequest('cuối');");
const badPort = 'invalid URL: the port must be a number from 0 to 65535. If the password in the URL has / ? # @, write them as %2F %3F %23 %40';
/** A broken URL is known before sending and named. Everything else must behave like a failed send. */
const why = 'Only the error names differ: Postman tries to send before getting Node\'s code, or has none';
const reasons =
  (...texts) =>
  ({ networkErrors }) =>
    texts.forEach((text, at) => {
      networkErrors[at].code = text;
    });

export default [
  {
    name: 'with an empty URL or bad port the post-response script still runs',
    why,
    ours: reasons('the URL is empty', badPort),
    ...run(get('A', ''), get('B', 'http://127.0.0.1:99999/x')),
  },
  {
    name: 'with a bad port, setNextRequest in the post-response script still applies',
    why,
    ours: reasons(badPort),
    replies,
    collection: { item: [{ ...get('A', 'http://127.0.0.1:99999/x'), event: [jump] }, get('B', '__BASE__/b'), get('cuối', '__BASE__/c')] },
  },
];
