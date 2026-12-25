// Những đoạn script người ta hay chép: gọi nhiều request, viết test, ngày giờ, thư viện. Ký và mã hóa nằm ở
// script_everyday_signing, đọc và sửa dữ liệu ở script_everyday_data.
import { body, run } from '../helpers.mjs';

const json = (value, headers = []) => ({ headers: [['Content-Type', 'application/json'], ...headers], body: value });

/* eslint-disable no-undef */
export default [
  run('danh sách có phân trang: đi hết các trang', {
    replies: { '/list?page=1': json({ items: [1, 2], next: 2 }), '/list?page=2': json({ items: [3], next: null }) },
    environment: { page: 1, all: '[]' },
    request: '__BASE__/list?page={{page}}',
    test: () => {
      const { items, next } = pm.response.json();
      const all = JSON.parse(pm.environment.get('all')).concat(items);
      pm.environment.set('all', JSON.stringify(all));
      if (next) { pm.environment.set('page', next); postman.setNextRequest(pm.info.requestName); } else { pm.environment.unset('page'); console.log(all, _.sum(all)); }
    },
  }),
  run('gọi lại tới khi xong, tối đa ba lần', {
    reply: json({ status: 'PENDING' }),
    test: () => {
      const tries = (pm.collectionVariables.get('tries') || 0) + 1;
      pm.collectionVariables.set('tries', tries);
      if (pm.response.json().status !== 'DONE' && tries < 3) { setTimeout(() => {}, 20); pm.execution.setNextRequest('A'); } else { pm.collectionVariables.unset('tries'); pm.execution.setNextRequest(null); }
      pm.test('lần ' + tries, () => pm.expect(tries).to.be.at.most(3));
    },
    after: [{ name: 'B', request: '__BASE__/b' }],
  }),
  run('đi qua một danh sách id lưu trong biến', {
    environment: { ids: '["x","y","z"]' },
    request: '__BASE__/item/{{id}}',
    pre: () => {
      const ids = JSON.parse(pm.environment.get('ids'));
      pm.variables.set('id', ids.shift());
      pm.environment.set('ids', JSON.stringify(ids));
    },
    test: () => { if (JSON.parse(pm.environment.get('ids')).length) pm.execution.setNextRequest('A'); },
  }),

  // Dữ liệu và biến
  run('hàm dùng chung cất trong biến rồi eval', {
    why: 'pm là biến toàn cục thật nên eval gián tiếp cũng thấy',
    ours: ({ console }) => {
      console[0][4] = 'object';
    },
    environment: {},
    pre: () => {
      const utils = () => ({ add: (a, b) => a + b, check(list) { pm.test('đủ phần tử', () => pm.expect(list).to.have.lengthOf(2)); } });
      pm.globals.set('utils', utils.toString());
      pm.globals.set('named', function named(x) { return 'n' + x; }.toString());
      pm.globals.set('body', 'return a * 2;');
    },
    test: () => {
      const u = eval(pm.globals.get('utils'))();
      u.check([1, 2]);
      eval(globals.named);
      console.log(u.add(1, 2), named(3), new Function('a', pm.globals.get('body'))(4), (0, eval)('typeof pm'), (0, eval)('typeof u'));
    },
  }),
  run('dữ liệu giả lấy từ biến động', {
    pre: () => {
      const ask = (name, re) => { const v = pm.variables.replaceIn('{{' + name + '}}'); console.log(name, re.test(v) || v); };
      ask('$randomFirstName', /^[A-Za-z' ]+$/); ask('$randomEmail', /^\S+@\S+\.\w+$/); ask('$randomInt', /^\d{1,4}$/); ask('$guid', /^[0-9a-f-]{36}$/);
      ask('$randomUUID', /^[0-9a-f-]{36}$/); ask('$randomPhoneNumber', /^[\d-]+$/); ask('$randomIP', /^\d+\.\d+\.\d+\.\d+$/); ask('$randomBoolean', /^(true|false)$/); ask('$isoTimestamp', /^\d{4}-\d\d-\d\dT[\d:.]+Z$/);
      ask('$randomDateFuture', /GMT[+-]\d{4}/); ask('$randomPrice', /^\d+\.\d\d$/); ask('$randomColor', /^[a-z ]+$/i); ask('$randomHexColor', /^#[0-9a-f]{6}$/); ask('$randomAlphaNumeric', /^[a-z0-9]$/); ask('$randomLoremSentence', /^[A-Z].*\.$/); ask('$randomNope', /^\{\{\$randomNope\}\}$/);
      const random = (n) => Array.from({ length: n }, () => 'ABCDEFGH'.charAt(Math.floor(Math.random() * 8))).join('');
      console.log(random(12).length, _.random(1, 3) <= 3, Math.random().toString(36).substring(2, 8).length > 0, _.times(3, _.constant('0')).join(''));
    },
  }),

  // Kiểm tra
  run('kiểu viết test cũ', {
    reply: json({ success: true, items: [{ id: 3 }, { id: 1 }] }),
    test: () => {
      var jsonData = JSON.parse(responseBody);
      tests['Status code is 200'] = responseCode.code === 200;
      tests['Body matches string'] = responseBody.has('success');
      tests['Response time is less than 5000ms'] = responseTime < 5000;
      tests['Content-Type is present'] = postman.getResponseHeader('Content-Type');
      tests['Your test name'] = jsonData.items.length === 3;
      tests[`có ${jsonData.items.length} món`] = true;
      postman.setEnvironmentVariable('first', jsonData.items[0].id);
      postman.setGlobalVariable('g', JSON.stringify(jsonData));
      tests['biến đọc được'] = environment.first === '3' || postman.getEnvironmentVariable('first') == 3;
    },
  }),
  run('kiểm schema bằng tv4 và báo hết lỗi', {
    reply: json({ id: '1', tags: ['a', 2], extra: true }),
    test: () => {
      const schema = { type: 'object', required: ['id', 'name'], properties: { id: { type: 'integer' }, tags: { type: 'array', items: { type: 'string' } } }, additionalProperties: false };
      const all = tv4.validateMultiple(pm.response.json(), schema);
      console.log(all.valid, all.errors.map((e) => e.dataPath + ' ' + e.message));
      pm.test('đúng schema', () => { pm.expect(tv4.validate(pm.response.json(), schema), tv4.error && tv4.error.message).to.be.true; });
    },
  }),
  run('kiểm schema bằng ajv', {
    reply: json({ id: 'x', email: 'sai', at: '2024-13-01' }),
    test: () => {
      const Ajv = require('ajv');
      const ajv = new Ajv({ allErrors: true, logger: console });
      const check = ajv.compile({ type: 'object', required: ['ten'], properties: { id: { type: 'number' }, email: { type: 'string', format: 'email' }, at: { type: 'string', format: 'date' } } });
      console.log(check(pm.response.json()), check.errors.map((e) => [e.keyword, e.dataPath, e.message]), ajv.errorsText(check.errors));
      pm.test('ajv', () => pm.expect(check(pm.response.json()), JSON.stringify(check.errors.map((e) => e.message))).to.be.true);
    },
  }),
  run('kiểm schema bằng pm.response', {
    reply: json([{ id: 1, name: 'a', at: null }, { id: 2, name: 5 }]),
    test: () => {
      const item = { type: 'object', required: ['id', 'name'], properties: { id: { type: 'integer', minimum: 1 }, name: { type: 'string' }, at: { type: ['string', 'null'] } } };
      pm.test('đạt', () => { pm.response.to.have.jsonSchema({ type: 'array', minItems: 1 }); });
      pm.test('trượt', () => { pm.response.to.have.jsonSchema({ type: 'array', items: item }); });
      pm.test('trượt vì thiếu', () => { pm.expect({ id: 1 }).to.have.jsonSchema(item); });
    },
  }),
  run('danh sách xếp đúng thứ tự và không trùng', {
    reply: json({ rows: [{ id: 3, at: '2024-03-01T00:00:00Z' }, { id: 2, at: '2024-02-01T00:00:00Z' }, { id: 1, at: '2024-02-15T00:00:00Z' }] }),
    test: () => {
      const { rows } = pm.response.json();
      const times = rows.map((r) => new Date(r.at).getTime());
      pm.test('mới nhất trước', () => { pm.expect(times).to.eql([...times].sort((a, b) => b - a)); });
      pm.test('không trùng', () => { pm.expect(new Set(rows.map((r) => r.id)).size).to.equal(rows.length); pm.expect(_.uniq(rows, 'id')).to.have.lengthOf(3); });
      pm.test('có id 2', () => { pm.expect(_.find(rows, { id: 2 })).to.include({ at: '2024-02-01T00:00:00Z' }); pm.expect(_.map(rows, 'id')).to.include.members([1, 2]).and.not.include(9); });
    },
  }),
  run('các câu kiểm hay chép từ mục Snippets', {
    reply: json({ value: 100, name: 'Jane', list: [1, 2, 3], nested: { a: { b: [0, 'x'] } } }),
    test: () => {
      pm.test('Status code is 200', function () { pm.response.to.have.status(200); });
      pm.test('Body matches string', function () { pm.expect(pm.response.text()).to.include('Jane'); });
      pm.test('Your test name', function () { var jsonData = pm.response.json(); pm.expect(jsonData.value).to.eql(100); });
      pm.test('Body is correct', function () { pm.response.to.have.body('response_body_string'); });
      pm.test('Content-Type is present', function () { pm.response.to.have.header('Content-Type'); });
      pm.test('Response time is less than 200ms', function () { pm.expect(pm.response.responseTime).to.be.below(20000); });
      pm.test('Successful POST request', function () { pm.expect(pm.response.code).to.be.oneOf([201, 202]); });
      pm.test('Status code name has string', function () { pm.response.to.have.status('Created'); });
      pm.test('ok và json', function () { pm.response.to.be.ok; pm.response.to.be.json; pm.response.to.not.be.error; pm.response.to.have.jsonBody('nested.a.b[1]', 'x'); });
      pm.test('sâu', function () { pm.expect(pm.response.json()).to.have.nested.property('nested.a.b[1]').that.equals('x'); pm.expect(pm.response.json()).to.have.keys('value', 'name'); });
    },
  }),
  run('dòng báo lỗi của các kiểu so sánh', {
    test: () => {
      const cases = {
        a: () => pm.expect('5').to.equal(5), b: () => pm.expect({ a: 1, b: { c: [1] } }).to.eql({ a: 1, b: { c: [2] } }), c: () => pm.expect([]).to.not.be.empty, d: () => pm.expect(5).to.be.within(1, 3), e: () => pm.expect('abc').to.match(/z/),
        f: () => pm.expect(null).to.exist, g: () => pm.expect(undefined, 'thiếu token').to.not.be.undefined, h: () => pm.expect([1, 2]).to.have.members([2, 3]), i: () => pm.expect({ a: 1 }).to.have.property('b'), j: () => pm.expect(1.05).to.be.closeTo(2, 0.1),
        k: () => pm.expect(true).to.be.false, l: () => pm.expect('x').to.be.a('number'), m: () => pm.expect(() => { throw new TypeError('t'); }).to.throw(RangeError), n: () => pm.expect([3, 1]).to.include(2), o: () => pm.expect.fail('tự báo'), p: () => { throw new Error('tự ném'); }, q: () => { throw 'chuỗi'; }, r: () => pm.expect('a'.repeat(200)).to.equal('b'),
        s: () => pm.expect(new Date(0)).to.equal(1), t: () => pm.expect({ a: 1 }).to.be.an('array').that.is.empty, u: () => pm.expect([{ id: 1 }]).to.deep.include({ id: 2 }), v: () => pm.expect(5).to.satisfy((n) => n > 9),
      };
      Object.entries(cases).forEach(([name, fn]) => pm.test(name, fn));
    },
  }),
  run('test trong vòng lặp và test lồng dữ liệu', {
    reply: json({ users: [{ n: 'A', role: 'admin' }, { n: 'B' }] }),
    test: () => {
      pm.response.json().users.forEach((user, i) => { pm.test('người ' + i + ' có quyền', () => { pm.expect(user, JSON.stringify(user)).to.have.property('role'); }); });
      for (var i = 0; i < 2; i++) { pm.test('đóng gói ' + i, () => { pm.expect(i).to.be.below(2); }); }
      _.each({ a: 1, b: 2 }, (v, k) => { pm.test(k, () => pm.expect(v).to.be.a('number')); });
      pm.test.skip('bỏ qua', () => {}); pm.test('chưa viết');
      (pm.response.code === 200 ? pm.test : pm.test.skip)('có điều kiện', () => {});
    },
  }),
  run('lỗi giữa chừng không làm mất test trước đó', {
    test: () => {
      pm.test('trước', () => {});
      pm.environment.set('truoc', 1);
      console.log('tới đây');
      const x = undefined;
      x.y;
      pm.test('sau', () => {});
    },
    after: [{ name: 'B', request: '__BASE__/b?t={{truoc}}' }],
  }),

  // Ngày giờ
  run('moment: tính và định dạng', {
    test: () => {
      const moment = require('moment');
      const at = moment.utc('2024-02-28T22:30:00Z');
      console.log(at.clone().add(2, 'days').format('YYYY-MM-DD'), at.clone().startOf('month').toISOString(), at.clone().endOf('week').format(), at.clone().utcOffset('+07:00').format('DD/MM/YYYY HH:mm:ss Z'), at.unix(), at.valueOf(), at.isoWeek(), at.day());
      console.log(moment.utc('31/12/2023', 'DD/MM/YYYY').isValid(), moment('2023-02-30', 'YYYY-MM-DD', true).isValid(), at.diff(moment.utc('2024-01-01'), 'days'), moment.duration(3661, 'seconds').humanize(), moment.duration(3661000).asHours().toFixed(3), at.from(moment.utc('2024-03-05')));
      console.log(at.isBefore('2024-03-01'), at.isBetween('2024-01-01', '2024-12-31'), at.format('dddd, MMMM Do YYYY, h:mm:ss a'), at.format('[Q]Q x X'), moment.utc([2024, 0, 31]).add(1, 'month').format('L LT'), moment.months().length, moment.locale(), JSON.stringify({ at }));
    },
  }),
  run('moment: tiếng Việt', {
    test: () => {
      const moment = require('moment');
      console.log(moment.locale('vi'), moment.utc('2024-02-28T22:30:00Z').format('dddd, D MMMM YYYY'), moment.utc('2024-02-28T22:30:00Z').format('LLLL'), moment.duration(2, 'hours').humanize());
    },
  }),
  run('Date: hạn token, ngày kiểu Việt Nam, đầu tháng', {
    test: () => {
      const now = new Date(Date.UTC(2024, 0, 31, 17, 5, 9));
      const pad = (n) => ('0' + n).slice(-2);
      const local = new Date(now.getTime() + 7 * 3600 * 1000);
      console.log(pad(local.getUTCDate()) + '/' + pad(local.getUTCMonth() + 1) + '/' + local.getUTCFullYear(), now.toISOString().split('T')[0], now.toISOString().slice(0, 19).replace('T', ' '), now.toISOString().replace(/[-:.]/g, ''));
      const next = new Date(now); next.setUTCMonth(next.getUTCMonth() + 1); console.log(next.toISOString(), new Date(Date.UTC(2024, 1, 0)).getUTCDate(), (Date.parse('2024-03-01') - Date.parse('2024-02-01')) / 864e5);
      console.log(now.toLocaleDateString('vi-VN', { timeZone: 'Asia/Ho_Chi_Minh' }), now.toLocaleString('en-US', { timeZone: 'America/New_York' }), now.toLocaleTimeString('vi-VN', { timeZone: 'UTC' }), now.toLocaleDateString('en-GB', { timeZone: 'UTC' }));
    },
  }),

  // Gọi thêm request
  run('đăng nhập khi token hết hạn rồi gắn vào request', {
    environment: { base: '__BASE__', exp: 0, user: 'u' },
    replies: { '/login': json({ token: 'moi', expiresIn: 60 }) },
    pre: () => {
      const expired = Number(pm.environment.get('exp')) < Date.now();
      if (!expired) return;
      pm.sendRequest({ url: pm.environment.get('base') + '/login', method: 'POST', header: { 'Content-Type': 'application/json', Accept: 'application/json' }, body: { mode: 'raw', raw: JSON.stringify({ user: pm.environment.get('user') }) } }, (err, res) => {
        if (err) { console.error(err); return; }
        pm.expect(res.code).to.equal(200);
        pm.request.headers.upsert({ key: 'Authorization', value: 'Bearer ' + res.json().token });
      });
    },
  }),
  run('nhiều request cùng lúc bằng Promise.all', {
    environment: { base: '__BASE__' },
    replies: { '/1': json({ v: 1 }), '/2': json({ v: 2 }), '/3': json({ v: 3 }) },
    pre: () => {
      const get = (n) => new Promise((resolve, reject) => { pm.sendRequest(pm.environment.get('base') + '/' + n, (e, r) => (e ? reject(e) : resolve(r.json().v))); });
      get(1).then((v) => { console.log('đầu', v); return Promise.all([get(2), get(3)]); }).then((all) => { pm.environment.set('tong', _.sum(all)); }).catch((e) => console.log(e)).finally(() => console.log('hết'));
    },
    request: '__BASE__/a?t={{tong}}',
  }),
  run('kiểm tra bằng request khác sau khi tạo', {
    environment: { base: '__BASE__' },
    reply: json({ id: 9 }),
    replies: { '/a/9': json({ id: 9, name: 'x' }) },
    test: () => {
      const { id } = pm.response.json();
      pm.sendRequest(pm.environment.get('base') + '/a/' + id, function (err, res) {
        pm.test('đọc lại được', function () { pm.expect(err).to.be.null; pm.expect(res).to.have.property('code', 200); pm.expect(res.json().name).to.equal('y'); });
      });
      pm.test('có id', () => pm.expect(id).to.equal(9));
    },
  }),
  run('chờ một lúc trước khi gửi', {
    pre: () => { const start = Date.now(); setTimeout(function () { console.log('đã chờ', Date.now() - start >= 48); }, 50); },
  }),

  // Cú pháp và thư viện
  run('lodash: nhóm, tính tổng, mẫu chữ', {
    newman: 'Newman 6.2.3 không cho khai báo lại _',
    reply: json([{ g: 'a', v: 1.5 }, { g: 'b', v: 2 }, { g: 'a', v: 3 }]),
    test: () => {
      const _ = require('lodash');
      const rows = pm.response.json();
      console.log(_.groupBy(rows, 'g'), _.mapValues(_.groupBy(rows, 'g'), (l) => _.sumBy(l, 'v')), _.orderBy(rows, ['g', 'v'], ['desc', 'asc']), _.countBy(rows, 'g'), _.maxBy(rows, 'v'), _.keyBy(rows, 'v'));
      console.log(_.get({ a: [{ b: 1 }] }, 'a[0].b'), _.get({}, 'a.b', 'mặc định'), _.set({}, 'x.y[1]', 2), _.pick({ a: 1, b: 2 }, ['a']), _.omit({ a: 1, b: 2 }, 'a'), _.merge({ a: { b: 1 } }, { a: { c: 2 } }), _.difference([1, 2, 3], [2]), _.chunk([1, 2, 3], 2), _.zipObject(['a'], [1]), _.isEqual({ a: [1] }, { a: [1] }));
      console.log(_.template('Chào <%= ten %><% if (vip) { %> VIP<% } %>')({ ten: 'An', vip: true }), _.camelCase('ten khach-hang'), _.snakeCase('tenKhachHang'), _.startCase('ab cd'), _.deburr('Đặng Thị Hà'), _.truncate('abcdefgh', { length: 5 }), _.words('a bc'), _.escape('<a>'), _.VERSION);
      console.log(_(rows).filter((r) => r.v > 1.6).map('g').uniq().value(), _.flow([_.toUpper, _.trim])(' x '), _.range(0, 6, 2), _.padStart('5', 3, '0'), _.isNil(null), _.debounce.length, _.cloneDeep(rows)[0] !== rows[0]);
    },
  }),
  run('uuid và Buffer', {
    test: () => {
      const uuid = require('uuid');
      console.log(/^[0-9a-f]{8}-[0-9a-f]{4}-4/.test(uuid.v4()), /^[0-9a-f-]{36}$/.test(uuid()), uuid.v4() !== uuid.v4(), uuid.v5 && uuid.v5('x', uuid.v5.DNS));
      console.log(Buffer.from('đá').toString('hex'), Buffer.from('c4Q=', 'base64').length, Buffer.concat([Buffer.from('a'), Buffer.alloc(2, 'b')]).toString(), Buffer.from([1, 2, 255]).readUInt16BE(1), Buffer.byteLength('đ'), Buffer.from('ab').equals(Buffer.from('ab')), JSON.stringify(Buffer.from('a')));
    },
  }),
  run('cú pháp mới', {
    test: () => {
      class Counter { #n = 0; static made = 0; get n() { return this.#n; } add(by = 1) { this.#n += by; return this; } static of() { Counter.made++; return new this(); } }
      const o = { a: { b: null }, ['k' + 1]: 1, ...{ z: 1 } };
      const { a: { b = 'x' } = {}, k1, ...rest } = o;
      let v = null; v ??= 5; v ||= 6; v &&= 7;
      const [first, , third = 3, ...others] = [1, 2];
      const tag = (s, ...x) => s.raw.join('|') + x.join(',');
      function* gen() { yield* [1, 2]; return 3; }
      console.log(Counter.of().add().add(4).n, Counter.made, b, k1, rest, v, first, third, others, o?.x?.y, o.a?.['b'], [...gen()], tag`a${1}\n${2}`, 2 ** 10, 1_000, 0b11, 10n ** 20n, [1, [2]].flat(), Object.fromEntries([['x', 1]]), 'aXbX'.replaceAll('X', '-'), [3, 1].at(-1));
      try { throw new Error('x'); } catch { console.log('bắt được'); } finally { console.log('cuối'); }
    },
  }),
  run('visualizer có bảng', {
    reply: json({ rows: [{ a: 1, b: '<i>' }] }),
    test: () => {
      const template = '<table>{{#each rows}}<tr><td>{{a}}</td><td>{{b}}</td><td>{{{b}}}</td></tr>{{else}}trống{{/each}}</table>';
      pm.visualizer.set(template, pm.response.json());
    },
  }),
  run('ghi cookie vào biến', {
    reply: json({}, [['Set-Cookie', 'SESSION=abc; Path=/; HttpOnly'], ['Set-Cookie', 'lang=vi; Path=/']]),
    test: () => {
      pm.environment.set('sid', pm.cookies.get('SESSION'));
      console.log(postman.getResponseCookie('lang').value, pm.response.headers.filter((h) => h.key === 'Set-Cookie').length, _.keys(pm.cookies.toObject()));
      pm.test('có cookie', () => { pm.expect(pm.cookies.has('SESSION')).to.be.true; });
    },
    after: [{ name: 'B', request: { method: 'GET', url: '__BASE__/b', header: [{ key: 'X-Sid', value: '{{sid}}' }] } }],
  }),
];
