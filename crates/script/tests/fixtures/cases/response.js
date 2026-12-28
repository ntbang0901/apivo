//// basics
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
console.log(pm.response.code);
console.log(pm.response.status);
console.log(pm.response.text());
console.log(pm.response.json());
console.log(pm.response.responseSize);
console.log(typeof pm.response.responseTime);
console.log(pm.response.reason());

//// json_reviver
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
console.log(pm.response.json((k, v) => (k === 'a' ? 9 : v)));

//// size
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
console.log(pm.response.size());
console.log(pm.response.headers.contentSize());

//// content_info
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
console.log(pm.response.contentInfo());
console.log(pm.response.encoding());
console.log(pm.response.dataURI());

//// content_info_html
//: reply: {"headers":[["Content-Type","text/html"],["Content-Disposition","attachment; filename=\"q.html\""]],"body":"<p>"}
console.log(pm.response.contentInfo());

//// mime_is_gone
pm.response.mime();

//// headers_read
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
console.log(pm.response.headers.get('x-a'));
console.log(pm.response.headers.get('nope'));
console.log(pm.response.headers.has('X-A'));
console.log(pm.response.headers.has('X-A', '1'));
console.log(pm.response.headers.has('X-A', 'z'));
console.log(pm.response.headers.one('x-a'));
console.log(pm.response.headers.count());
console.log(pm.response.headers.idx(0));
console.log(pm.response.headers.all().length);

//// headers_iterate
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
console.log(pm.response.headers.map((h) => h.key));
console.log(pm.response.headers.find((h) => h.key === 'X-A'));
console.log(pm.response.headers.filter((h) => h.value === '1'));
console.log(pm.response.headers.reduce((a, h) => a + h.value, ''));
pm.response.headers.each((h) => console.log(h.key, h.value));

//// headers_convert
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
console.log(pm.response.headers.toObject());
console.log(pm.response.headers.toString());
console.log(pm.response.headers.toJSON());
console.log(pm.response.headers.indexOf('x-a'));
console.log(pm.response.headers);

//// latin1_body
//: reply: {"headers":[["Content-Type","text/plain; charset=iso-8859-1"]],"bodyBase64":"6WE="}
console.log(pm.response.text());
console.log(responseBody);

//// utf8_body
//: reply: {"headers":[["Content-Type","text/plain"]],"body":"tiếng Việt 💥"}
console.log(pm.response.text());
console.log(pm.response.text().length);
console.log(pm.response.responseSize);

//// utf8_bom
//: reply: {"body":"﻿{\"a\":1}"}
console.log(pm.response.json());
console.log(pm.response.text().length);

//// empty_reason
//: reply: {"status":200,"reason":"","body":"x"}
console.log(pm.response.status);
console.log(pm.response.reason());

//// redirect_like_codes
const { Response } = require('postman-collection');
console.log([204, 301, 404, 418, 422, 429, 503].map((code) => new Response({ code }).reason()));

//// jsonp
//: reply: {"body":"cb({\"a\":1})"}
console.log(pm.response.jsonp());

//// details
//: reply: {"status":404,"body":""}
//: why: "The long description of each status is the reference's own text, so it is left empty"
//: ours: {"console":[["log","Not Found",404,"Not Found"]]}
const d = pm.response.details();
console.log(d.name, d.code, d.standardName);

//// missing_in_prerequest
//: phase: "prerequest"
console.log(typeof pm.response);
console.log(typeof responseBody);

//// info
console.log(pm.info.eventName);
console.log(pm.info.iteration);
console.log(pm.info.iterationCount);
console.log(pm.info.requestName);
console.log(pm.info.requestId);

//// pm_parts_cannot_be_replaced
pm.response = 1; pm.environment = null;
console.log(pm.response.code);
console.log(typeof pm.environment.get);
