//// next_request
pm.execution.setNextRequest('a'); pm.execution.setNextRequest('b');

//// next_request_null
pm.execution.setNextRequest(null);

//// next_request_undefined
pm.execution.setNextRequest(undefined);

//// next_request_old_name
postman.setNextRequest('old');

//// next_request_in_prerequest
//: phase: "prerequest"
pm.execution.setNextRequest('p');

//// skip_request_stops_the_script
//: phase: "prerequest"
pm.test('a', () => {}); pm.environment.set('k', 1);
try { pm.execution.skipRequest(); } catch (e) { console.log('caught'); } finally { console.log('finally'); }
console.log('after');

//// skip_request_from_a_timer
//: phase: "prerequest"
setTimeout(() => { pm.execution.skipRequest(); }, 1); setTimeout(() => console.log('y'), 30);

//// skip_request_after_await
//: phase: "prerequest"
await null; pm.execution.skipRequest(); console.log('after');

//// skip_request_is_missing_after_the_response
pm.execution.skipRequest();

//// location
console.log(pm.execution.location);
console.log(pm.execution.location.current);
console.log(pm.execution.location.length);

//// visualizer
pm.visualizer.set('<b>{{x}}</b>', { x: 1 }, { o: 1 });

//// visualizer_template_only
pm.visualizer.set('<b>');

//// visualizer_clear
pm.visualizer.set('a', {}); pm.visualizer.clear();

//// visualizer_data_is_json
pm.visualizer.set('a', [1, { b: new Date(0) }]);

//// visualizer_wrong_arguments
for (const args of [[], [5], ['a', 'b'], ['a', {}, 'x']]) { try { pm.visualizer.set(...args); } catch (e) { console.log(e.name, e.message); } }

//// timers_order
setTimeout(() => console.log('t5'), 5); setTimeout(() => console.log('t1'), 1); setImmediate(() => console.log('imm')); Promise.resolve().then(() => console.log('p')); console.log('sync');

//// interval_and_clear
let i = 0; const h = setInterval(() => { console.log(++i); if (i === 3) clearInterval(h); }, 1);
const c = setTimeout(() => console.log('never'), 1); clearTimeout(c); clearTimeout(undefined); clearTimeout(999);

//// clear_inside_own_callback
//: ours: {"error":null}
//: why: "The reference miscounts timers and waits until the time runs out"
const h = setTimeout(() => { clearTimeout(h); console.log('ok'); }, 1);

//// top_level_await
await new Promise((r) => setTimeout(r, 5)); console.log('after');
for await (const x of [1, 2]) console.log(x);

//// timer_after_script_can_set_variables
setTimeout(() => pm.environment.set('late', 1), 5);

//// variables_do_not_leak_to_global
var a = 1; let b = 2; function c() {}
console.log(typeof a, typeof this);

//// redeclaring_names_is_allowed
const tests = 1; let request = { a: 1 }; const _ = 5; var data = JSON.parse(responseBody); const environment = 2;
console.log(tests, request, _, data, environment);
