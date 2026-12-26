// Không có response: mã lỗi nào, script sau có chạy không, request kế tiếp là request nào.
import { script } from '../helpers.mjs';

const after = script('test', "pm.test('script sau có chạy', () => {});", 'console.log(pm.info.requestName, pm.response.code);');
const get = (name, url, own) => ({ name, request: { method: 'GET', url, ...own } });
const replies = { '/b': { body: 'xong' }, '/c': { body: 'xong' } };
const run = (...item) => ({ replies, collection: { event: [after], item: [...item, get('cuối', '__BASE__/c')] } });
const jump = script('test', "pm.execution.setNextRequest('cuối');");
const badPort = 'URL không hợp lệ: cổng phải là số từ 0 đến 65535. Nếu mật khẩu trong URL có ký tự / ? # @ thì viết thành %2F %3F %23 %40';
/** URL hỏng thì ta biết ngay trước khi gửi và nói rõ chỗ sai. Mọi thứ khác phải giống một request gửi hỏng. */
const why = 'Chỉ khác cách gọi tên lỗi: Postman thử gửi rồi mới có mã của Node, hoặc không có mã nào';
const reasons =
  (...texts) =>
  ({ networkErrors }) =>
    texts.forEach((text, at) => {
      networkErrors[at].code = text;
    });

export default [
  {
    name: 'URL trống hoặc sai cổng thì script sau vẫn chạy',
    why,
    ours: reasons('URL trống', badPort),
    ...run(get('A', ''), get('B', 'http://127.0.0.1:99999/x')),
  },
  {
    name: 'URL sai cổng thì setNextRequest trong script sau vẫn có hiệu lực',
    why,
    ours: reasons(badPort),
    replies,
    collection: { item: [{ ...get('A', 'http://127.0.0.1:99999/x'), event: [jump] }, get('B', '__BASE__/b'), get('cuối', '__BASE__/c')] },
  },
];
