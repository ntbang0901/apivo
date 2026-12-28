//// lodash
const lib = require('lodash');
console.log(lib.VERSION);
console.log(lib.chunk([1, 2, 3], 2));
console.log(lib.get({ a: [{ b: 1 }] }, 'a[0].b'));
console.log(lib.orderBy([{ a: 1 }, { a: 2 }], 'a', 'desc'));
console.log(lib.cloneDeep({ d: new Date(0) }));
console.log(lib.template('hi <%= n %>')({ n: 'x' }));
console.log(lib.camelCase('foo bar'));

//// moment
const lib = require('moment');
console.log(lib.version);
console.log(lib.utc('2020-01-31').add(1, 'month').format('YYYY-MM-DD'));
console.log(lib.utc(0).toISOString());
console.log(lib.utc('2020-02-30', 'YYYY-MM-DD', true).isValid());
console.log(lib.duration(90, 'minutes').humanize());
console.log(lib.utc(0));

//// crypto_js
const lib = require('crypto-js');
console.log(lib.SHA256('a').toString());
console.log(lib.HmacSHA512('m', 'k').toString().length);
console.log(lib.SHA1('héllo').toString());
console.log(lib.enc.Base64.parse('aGk=').toString(lib.enc.Utf8));
console.log(lib.AES.decrypt(lib.AES.encrypt('secret', 'key'), 'key').toString(lib.enc.Utf8));
console.log(lib.AES.encrypt('x', lib.enc.Hex.parse('00112233445566778899aabbccddeeff'), { iv: lib.enc.Hex.parse('00000000000000000000000000000000') }).toString());
console.log(lib.PBKDF2('p', 's', { keySize: 4, iterations: 2 }).toString());
console.log(lib.TripleDES.decrypt(lib.TripleDES.encrypt('a', 'b'), 'b').toString(lib.enc.Utf8));
console.log(lib.RIPEMD160('a').toString());
console.log(lib.SHA3('a').toString().slice(0, 20));

//// crypto_js_parts
//: why: "The reference has no such name; scripts written for Node often use it, so it is supported"
//: ours: {"console":[["log","ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb","6869"]],"error":null}
const sha = require('crypto-js/sha256'); const hex = require('crypto-js/enc-hex'); const utf8 = require('crypto-js/enc-utf8');
console.log(sha('a').toString(), utf8.parse('hi').toString(hex));

//// csv_parse
const lib = require('csv-parse/lib/sync');
console.log(lib('a,b\n1,"x, y"\n2,z', { columns: true }));
console.log(lib('1;2\n3;4', { delimiter: ';' }));
console.log(lib('a,b\n\n1,2', { skip_empty_lines: true, auto_parse: true }));
console.log(lib(''));
try { lib('a,b\n1'); } catch (e) { console.log(e.message); }
try { lib('a,"b'); } catch (e) { console.log(e.message); }

//// xml2js
const { parseString } = require('xml2js');
parseString('<a x="1"><b>2</b><b>3</b></a>', (e, r) => console.log(e, r));
parseString('<a><b>2</b></a>', { explicitArray: false }, (e, r) => console.log(e, r));
parseString('<a>', (e) => console.log(e.message.split('\n')[0]));
const { Builder } = require('xml2js');
console.log(new Builder({ headless: true }).buildObject({ r: { $: { i: 1 }, v: ['a', 'b'] } }));

//// cheerio
const $ = require('cheerio').load('<div id="a" class="k"><p>one</p><p>two <b>x</b></p></div>');
console.log($('p').length);
console.log($('#a p').first().text());
console.log($('p').map((i, e) => $(e).text()).get());
console.log($('#a').attr('class'));
console.log($('b').parent().html());
console.log($('div').addClass('z').attr('class'));
console.log($('p:nth-child(2) > b').text());
console.log($.html());

//// ajv
const Ajv = require('ajv');
const ajv = new Ajv({ allErrors: true });
const validate = ajv.compile({ type: 'object', required: ['a'], properties: { b: { type: 'string', format: 'email' }, n: { enum: [1, 2] } } });
console.log(validate({ a: 1, b: 'x@y.zz' }), validate({ b: 'q', n: 3 }), ajv.errorsText(validate.errors));
console.log(ajv.validate({ $ref: '#/definitions/s', definitions: { s: { type: 'integer', minimum: 2 } } }, 1), ajv.errorsText());
console.log(validate.errors[0]);

//// tv4
const lib = require('tv4');
console.log(lib.validate([1], { items: { type: 'string' } }));
console.log(lib.error.message);
console.log(lib.error.dataPath);
console.log(lib.validateMultiple({ a: 1 }, { properties: { a: { type: 'string' } }, required: ['b'] }).errors.map((e) => e.message));

//// chai
const { expect, assert } = require('chai');
pm.test('expect', () => expect(1).to.equal(2)); pm.test('assert', () => assert.deepEqual({ a: 1 }, { a: 1 })); pm.test('same', () => assert.equal(1, 3, 'why'));

//// uuid
const uuid = require('uuid');
console.log(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(uuid.v4()), uuid.v4() === uuid.v4(), typeof uuid());

//// base64
console.log(btoa('hello'));
console.log(atob('aGVsbG8='));
console.log(atob('aGk'));
console.log(btoa('\xff\x00'));
console.log(atob(' aG k= '));
console.log(require('atob')('aGk='));
console.log(require('btoa')('hi'));
console.log(atob(''));
console.log(atob(btoa('\x80\xfe')).charCodeAt(1));

//// base64_beyond_latin1
//: why: "Both throw InvalidCharacterError; the s1post message says how to fix it"
//: ours: {"console":[["log","InvalidCharacterError","btoa only takes characters from 0 to 255; encode other text as UTF-8 first"],["log","InvalidCharacterError","the string given to atob is not base64"]]}
try { btoa('đ'); } catch (e) { console.log(e.name, e.message); }
try { atob('%%%'); } catch (e) { console.log(e.name, e.message); }

//// unknown_module
try { require('no-such'); } catch (e) { console.log(e.name, e.message, e.code); }
require('left-pad');

//// same_module_every_time
require('lodash').mine = 1; console.log(require('lodash').mine, require('lodash') === require('lodash'));

//// backbone
const { Model, Collection } = require('backbone');
const list = new Collection([{ id: 1, n: 'a' }, { id: 2, n: 'b' }]);
console.log(list.get(2).toJSON(), list.pluck('n'), new Model({ z: 1 }).toJSON());

//// library_does_not_pollute
require('lodash'); require('moment'); require('crypto-js');
console.log(typeof moment, typeof lodash);
