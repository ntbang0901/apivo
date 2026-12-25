// Host, Content-Length, Transfer-Encoding và những request phải bị từ chối trước khi gửi.
import { script } from '../helpers.mjs';

const url = '__BASE__/a';
const h = (key, value) => ({ key, value });
const get = (...header) => ({ item: [{ name: 'A', request: { method: 'GET', url, header } }] });
const raw = { mode: 'raw', raw: 'x=1' };
const hidden = (name, request) => ({ item: [{ name: 'A', protocolProfileBehavior: { disabledSystemHeaders: { [name]: true } }, request: { method: 'GET', url, ...request } }] });

export default [
  { name: 'header Host gõ tay để trống thì dùng tên máy trong URL', collection: get(h('Host', '')) },
  { name: 'giá trị header có ký tự điều khiển thì báo lỗi', collection: get(h('X-A', 'a\u0001b')) },
  { name: 'tắt header Host tự thêm', collection: hidden('host') },
  { name: 'tắt Content-Length tự thêm khi không có body', collection: hidden('content-length', { method: 'POST' }) },
  {
    name: 'Transfer-Encoding khác chunked vẫn kèm Content-Length',
    collection: { item: [{ name: 'A', request: { method: 'POST', url, header: [h('Transfer-Encoding', 'identity')], body: raw } }] },
  },
  {
    name: 'giao thức ws trong request HTTP thì báo lỗi',
    why: 'Lỗi này của Postman không có mã. Ta gắn mã để script và báo cáo phân biệt được với lỗi khác',
    ours: ({ networkErrors }) => {
      networkErrors[0].code = 'ERR_INVALID_PROTOCOL';
    },
    environment: { base: '__BASE__' },
    collection: { item: [{ name: 'A', event: [script('prerequest', "pm.environment.set('ws', pm.environment.get('base').replace('http', 'ws'));")], request: '{{ws}}/a' }] },
  },
];
