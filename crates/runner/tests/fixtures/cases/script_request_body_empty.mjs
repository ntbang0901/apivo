// Pre-request scripts edit the body: in place, replaced, another mode, added to a bodyless request.
import { script } from '../helpers.mjs';

const edit = (name, code, body, header) => ({
  name,
  event: [script('prerequest', ...[code].flat())],
  request: { method: 'POST', url: '__BASE__/a', ...(header && { header }), ...(body && { body }) },
});
const raw = (text, language) => ({ mode: 'raw', raw: text, ...(language && { options: { raw: { language } } }) });

export default [
  {
    name: 'assigning null or an empty string to body sends none',
    collection: { item: [edit('null', 'pm.request.body = null;', raw('có')), edit('rỗng', "pm.request.body = '';", raw('có'))] },
  },
];
