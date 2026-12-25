// pm.test và pm.expect trên response thật: thứ tự, tên, chỉ số, bất đồng bộ, và câu báo lỗi người dùng đọc được.
import { script } from '../helpers.mjs';

const after = (...lines) => script('test', ...lines);
const one = (name, lines, more = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [after(...lines)], request: '__BASE__/a' }, { name: 'b', event: [after("pm.test('request sau', () => {});")], request: '__BASE__/b' }] },
  replies: { '/a': { headers: [['Content-Type', 'application/json'], ['X-Id', '7']], body: '{"id":7,"name":"Hoa","tags":["a","b"],"nested":{"x":null}}' } },
  ...more,
});
/** Mỗi dòng là một pm.test có tên là chính nó. */
const each = (...codes) => codes.map((code) => `pm.test(${JSON.stringify(code)}, () => { ${code}; });`);
const wait = 'const wait = (value) => new Promise((resolve) => setTimeout(() => resolve(value), 5));';
const never = { name: 'TimeoutError', message: 'test không bao giờ xong: hàm done() không được gọi, hoặc Promise không kết thúc' };

export default [
  one('tên trùng, tên rỗng, không có hàm, skip, index', [
    "pm.test('trùng', () => {});",
    "pm.test('trùng', () => pm.expect(1).to.equal(2));",
    "pm.test.skip('bỏ', () => { throw new Error('không chạy'); });",
    'console.log(pm.test.index());',
    "pm.test('', () => {});",
    "pm.test('không có hàm');",
    "pm.test('nối', () => {}).test('tiếp', () => { throw new TypeError('hỏng'); });",
    'console.log(pm.test.index());',
  ]),
  one('lỗi trong pm.test không dừng script, lỗi ở ngoài thì dừng', [
    "pm.test('chuỗi', () => { throw 'abc'; });",
    "pm.test('object', () => { throw { message: 'm', name: 'N' }; });",
    "pm.test('lỗi riêng', () => { class Riêng extends Error { name = 'Riêng'; } throw new Riêng('của tôi'); });",
    "pm.test('JSON sai', () => JSON.parse('không phải json'));",
    "for (const [at, name] of ['x', 'y', 'z'].entries()) pm.test('phần tử ' + name, () => pm.expect(at).to.be.below(2));",
    'pm.expect(pm.response.code).to.equal(404);',
    "pm.test('không tới đây', () => {});",
  ]),
  one('câu báo lỗi của pm.expect', each(
    'pm.expect(pm.response.json().absent).to.eql("x")',
    'pm.expect(pm.response.json()).to.have.nested.property("nested.x", 1)',
    'pm.expect(pm.response.json().tags).to.include("c")',
    'pm.expect(pm.response.json().tags).to.have.lengthOf(3)',
    'pm.expect(pm.response.json().tags).to.be.an("array").that.is.empty',
    'pm.expect(pm.response.json().id).to.be.a("string")',
    'pm.expect(pm.response.json()).to.have.all.keys("id", "name")',
    'pm.expect(pm.response.json()).to.deep.equal({ id: 7 })',
    'pm.expect(pm.response.json()).to.not.have.property("id")',
    'pm.expect(pm.response.code).to.be.oneOf([201, 202])',
    'pm.expect(pm.response.code, "mã trả về").to.equal(201)',
    'pm.expect(pm.response.text()).to.match(/không có/)',
    'pm.expect(pm.response.json().id).to.be.a("number").and.to.be.above(5).and.below(6)',
    'pm.expect.fail("tự báo hỏng")',
  )),
  one('câu báo lỗi của pm.response.to', each(
    'pm.response.to.have.status(201)',
    'pm.response.to.have.status("Created")',
    'pm.response.to.have.header("x-none")',
    'pm.response.to.have.header("X-Id", "8")',
    'pm.response.to.not.have.header("X-Id")',
    'pm.response.to.have.body("khác")',
    'pm.response.to.have.body(/zzz/)',
    'pm.response.to.have.jsonBody("nested.y")',
    'pm.response.to.have.jsonBody("id", 8)',
    'pm.response.to.have.jsonSchema({ type: "object", required: ["email"], properties: { id: { type: "string" } } })',
    'pm.response.to.be.error',
    'pm.response.to.be.notFound',
    'pm.response.to.not.be.withBody',
    'pm.response.to.be.html',
  )),
  one('test trong setTimeout và trong callback của pm.sendRequest vẫn thuộc request này', [
    "pm.test('ngoài', () => {});",
    "setTimeout(() => { pm.test('trong timer', () => pm.expect(1).to.equal(2)); pm.sendRequest('__BASE__/x', (error, response) => pm.test('trong callback', () => pm.expect(response.code).to.equal(200))); }, 5);",
  ]),
  one('done: gọi sau timer, gọi với lỗi, ném lỗi trước khi gọi', [
    "pm.test('ném trước', (done) => { throw new Error('ném'); });",
    "pm.test('sau timer', (done) => { setTimeout(() => { pm.expect(1).to.equal(1); done(); }, 5); });",
    "pm.test('có lỗi', (done) => { setTimeout(() => done(new Error('báo hỏng')), 15); });",
  ]),
  {
    ...one('sau await ở ngoài cùng vẫn test được', [wait, "const value = await wait('chờ');", "pm.test('sau await', () => pm.expect(value).to.equal('chờ'));"]),
    newman: 'Newman 6.2.3 không cho await ở ngoài cùng của script',
  },
  one('test trả về Promise: chờ xong mới tính', [
    wait,
    "pm.test('async đạt', async () => { pm.expect(await wait(1)).to.equal(1); });",
    "pm.test('async hỏng', async () => { pm.expect(await wait(1)).to.equal(2); });",
    "pm.test('then hỏng', () => wait(1).then((value) => pm.expect(value).to.equal(2)));",
  ], {
    newman: 'Newman 6.2.3 thoát ngay khi có Promise bị từ chối',
    why: 'Postman tính là đạt ngay khi hàm trả về, lỗi xảy ra sau đó không làm test hỏng',
    ours: (expected) => {
      const error = { name: 'AssertionError', message: 'expected 1 to equal 2' };
      for (const at of [1, 2]) Object.assign(expected.tests[at], { status: 'failed', error });
      expected.scriptErrors = [];
    },
  }),
  one('test không bao giờ xong', ["pm.test('quên done', (done) => {});", "pm.test('Promise treo', () => new Promise(() => {}));", "pm.test('sau', () => {});"], {
    why: 'Postman bỏ mất test quên gọi done() và tính Promise treo là đạt, nên không ai biết test chưa chạy xong',
    ours: ({ tests }) => {
      tests.unshift({ item: '0 a', name: 'quên done', status: 'failed', error: never });
      Object.assign(tests[1], { status: 'failed', error: never });
    },
  }),
  one('done gọi hai lần chỉ tính một', ["pm.test('hai lần', (done) => { done(); done(new Error('lần hai')); });"], {
    why: 'Postman báo cùng một test hai lần',
    ours: ({ tests }) => tests.splice(1, 1),
  }),
  one('test dùng done() giữ chỗ theo lúc gọi, test lồng nhau xếp theo lúc xong', [
    "pm.test('chậm', (done) => { setTimeout(done, 5); });",
    "pm.test('ngoài', () => { pm.test('trong', () => {}); });",
    "pm.test('cuối', () => {});",
  ], {
    why: 'Postman xếp test dùng done() theo lúc xong nên thứ tự đổi giữa các lần chạy',
    ours: ({ tests }) => {
      const order = ['chậm', 'trong', 'ngoài', 'cuối'];
      tests.sort((a, b) => (a.item + b.item === '0 a0 a' ? order.indexOf(a.name) - order.indexOf(b.name) : 0));
    },
  }),
  one('jsonBody nhận object thì luôn đạt, có cảnh báo', ["pm.test('sai mà vẫn đạt', () => pm.response.to.have.jsonBody({ id: 8 }));"], {
    why: 'Giữ kết quả giống Postman nhưng nói ra để người dùng biết phép kiểm tra không có tác dụng',
    ours: ({ console }) => {
      console.push(['warn', 'jsonBody(object) luôn đạt, giống Postman. Muốn so nội dung thì dùng pm.expect(pm.response.json()).to.eql(...).']);
    },
  }),
];
