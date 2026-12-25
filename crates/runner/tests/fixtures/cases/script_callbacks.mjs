// Lỗi và việc còn dở sau khi thân script đã chạy xong: thứ gì vẫn chạy tiếp, thứ gì được tính.
import { script } from '../helpers.mjs';

const one = (name, listen, exec, { items = [], request = '__BASE__/a', ...rest } = {}) => ({ name, ...rest, collection: { item: [{ name: 'A', event: [script(listen, ...[exec].flat())], request }, ...items] } });
const show = (...names) => ({ name: 'B', event: [script('prerequest', "console.log('B', " + names.map((n) => "pm.environment.get('" + n + "')").join(', ') + ');')], request: '__BASE__/b' });
const json = (body) => ({ headers: [['Content-Type', 'application/json']], body });
const never = 'test không bao giờ xong: hàm done() không được gọi, hoặc Promise không kết thúc';

export default [
  one('ném lỗi ở ngoài cùng khi còn timer đang chờ', 'test', "pm.test('trước', () => {}); setTimeout(() => { console.log('timer'); pm.environment.set('muon', 1); pm.test('trong timer', () => {}); }, 20); pm.environment.set('som', 1); throw new Error('giữa chừng');", { items: [show('som', 'muon')] }),
  one('ném lỗi ở ngoài cùng khi còn request con đang bay', 'test', "pm.sendRequest('__BASE__/x', (e, r) => { console.log('xong', r.code); pm.environment.set('muon', r.code); pm.test('trong callback', () => {}); }); throw new Error('giữa chừng');", { items: [show('muon')] }),
  {
    ...one('nhiều lỗi nối tiếp', 'test', "setTimeout(() => { throw new Error('một'); }, 10); setTimeout(() => { throw new TypeError('hai'); }, 40); setTimeout(() => { console.log('ba'); pm.test('sau hai lỗi', () => {}); pm.environment.set('x', 'còn'); }, 70); throw new RangeError('không');", { items: [show('x')] }),
    why: 'Một script chỉ có một lỗi, các lỗi sau in ra console kèm chỗ xảy ra',
    ours: ({ scriptErrors, console }) => {
      scriptErrors.splice(1);
      console.unshift(['error', 'Error: một\n    at A/test:1:30'], ['error', 'TypeError: hai\n    at A/test:1:83']);
    },
  },
  {
    ...one('ném thứ không phải Error ở ngoài cùng', 'test', "pm.test('a', () => {}); throw 'chỉ là chữ';", { items: [{ name: 'B', event: [script('test', "throw { code: 5, message: 'có message' };")], request: '__BASE__/b' }, { name: 'C', event: [script('test', 'throw null;')], request: '__BASE__/c' }, { name: 'D', event: [script('test', 'throw 5;')], request: '__BASE__/d' }, { name: 'E', event: [script('test', 'throw undefined;')], request: '__BASE__/e' }, { name: 'F', event: [script('test', 'throw { a: 1 };')], request: '__BASE__/f' }] }),
    why: 'Postman coi throw null và throw undefined như không có lỗi',
    ours: ({ scriptErrors }) => {
      scriptErrors.splice(2, 0, { item: '0 C', name: 'Error', message: 'null' });
      scriptErrors.splice(4, 0, { item: '0 E', name: 'Error', message: 'undefined' });
    },
  },
  {
    ...one('ném thứ không phải Error trong pm.test', 'test', "pm.test('chữ', () => { throw 'chỉ là chữ'; }); pm.test('null', () => { throw null; }); pm.test('object', () => { throw { message: 'm', name: 'N' }; }); pm.test('số', () => { throw 5; }); console.log('còn chạy');"),
    newman: 'Newman 6.2.3 tính throw null trong pm.test là đạt',
    why: 'Postman báo test hỏng mà không kèm lỗi nào',
    ours: ({ tests }) => {
      tests[1].error = { name: 'Error', message: 'null' };
    },
  },
  {
    ...one('kiểm trong callback của pm.sendRequest lồng trong pm.test, kiểm hỏng', 'test', "pm.test('bất đồng bộ', (done) => { pm.sendRequest('__BASE__/x', (e, r) => { pm.expect(r.code).to.eql(500); done(); }); }); pm.test('sau', () => {});", { items: [show('x')] }),
    newman: 'Newman 6.2.3 báo lỗi của lần gọi callback đầu, runtime mới báo lỗi của lần gọi thứ hai',
    why: 'Hàm ném lỗi thì Postman gọi nó lần nữa với chính lỗi đó, nên lỗi báo ra là của lần gọi thứ hai. Test quên gọi done thì mất hẳn khỏi kết quả',
    ours: (expected) => {
      expected.tests.unshift({ item: '0 A', name: 'bất đồng bộ', status: 'failed', error: { name: 'TimeoutError', message: never } });
      expected.scriptErrors = [{ item: '0 A', name: 'AssertionError', message: 'expected 200 to deeply equal 500' }];
    },
  },
  one('kiểm trong callback có bắt lỗi rồi done(err)', 'test', "pm.test('bất đồng bộ', (done) => { pm.sendRequest('__BASE__/x', (e, r) => { try { pm.expect(r.code).to.eql(500); done(); } catch (error) { done(error); } }); });"),
  {
    ...one('kiểm trong callback không có done', 'test', "pm.test('không chờ', () => { pm.sendRequest('__BASE__/x', (e, r) => { pm.expect(r.code).to.eql(500); }); }); console.log('hết script');"),
    newman: 'Newman 6.2.3 báo lỗi của lần gọi callback đầu, runtime mới báo lỗi của lần gọi thứ hai',
    why: 'Hàm ném lỗi thì Postman gọi nó lần nữa với chính lỗi đó, nên lỗi báo ra là của lần gọi thứ hai',
    ours: (expected) => {
      expected.scriptErrors = [{ item: '0 A', name: 'AssertionError', message: 'expected 200 to deeply equal 500' }];
    },
  },
  one('setNextRequest trong timer muộn', 'test', "setTimeout(() => { pm.execution.setNextRequest('C'); console.log('đặt'); }, 20);", { items: [{ name: 'B', request: '__BASE__/b' }, { name: 'C', request: '__BASE__/c' }] }),
  one('setNextRequest rồi ném lỗi', 'test', "pm.execution.setNextRequest('C'); throw new Error('sau khi đặt');", { items: [{ name: 'B', request: '__BASE__/b' }, { name: 'C', request: '__BASE__/c' }] }),
  one('skipRequest trong callback của pm.sendRequest', 'prerequest', "pm.test('trước', () => {}); pm.sendRequest('__BASE__/x', () => { pm.environment.set('x', 1); pm.execution.skipRequest(); console.log('không tới đây'); });", { items: [show('x')] }),
  one('sửa request trong callback muộn', 'prerequest', "pm.sendRequest('__BASE__/token', (e, r) => { setTimeout(() => { pm.request.headers.add({ key: 'X-Token', value: r.json().t }); pm.request.url.query.add('sau=1'); pm.request.body.raw = JSON.stringify({ t: r.json().t }); }, 20); });", { replies: { '/token': json({ t: 'T-9' }) }, request: { method: 'POST', url: '__BASE__/a?q=1', body: { mode: 'raw', raw: '{}' } } }),
  one('setInterval dừng sau ba nhịp, kiểm ở nhịp cuối', 'test', "let n = 0; const h = setInterval(() => { n += 1; console.log('nhịp', n); if (n === 3) { clearInterval(h); pm.test('đủ ba nhịp', () => pm.expect(n).to.eql(3)); pm.environment.set('n', n); } }, 10);", { items: [show('n')] }),
  one('biến đặt trong lúc request con đang bay', 'test', "pm.environment.set('v', 1); pm.sendRequest('__BASE__/x', () => { console.log('trong', pm.environment.get('v')); pm.environment.set('v', pm.environment.get('v') + 1); }); pm.environment.set('v', 10); console.log('ngoài', pm.environment.get('v'));", { items: [show('v')] }),
  one('lỗi trong callback của jar.set', 'test', "pm.cookies.jar().set('__BASE__/', 'k', 'v', () => { pm.environment.set('x', 1); throw new Error('trong jar'); }); setTimeout(() => console.log('vẫn chạy'), 30);", { items: [show('x')] }),
  one('Promise.then ném lỗi rồi catch, finally', 'test', "Promise.resolve(1).then(() => { throw new Error('a'); }).catch((e) => { console.log('bắt', e.message); throw new Error('b'); }).catch((e) => console.log('bắt', e.message)).finally(() => { console.log('cuối'); pm.environment.set('x', 'xong'); });", { items: [show('x')] }),
  one('Promise.all có một lỗi, allSettled và race', 'test', "const wait = (ms, v, bad) => new Promise((ok, no) => setTimeout(() => (bad ? no(new Error(v)) : ok(v)), ms)); Promise.all([wait(10, 'a'), wait(20, 'b', true), wait(30, 'c')]).catch((e) => console.log('all', e.message)).then(() => Promise.allSettled([wait(5, 'd'), wait(6, 'e', true)])).then((r) => { console.log(r.map((x) => x.status + ':' + (x.value || x.reason.message))); return Promise.race([wait(5, 'nhanh'), wait(40, 'chậm')]); }).then((v) => { console.log('race', v); pm.test('xong hết', () => {}); });"),
  one('thứ tự: callback, promise, timer lồng nhau', 'test', "const log = (x) => console.log(x); setTimeout(() => { log('t1'); Promise.resolve().then(() => log('p trong t1')); setTimeout(() => log('t trong t1'), 0); }, 5); setTimeout(() => log('t2'), 25); (async () => { log('async đầu'); await null; log('sau await'); await new Promise((r) => setTimeout(r, 45)); log('sau 45'); })(); Promise.resolve().then(() => log('p1')).then(() => log('p2')); log('cuối script');"),
  {
    ...one('test lồng trong test', 'test', "pm.test('ngoài', () => { pm.test('trong đạt', () => {}); pm.test('trong hỏng', () => { pm.expect(1).to.eql(2); }); }); pm.test('ngoài có lỗi sau test trong', () => { pm.test('trong 2', () => {}); throw new Error('ngoài'); });"),
    why: 'Kết quả xếp theo thứ tự viết trong script, Postman xếp theo lúc xong',
    ours: ({ tests }) => {
      const order = ['ngoài', 'trong đạt', 'trong hỏng', 'ngoài có lỗi sau test trong', 'trong 2'];
      tests.sort((a, b) => order.indexOf(a.name) - order.indexOf(b.name));
    },
  },
  one('return ở ngoài cùng', 'test', "pm.test('trước', () => {}); if (pm.response.code === 200) { return; } pm.test('không chạy', () => {});"),
];
