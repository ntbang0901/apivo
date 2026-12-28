// pm.test and pm.expect on real responses: order, names, indexes, async, and the failure messages users read.
import { script } from '../helpers.mjs';

const after = (...lines) => script('test', ...lines);
const one = (name, lines, more = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [after(...lines)], request: '__BASE__/a' }, { name: 'b', event: [after("pm.test('request sau', () => {});")], request: '__BASE__/b' }] },
  replies: { '/a': { headers: [['Content-Type', 'application/json'], ['X-Id', '7']], body: '{"id":7,"name":"Hoa","tags":["a","b"],"nested":{"x":null}}' } },
  ...more,
});
/** Each line is a pm.test named after itself. */
const each = (...codes) => codes.map((code) => `pm.test(${JSON.stringify(code)}, () => { ${code}; });`);
const wait = 'const wait = (value) => new Promise((resolve) => setTimeout(() => resolve(value), 5));';
const never = { name: 'TimeoutError', message: 'test không bao giờ xong: hàm done() không được gọi, hoặc Promise không kết thúc' };

export default [
  one('repeated name, empty name, no function, skip, index', [
    "pm.test('trùng', () => {});",
    "pm.test('trùng', () => pm.expect(1).to.equal(2));",
    "pm.test.skip('bỏ', () => { throw new Error('không chạy'); });",
    'console.log(pm.test.index());',
    "pm.test('', () => {});",
    "pm.test('không có hàm');",
    "pm.test('nối', () => {}).test('tiếp', () => { throw new TypeError('hỏng'); });",
    'console.log(pm.test.index());',
  ]),
  one('an error in pm.test does not stop the script, one outside does', [
    "pm.test('chuỗi', () => { throw 'abc'; });",
    "pm.test('object', () => { throw { message: 'm', name: 'N' }; });",
    "pm.test('lỗi riêng', () => { class Riêng extends Error { name = 'Riêng'; } throw new Riêng('của tôi'); });",
    "pm.test('JSON sai', () => JSON.parse('không phải json'));",
    "for (const [at, name] of ['x', 'y', 'z'].entries()) pm.test('phần tử ' + name, () => pm.expect(at).to.be.below(2));",
    'pm.expect(pm.response.code).to.equal(404);',
    "pm.test('không tới đây', () => {});",
  ]),
  one('pm.expect failure messages', each(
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
  one('pm.response.to failure messages', each(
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
  one('tests inside setTimeout and pm.sendRequest callbacks still belong to this request', [
    "pm.test('ngoài', () => {});",
    "setTimeout(() => { pm.test('trong timer', () => pm.expect(1).to.equal(2)); pm.sendRequest('__BASE__/x', (error, response) => pm.test('trong callback', () => pm.expect(response.code).to.equal(200))); }, 5);",
  ]),
  one('done: called after a timer, with an error, or throwing before it', [
    "pm.test('ném trước', (done) => { throw new Error('ném'); });",
    "pm.test('sau timer', (done) => { setTimeout(() => { pm.expect(1).to.equal(1); done(); }, 5); });",
    "pm.test('có lỗi', (done) => { setTimeout(() => done(new Error('báo hỏng')), 15); });",
  ]),
  {
    ...one('tests still work after a top-level await', [wait, "const value = await wait('chờ');", "pm.test('sau await', () => pm.expect(value).to.equal('chờ'));"]),
    newman: 'Newman 6.2.3 does not allow top-level await in scripts',
  },
  one('a test returning a Promise is counted once it settles', [
    wait,
    "pm.test('async đạt', async () => { pm.expect(await wait(1)).to.equal(1); });",
    "pm.test('async hỏng', async () => { pm.expect(await wait(1)).to.equal(2); });",
    "pm.test('then hỏng', () => wait(1).then((value) => pm.expect(value).to.equal(2)));",
  ], {
    newman: 'Newman 6.2.3 exits as soon as a Promise is rejected',
    why: 'Postman passes it as soon as the function returns, so later errors do not fail it',
    ours: (expected) => {
      const error = { name: 'AssertionError', message: 'expected 1 to equal 2' };
      for (const at of [1, 2]) Object.assign(expected.tests[at], { status: 'failed', error });
      expected.scriptErrors = [];
    },
  }),
  one('a test that never finishes', ["pm.test('quên done', (done) => {});", "pm.test('Promise treo', () => new Promise(() => {}));", "pm.test('sau', () => {});"], {
    why: 'Postman drops tests that forget done() and passes hanging Promises, so nobody knows they did not finish',
    ours: ({ tests }) => {
      tests.unshift({ item: '0 a', name: 'quên done', status: 'failed', error: never });
      Object.assign(tests[1], { status: 'failed', error: never });
    },
  }),
  one('done called twice counts once', ["pm.test('hai lần', (done) => { done(); done(new Error('lần hai')); });"], {
    why: 'Postman reports one test twice',
    ours: ({ tests }) => tests.splice(1, 1),
  }),
  one('tests using done() keep their place by call order, nested ones by finish order', [
    "pm.test('chậm', (done) => { setTimeout(done, 5); });",
    "pm.test('ngoài', () => { pm.test('trong', () => {}); });",
    "pm.test('cuối', () => {});",
  ], {
    why: 'Postman orders done() tests by finish time, so order changes between runs',
    ours: ({ tests }) => {
      const order = ['chậm', 'trong', 'ngoài', 'cuối'];
      tests.sort((a, b) => (a.item + b.item === '0 a0 a' ? order.indexOf(a.name) - order.indexOf(b.name) : 0));
    },
  }),
  one('jsonBody given an object always passes, with a warning', ["pm.test('sai mà vẫn đạt', () => pm.response.to.have.jsonBody({ id: 8 }));"], {
    why: 'Keeps Postman\'s result but says so, since the assertion does nothing',
    ours: ({ console }) => {
      console.push(['warn', 'jsonBody(object) luôn đạt, giống Postman. Muốn so nội dung thì dùng pm.expect(pm.response.json()).to.eql(...).']);
    },
  }),
];
