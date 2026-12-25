//// tests_object
tests['ok'] = true; tests['number'] = 1; tests['bad'] = false; tests['empty'] = ''; tests['missing'] = undefined;
pm.test('new', () => {});

//// tests_replaced
tests = { a: false };

//// response_globals
console.log(responseBody);
console.log(responseCode.code, responseCode.name, responseCode.standardName);
console.log(typeof responseTime);
console.log(responseHeaders);
console.log(responseCookies);
console.log(iteration);
console.log(data);

//// response_headers_keep_case
//: reply: {"status":201,"headers":[["X-Two","a"],["X-Two","b"],["content-type","text/plain"]],"body":"hi"}
console.log(responseHeaders['X-Two']);
console.log(responseHeaders['content-type']);
console.log(postman.getResponseHeader('CONTENT-TYPE'));
console.log(responseCode.code);
console.log(responseCode.name);

//// scope_snapshots
//: environment: {"a":"1"}
//: globals: {"g":2}
//: data: {"d":"x"}
console.log(environment);
console.log(globals);
console.log(data);
console.log(environment.a);
pm.environment.set('b', 2); console.log(environment.b);
environment.c = 3; console.log(pm.environment.get('c'));

//// postman_setters
//: environment: {"x":"1"}
//: globals: {"y":"2"}
postman.setEnvironmentVariable('n', 5); postman.setGlobalVariable('b', true); postman.setEnvironmentVariable('z', null);
console.log(pm.environment.get('n'), postman.getEnvironmentVariable('n'), postman.getGlobalVariable('b'), environment.n, globals.b);
postman.clearEnvironmentVariable('x'); postman.clearGlobalVariable('y');
console.log(environment, globals);

//// postman_clear_all
//: environment: {"x":"1"}
//: globals: {"y":"2"}
postman.clearEnvironmentVariables(); postman.clearGlobalVariables(); console.log(environment, globals);

//// object_as_text
postman.setEnvironmentVariable('o', { a: 1 }); postman.setGlobalVariable('l', [1, 2]);

//// response_cookies
//: reply: {"status":200,"headers":[["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2%20x; Expires=Wed, 01 Jan 2031 00:00:00 GMT"]],"body":"{}"}
console.log(responseCookies.length);
console.log(responseCookies[0].name);
console.log(postman.getResponseCookie('sid').value);

//// request_raw
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?q=1","header":[{"key":"X-A","value":"b"}],"body":{"mode":"raw","raw":"text"}}
console.log(request.method);
console.log(request.url);
console.log(request.headers);
console.log(request.data);
console.log(request.name);
console.log(request.id);

//// request_urlencoded
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x","body":{"mode":"urlencoded","urlencoded":[{"key":"a","value":"1"},{"key":"b","value":"2","disabled":true}]}}
console.log(request.data);

//// names_in_prerequest
//: phase: "prerequest"
console.log(typeof responseBody);
console.log(typeof responseCode);
console.log(typeof tests);
console.log(typeof environment);
console.log(typeof request);
console.log(typeof postman);

//// sandbox2_turns_off_old_names
"use sandbox2";
console.log(typeof tests);
console.log(typeof environment);
console.log(typeof _);
console.log(typeof CryptoJS);
console.log(typeof pm);
console.log(typeof postman);
console.log(typeof responseBody);

//// lodash3
console.log(_.pluck([{ a: 1 }, { a: 2 }], 'a'));
console.log(_.map([1, 2], (n) => n * 2));
console.log(_.get({ a: { b: 3 } }, 'a.b'));
console.log(_.contains([1, 2], 2));
console.log(_.first([5, 6]));

//// crypto_js_global
console.log(CryptoJS.MD5('a').toString());
console.log(CryptoJS.HmacSHA256('m', 'k').toString(CryptoJS.enc.Base64));
console.log(CryptoJS.enc.Base64.stringify(CryptoJS.enc.Utf8.parse('hé')));

//// tv4_global
console.log(tv4.validate({ a: 1 }, { type: 'object', required: ['b'] }));
console.log(tv4.error.message);
console.log(tv4.validate(1, { type: 'number' }));
tests['schema'] = tv4.validate({ a: 1 }, { required: ['a'] });

//// xml2json
console.log(xml2Json('<a x="1"><b>2</b><b>3</b><c/></a>'));
console.log(xml2Json('<a>t</a>'));
console.log(xml2Json('<r><i id="1">v</i></r>'));

//// cheerio_global
console.log(cheerio.load('<ul><li>1</li><li class="x">2</li></ul>')('li.x').text());

//// backbone_global
console.log(new Backbone.Model({ a: 1 }).get('a'));
console.log(typeof Backbone.Events.on);
