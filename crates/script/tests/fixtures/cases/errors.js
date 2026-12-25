//// error_object
throw new Error('x');

//// custom_error_name
class Mine extends Error { constructor(m) { super(m); this.name = 'Mine'; } }
throw new Mine('m');

//// reference_error
foo.bar;

//// undefined_property
const a = {}; a.b.c;

//// null_property
null.x;

//// set_on_undefined
undefined.x = 1;

//// call_missing_method
const o = {}; o.go();

//// call_undefined
let f; f();

//// call_nested_missing_method
pm.nope.again();

//// call_missing_pm_method
pm.response.nope(1);

//// const_assignment
const a = 1; a = 2;

//// syntax_error
//: why: "Câu báo lỗi cú pháp là của QuickJS, không phải V8"
//: ours: {"error":{"name":"SyntaxError","message":"unexpected token in expression: ';'"}}
var a = ;

//// throw_text
//: why: "Postman báo lỗi không có tên và nội dung"
//: ours: {"error":{"name":"Error","message":"x"}}
throw 'x';

//// throw_plain_object
//: why: "Postman báo lỗi không có tên và nội dung"
//: ours: {"error":{"name":"Error","message":"{\"a\":1}"}}
throw { a: 1 };

//// rejected_await
await Promise.reject(new Error('rej'));

//// unhandled_rejection
Promise.reject(new Error('unh')); console.log('go');

//// handled_rejection_is_fine
Promise.reject(new Error('unh')).catch(() => console.log('caught'));

//// late_catch_in_same_turn_is_fine
const p = Promise.reject(new Error('unh')); await null; p.catch(() => console.log('caught'));

//// error_in_timer_lets_other_timers_run
setTimeout(() => { throw new Error('timer'); }, 1);
setTimeout(() => console.log('later'), 10);

//// error_in_send_callback
//: replies: {"/j":{}}
pm.sendRequest('__BASE__/j', () => { throw new Error('cb'); });

//// stack_overflow
function f() { return f() + 1; }
f();

//// return_at_top_level
console.log('a'); if (true) return; console.log('b');

//// return_value
//: why: "Postman coi giá trị trả về là một lỗi rỗng"
//: ours: {"error":null}
return 5;

//// user_catches_errors
try { JSON.parse('{'); } catch (e) { console.log(e.name, e instanceof SyntaxError, e instanceof Error); }
try { pm.expect(1).to.equal(2); } catch (e) { console.log(e.name, e.message, e instanceof Error); }
