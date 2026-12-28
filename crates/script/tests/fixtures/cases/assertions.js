//// status_code
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.have.status(200)", () => { pm.response.to.have.status(200); });
pm.test("pm.response.to.have.status(201)", () => { pm.response.to.have.status(201); });
pm.test("pm.response.to.have.status('OK')", () => { pm.response.to.have.status('OK'); });
pm.test("pm.response.to.have.status('Created')", () => { pm.response.to.have.status('Created'); });
pm.test("pm.response.to.not.have.status(200)", () => { pm.response.to.not.have.status(200); });
pm.test("pm.response.to.not.have.status('OK')", () => { pm.response.to.not.have.status('OK'); });
pm.test("pm.response.to.have.status()", () => { pm.response.to.have.status(); });
pm.test("pm.response.to.have.statusCode(200)", () => { pm.response.to.have.statusCode(200); });
pm.test("pm.response.to.have.statusCode(404)", () => { pm.response.to.have.statusCode(404); });

//// status_reason_and_class
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.have.statusReason('OK')", () => { pm.response.to.have.statusReason('OK'); });
pm.test("pm.response.to.have.statusReason('NO')", () => { pm.response.to.have.statusReason('NO'); });
pm.test("pm.response.to.have.statusCodeClass(2)", () => { pm.response.to.have.statusCodeClass(2); });
pm.test("pm.response.to.have.statusCodeClass(4)", () => { pm.response.to.have.statusCodeClass(4); });
pm.test("pm.response.to.not.have.statusCodeClass(2)", () => { pm.response.to.not.have.statusCodeClass(2); });

//// named_statuses
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.be.ok", () => { pm.response.to.be.ok; });
pm.test("pm.response.to.not.be.ok", () => { pm.response.to.not.be.ok; });
pm.test("pm.response.to.be.success", () => { pm.response.to.be.success; });
pm.test("pm.response.to.not.be.success", () => { pm.response.to.not.be.success; });
pm.test("pm.response.to.be.info", () => { pm.response.to.be.info; });
pm.test("pm.response.to.be.redirection", () => { pm.response.to.be.redirection; });
pm.test("pm.response.to.be.clientError", () => { pm.response.to.be.clientError; });
pm.test("pm.response.to.be.serverError", () => { pm.response.to.be.serverError; });
pm.test("pm.response.to.be.error", () => { pm.response.to.be.error; });
pm.test("pm.response.to.not.be.error", () => { pm.response.to.not.be.error; });
pm.test("pm.response.to.be.accepted", () => { pm.response.to.be.accepted; });
pm.test("pm.response.to.be.badRequest", () => { pm.response.to.be.badRequest; });
pm.test("pm.response.to.be.unauthorized", () => { pm.response.to.be.unauthorized; });
pm.test("pm.response.to.be.unauthorised", () => { pm.response.to.be.unauthorised; });
pm.test("pm.response.to.be.forbidden", () => { pm.response.to.be.forbidden; });
pm.test("pm.response.to.be.notFound", () => { pm.response.to.be.notFound; });
pm.test("pm.response.to.be.rateLimited", () => { pm.response.to.be.rateLimited; });
pm.test("pm.response.to.not.be.notFound", () => { pm.response.to.not.be.notFound; });

//// named_statuses_on_401
//: reply: {"status":401,"body":"x"}
pm.test("pm.response.to.be.unauthorized", () => { pm.response.to.be.unauthorized; });
pm.test("pm.response.to.not.be.unauthorized", () => { pm.response.to.not.be.unauthorized; });
pm.test("pm.response.to.be.clientError", () => { pm.response.to.be.clientError; });
pm.test("pm.response.to.not.be.clientError", () => { pm.response.to.not.be.clientError; });
pm.test("pm.response.to.be.error", () => { pm.response.to.be.error; });
pm.test("pm.response.to.not.be.error", () => { pm.response.to.not.be.error; });
pm.test("pm.response.to.be.forbidden", () => { pm.response.to.be.forbidden; });
pm.test("pm.response.to.be.ok", () => { pm.response.to.be.ok; });

//// named_statuses_on_503
//: reply: {"status":503,"reason":"Service Unavailable","body":"x"}
pm.test("pm.response.to.be.serverError", () => { pm.response.to.be.serverError; });
pm.test("pm.response.to.be.error", () => { pm.response.to.be.error; });
pm.test("pm.response.to.be.success", () => { pm.response.to.be.success; });
pm.test("pm.response.to.have.status('Service Unavailable')", () => { pm.response.to.have.status('Service Unavailable'); });
pm.test("pm.response.to.be.ok", () => { pm.response.to.be.ok; });

//// ok_needs_the_reason_ok
//: reply: {"status":201,"body":"x"}
pm.test("pm.response.to.be.ok", () => { pm.response.to.be.ok; });
pm.test("pm.response.to.be.success", () => { pm.response.to.be.success; });

//// custom_reason
//: reply: {"status":200,"reason":"Super","body":"x"}
pm.test("pm.response.to.be.ok", () => { pm.response.to.be.ok; });
pm.test("pm.response.to.have.status('Super')", () => { pm.response.to.have.status('Super'); });
pm.test("pm.response.to.have.status('OK')", () => { pm.response.to.have.status('OK'); });

//// unknown_assertion_names
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.be.created", () => { pm.response.to.be.created; });
pm.test("pm.response.to.be.foo", () => { pm.response.to.be.foo; });
pm.test("pm.response.to.have.foo", () => { pm.response.to.have.foo; });
pm.test("pm.response.to.have.headers('x')", () => { pm.response.to.have.headers('x'); });
pm.test("pm.response.to.be.withoutBody", () => { pm.response.to.be.withoutBody; });

//// header
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.have.header('x-a')", () => { pm.response.to.have.header('x-a'); });
pm.test("pm.response.to.have.header('nope')", () => { pm.response.to.have.header('nope'); });
pm.test("pm.response.to.have.header('Content-Type')", () => { pm.response.to.have.header('Content-Type'); });
pm.test("pm.response.to.have.header('X-A', '2')", () => { pm.response.to.have.header('X-A', '2'); });
pm.test("pm.response.to.have.header('X-A', '1')", () => { pm.response.to.have.header('X-A', '1'); });
pm.test("pm.response.to.have.header('nope', '2')", () => { pm.response.to.have.header('nope', '2'); });
pm.test("pm.response.to.not.have.header('X-A')", () => { pm.response.to.not.have.header('X-A'); });
pm.test("pm.response.to.not.have.header('nope')", () => { pm.response.to.not.have.header('nope'); });

//// body_text
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.have.body()", () => { pm.response.to.have.body(); });
pm.test("pm.response.to.have.body('x')", () => { pm.response.to.have.body('x'); });
pm.test("pm.response.to.have.body(/\"a\"/)", () => { pm.response.to.have.body(/"a"/); });
pm.test("pm.response.to.have.body(/zz/)", () => { pm.response.to.have.body(/zz/); });
pm.test("pm.response.to.not.have.body()", () => { pm.response.to.not.have.body(); });
pm.test("pm.response.to.be.withBody", () => { pm.response.to.be.withBody; });
pm.test("pm.response.to.not.be.withBody", () => { pm.response.to.not.be.withBody; });

//// body_object
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.have.body({ a: 1 })", () => { pm.response.to.have.body({ a: 1 }); });
pm.test("pm.response.to.have.body({ a: 1, b: { c: [1, 2, { d: null }] }, s: 'x' })", () => { pm.response.to.have.body({ a: 1, b: { c: [1, 2, { d: null }] }, s: 'x' }); });

//// json
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.be.json", () => { pm.response.to.be.json; });
pm.test("pm.response.to.not.be.json", () => { pm.response.to.not.be.json; });

//// json_body
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.have.jsonBody()", () => { pm.response.to.have.jsonBody(); });
pm.test("pm.response.to.have.jsonBody('a')", () => { pm.response.to.have.jsonBody('a'); });
pm.test("pm.response.to.have.jsonBody('b.c[2].d')", () => { pm.response.to.have.jsonBody('b.c[2].d'); });
pm.test("pm.response.to.have.jsonBody('zz')", () => { pm.response.to.have.jsonBody('zz'); });
pm.test("pm.response.to.have.jsonBody('a', 1)", () => { pm.response.to.have.jsonBody('a', 1); });
pm.test("pm.response.to.have.jsonBody('a', 2)", () => { pm.response.to.have.jsonBody('a', 2); });
pm.test("pm.response.to.have.jsonBody('b', { c: 1 })", () => { pm.response.to.have.jsonBody('b', { c: 1 }); });
pm.test("pm.response.to.not.have.jsonBody()", () => { pm.response.to.not.have.jsonBody(); });
pm.test("pm.response.to.not.have.jsonBody('a')", () => { pm.response.to.not.have.jsonBody('a'); });
pm.test("pm.response.to.not.have.jsonBody('a', 1)", () => { pm.response.to.not.have.jsonBody('a', 1); });
pm.test("pm.response.to.not.have.jsonBody('zz')", () => { pm.response.to.not.have.jsonBody('zz'); });

//// json_body_with_an_object_never_fails
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
//: why: "The reference ignores an object argument, so the test always passes unnoticed; s1post passes it too but warns in the console"
//: ours: {"console":[["warn","jsonBody(object) always passes. To compare content use pm.expect(pm.response.json()).to.eql(...)."]]}
pm.test("pm.response.to.have.jsonBody({ a: 9 })", () => { pm.response.to.have.jsonBody({ a: 9 }); });

//// json_schema
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.have.jsonSchema({ type: 'object', required: ['a'] })", () => { pm.response.to.have.jsonSchema({ type: 'object', required: ['a'] }); });
pm.test("pm.response.to.have.jsonSchema({ type: 'object', required: ['zz'], properties: { a: { type: 'string' } } })", () => { pm.response.to.have.jsonSchema({ type: 'object', required: ['zz'], properties: { a: { type: 'string' } } }); });
pm.test("pm.response.to.not.have.jsonSchema({ type: 'object' })", () => { pm.response.to.not.have.jsonSchema({ type: 'object' }); });
pm.test("pm.response.to.have.jsonSchema()", () => { pm.response.to.have.jsonSchema(); });
pm.test("pm.expect({ a: 1 }).to.have.jsonSchema({ type: 'array' })", () => { pm.expect({ a: 1 }).to.have.jsonSchema({ type: 'array' }); });
pm.test("pm.expect({ a: 1 }).to.be.jsonSchema({ type: 'object' })", () => { pm.expect({ a: 1 }).to.be.jsonSchema({ type: 'object' }); });

//// json_schema_options
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.expect({ a: '1' }).to.have.jsonSchema({ properties: { a: { type: 'number' } } }, { coerceTypes: true })", () => { pm.expect({ a: '1' }).to.have.jsonSchema({ properties: { a: { type: 'number' } } }, { coerceTypes: true }); });
pm.test("pm.expect({}).to.have.jsonSchema({ required: ['a', 'b'] }, { allErrors: false })", () => { pm.expect({}).to.have.jsonSchema({ required: ['a', 'b'] }, { allErrors: false }); });

//// json_schema_that_is_invalid
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.expect(1).to.have.jsonSchema({ type: 'nope' })", () => { pm.expect(1).to.have.jsonSchema({ type: 'nope' }); });

//// not_json
//: reply: {"status":200,"headers":[["Content-Type","text/html"]],"body":"<html>no"}
pm.test("pm.response.to.be.json", () => { pm.response.to.be.json; });
pm.test("pm.response.to.have.jsonBody()", () => { pm.response.to.have.jsonBody(); });
pm.test("pm.response.to.have.jsonBody('a')", () => { pm.response.to.have.jsonBody('a'); });
pm.test("pm.response.to.have.jsonSchema({})", () => { pm.response.to.have.jsonSchema({}); });

//// empty_body
//: reply: {"status":204,"body":""}
pm.test("pm.response.to.be.withBody", () => { pm.response.to.be.withBody; });
pm.test("pm.response.to.not.be.withBody", () => { pm.response.to.not.be.withBody; });
pm.test("pm.response.to.have.body()", () => { pm.response.to.have.body(); });
pm.test("pm.response.to.have.body('')", () => { pm.response.to.have.body(''); });
pm.test("pm.response.to.be.json", () => { pm.response.to.be.json; });
pm.test("pm.response.to.be.success", () => { pm.response.to.be.success; });
pm.test("pm.response.json()", () => { pm.response.json(); });
pm.test("pm.expect(pm.response.text()).to.eql('')", () => { pm.expect(pm.response.text()).to.eql(''); });

//// response_size
//: ours: {"tests":[{"index":0,"name":"pm.response.to.have.responseSize(5)","status":"failed","error":{"name":"AssertionError","message":"expected response size to equal 5 but got 144"}},{"index":1,"name":"pm.response.to.have.responseSize.above(5)","status":"passed","error":null},{"index":2,"name":"pm.response.to.have.responseSize.below(5)","status":"failed","error":{"name":"AssertionError","message":"expected 144 to be below 5"}}]}
//: why: "The reference prints the two numbers swapped: the measured one is where the expected one belongs, so people fix the wrong side."
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.response.to.have.responseSize(5)", () => { pm.response.to.have.responseSize(5); });
pm.test("pm.response.to.have.responseSize.above(5)", () => { pm.response.to.have.responseSize.above(5); });
pm.test("pm.response.to.have.responseSize.below(5)", () => { pm.response.to.have.responseSize.below(5); });

//// response_time
const { Response } = require('postman-collection');
const r = new Response({ code: 201, body: 'x', responseTime: 3 });
pm.test("pm.expect(r).to.have.responseTime(3)", () => { pm.expect(r).to.have.responseTime(3); });
pm.test("pm.expect(r).to.have.responseTime(4)", () => { pm.expect(r).to.have.responseTime(4); });
pm.test("pm.expect(r).to.have.responseTime.below(5)", () => { pm.expect(r).to.have.responseTime.below(5); });
pm.test("pm.expect(r).to.have.responseTime.above(5)", () => { pm.expect(r).to.have.responseTime.above(5); });
pm.test("pm.expect(r).to.not.have.responseTime(3)", () => { pm.expect(r).to.not.have.responseTime(3); });

//// wrong_target
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.expect(1).to.have.status(200)", () => { pm.expect(1).to.have.status(200); });
pm.test("pm.expect({}).to.have.header('a')", () => { pm.expect({}).to.have.header('a'); });
pm.test("pm.expect('x').to.be.json", () => { pm.expect('x').to.be.json; });
pm.test("pm.expect({}).to.be.success", () => { pm.expect({}).to.be.success; });
pm.test("pm.expect({}).to.be.ok", () => { pm.expect({}).to.be.ok; });
pm.test("pm.expect(null).to.be.ok", () => { pm.expect(null).to.be.ok; });
pm.test("pm.expect(pm.request).to.be.json", () => { pm.expect(pm.request).to.be.json; });

//// expect_response_object
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"],["X-A","1"],["X-a","2"]],"body":"{\"a\":1,\"b\":{\"c\":[1,2,{\"d\":null}]},\"s\":\"x\"}"}
pm.test("pm.expect(pm.response).to.have.status(500)", () => { pm.expect(pm.response).to.have.status(500); });
pm.test("pm.expect(pm.response).to.have.property('code', 200)", () => { pm.expect(pm.response).to.have.property('code', 200); });
pm.test("pm.expect(pm.response).to.be.an('object')", () => { pm.expect(pm.response).to.be.an('object'); });
pm.test("pm.expect(pm.response).to.eql(1)", () => { pm.expect(pm.response).to.eql(1); });

//// request_headers
pm.test("pm.expect(pm.request).to.have.header('zz')", () => { pm.expect(pm.request).to.have.header('zz'); });
pm.test("pm.expect(pm.request).to.have.header('accept')", () => { pm.expect(pm.request).to.have.header('accept'); });
console.log(typeof pm.request.to);

//// chai_equality
pm.test("pm.expect(1).to.equal('1')", () => { pm.expect(1).to.equal('1'); });
pm.test("pm.expect([1, 2]).to.equal([1, 2])", () => { pm.expect([1, 2]).to.equal([1, 2]); });
pm.test("pm.expect('a').to.eql('b')", () => { pm.expect('a').to.eql('b'); });
pm.test("pm.expect(NaN).to.eql(NaN)", () => { pm.expect(NaN).to.eql(NaN); });
pm.test("pm.expect({ a: undefined }).to.eql({})", () => { pm.expect({ a: undefined }).to.eql({}); });
pm.test("pm.expect(new Date(0)).to.eql(new Date(1))", () => { pm.expect(new Date(0)).to.eql(new Date(1)); });
pm.test("pm.expect(-0).to.eql(0)", () => { pm.expect(-0).to.eql(0); });

//// chai_strings_and_members
pm.test("pm.expect('hello').to.include('x')", () => { pm.expect('hello').to.include('x'); });
pm.test("pm.expect('hello').to.match(/z/)", () => { pm.expect('hello').to.match(/z/); });
pm.test("pm.expect([1, 2, 3]).to.include(4)", () => { pm.expect([1, 2, 3]).to.include(4); });
pm.test("pm.expect([1, 2]).to.have.members([2, 1])", () => { pm.expect([1, 2]).to.have.members([2, 1]); });
pm.test("pm.expect([1, 2]).to.have.members([2, 3])", () => { pm.expect([1, 2]).to.have.members([2, 3]); });
pm.test("pm.expect('a').to.be.oneOf(['b', 'c'])", () => { pm.expect('a').to.be.oneOf(['b', 'c']); });
pm.test("pm.expect([1, 2]).to.have.lengthOf(3)", () => { pm.expect([1, 2]).to.have.lengthOf(3); });
pm.test("pm.expect('abc').to.have.string('zz')", () => { pm.expect('abc').to.have.string('zz'); });

//// chai_types
pm.test("pm.expect(1).to.be.a('string')", () => { pm.expect(1).to.be.a('string'); });
pm.test("pm.expect([]).to.be.an('array')", () => { pm.expect([]).to.be.an('array'); });
pm.test("pm.expect(null).to.be.null", () => { pm.expect(null).to.be.null; });
pm.test("pm.expect(1).to.be.undefined", () => { pm.expect(1).to.be.undefined; });
pm.test("pm.expect(undefined).to.exist", () => { pm.expect(undefined).to.exist; });
pm.test("pm.expect('').to.be.empty", () => { pm.expect('').to.be.empty; });
pm.test("pm.expect('x').to.be.empty", () => { pm.expect('x').to.be.empty; });
pm.test("pm.expect(true).to.be.false", () => { pm.expect(true).to.be.false; });
pm.test("pm.expect(1).to.be.true", () => { pm.expect(1).to.be.true; });
pm.test("pm.expect(new Date()).to.be.a('date')", () => { pm.expect(new Date()).to.be.a('date'); });

//// chai_numbers
pm.test("pm.expect(5).to.be.above(10)", () => { pm.expect(5).to.be.above(10); });
pm.test("pm.expect(5).to.be.below(1)", () => { pm.expect(5).to.be.below(1); });
pm.test("pm.expect(5).to.be.within(1, 3)", () => { pm.expect(5).to.be.within(1, 3); });
pm.test("pm.expect(5).to.be.at.least(6)", () => { pm.expect(5).to.be.at.least(6); });
pm.test("pm.expect(5).to.be.at.most(4)", () => { pm.expect(5).to.be.at.most(4); });
pm.test("pm.expect(1.5).to.be.closeTo(1, 0.1)", () => { pm.expect(1.5).to.be.closeTo(1, 0.1); });

//// chai_objects
pm.test("pm.expect({ a: 1 }).to.have.property('b')", () => { pm.expect({ a: 1 }).to.have.property('b'); });
pm.test("pm.expect({ a: 1 }).to.have.property('a', 2)", () => { pm.expect({ a: 1 }).to.have.property('a', 2); });
pm.test("pm.expect({ a: { b: 1 } }).to.have.nested.property('a.b', 2)", () => { pm.expect({ a: { b: 1 } }).to.have.nested.property('a.b', 2); });
pm.test("pm.expect({ a: 1 }).to.have.all.keys('a', 'b')", () => { pm.expect({ a: 1 }).to.have.all.keys('a', 'b'); });
pm.test("pm.expect({ a: 1 }).to.have.any.keys('b', 'c')", () => { pm.expect({ a: 1 }).to.have.any.keys('b', 'c'); });
pm.test("pm.expect({ a: 1, b: 2 }).to.include({ a: 3 })", () => { pm.expect({ a: 1, b: 2 }).to.include({ a: 3 }); });
pm.test("pm.expect({ a: 1 }).to.not.have.property('a')", () => { pm.expect({ a: 1 }).to.not.have.property('a'); });
pm.test("pm.expect({ a: { b: 1 } }).to.deep.include({ a: { b: 2 } })", () => { pm.expect({ a: { b: 1 } }).to.deep.include({ a: { b: 2 } }); });

//// chai_throws
pm.test("pm.expect(() => {}).to.throw()", () => { pm.expect(() => {}).to.throw(); });
pm.test("pm.expect(() => { throw new Error('boom'); }).to.throw('bang')", () => { pm.expect(() => { throw new Error('boom'); }).to.throw('bang'); });
pm.test("pm.expect(() => { throw new TypeError('x'); }).to.throw(TypeError)", () => { pm.expect(() => { throw new TypeError('x'); }).to.throw(TypeError); });
pm.test("pm.expect(() => { throw new Error('x'); }).to.throw(TypeError)", () => { pm.expect(() => { throw new Error('x'); }).to.throw(TypeError); });

//// chai_custom_message
pm.test("pm.expect(1, 'my text').to.equal(2)", () => { pm.expect(1, 'my text').to.equal(2); });
pm.test("pm.expect.fail('failed on purpose')", () => { pm.expect.fail('failed on purpose'); });
pm.test("pm.expect(1).to.equal(2, 'inline')", () => { pm.expect(1).to.equal(2, 'inline'); });

//// chai_typo_is_reported
pm.test("pm.expect(1).to.be.tru", () => { pm.expect(1).to.be.tru; });
pm.test("pm.expect(1).to.eqaul(1)", () => { pm.expect(1).to.eqaul(1); });

//// chai_long_values_are_cut
pm.test("pm.expect({ aaaaaaaaaaaa: 1, bbbbbbbbbbbbbb: 2, cccccccccccc: 3, dddddddddd: 4 }).to.eql({})", () => { pm.expect({ aaaaaaaaaaaa: 1, bbbbbbbbbbbbbb: 2, cccccccccccc: 3, dddddddddd: 4 }).to.eql({}); });
pm.test("pm.expect('x'.repeat(200)).to.equal('y')", () => { pm.expect('x'.repeat(200)).to.equal('y'); });
