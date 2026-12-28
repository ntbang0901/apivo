//// pass_and_fail
pm.test('ok', () => {});
pm.test('bad', () => { pm.expect(1).to.equal(2); });

//// deep_equal_message
pm.test('t', () => { pm.expect({ a: [1, { b: 2 }] }).to.eql({ a: [1, { b: 3 }] }); });

//// error_inside_a_test
pm.test('t', () => { throw new TypeError('q'); });
pm.test('null', () => { null.x; });
pm.test('undef', () => { nothere; });

//// names_become_text
pm.test(123, () => {}); pm.test(undefined, () => {}); pm.test('', () => {});

//// no_function_passes
pm.test('a'); pm.test('x', null); pm.test();

//// skip_and_index
pm.test.skip('s', () => { throw 1; }); pm.test('a', () => {}); console.log(pm.test.index()); pm.test.skip('z');

//// returns_pm_for_chaining
console.log(pm.test('chain', () => {}) === pm);
pm.test('a', () => {}).test('b', () => {});

//// nested_tests
pm.test('outer', () => { pm.test('inner', () => { pm.expect(1).to.eql(2); }); });

//// script_error_keeps_earlier_tests_and_variables
pm.test('a', () => {}); pm.environment.set('k', 1); throw new Error('mid');

//// expect_outside_a_test_is_a_script_error
pm.expect(1).to.equal(2);

//// callback_test
pm.test('d', (done) => { setTimeout(() => done(), 5); });
pm.test('e', (done) => { done(new Error('bad')); });
pm.test('g', (done) => { throw new Error('sync'); });

//// callback_test_with_falsy_error
pm.test('n', (done) => done(null)); pm.test('u', (done) => done(undefined));

//// callback_called_twice_counts_once
//: why: "The reference reports the same test twice"
//: ours: {"tests":[{"index":0,"name":"h","status":"passed","error":null}]}
pm.test('h', (done) => { done(); done(); });

//// results_follow_call_order
pm.test('slow', (done) => { setTimeout(done, 20); });
pm.test('fast', () => {});
pm.test('middle', (done) => { setTimeout(done, 5); });

//// async_test_that_passes
pm.test('a', async () => { await null; pm.expect(1).to.equal(1); });

//// async_test_that_fails
//: why: "The reference counts a pass before the async function finishes, then reports a separate error"
//: ours: {"tests":[{"index":0,"name":"a","status":"failed","error":{"name":"AssertionError","message":"expected 1 to equal 2"}}],"error":null}
pm.test('a', async () => { await null; pm.expect(1).to.equal(2); });

//// test_returning_a_rejected_promise
//: why: "As above: s1post waits for the Promise the test returns"
//: ours: {"tests":[{"index":0,"name":"a","status":"failed","error":{"name":"Error","message":"z"}}],"error":null}
pm.test('a', () => Promise.reject(new Error('z')));

//// test_returning_an_assertion
pm.test('a', () => pm.expect(1).to.equal(1));
pm.test('b', () => pm.response.to.have.status(200));

//// throwing_text
//: why: "The reference reports a failure without saying what failed"
//: ours: {"tests":[{"index":0,"name":"t","status":"failed","error":{"name":"Error","message":"str"}}]}
pm.test('t', () => { throw 'str'; });

//// tests_in_prerequest
//: phase: "prerequest"
pm.test('pre', () => { pm.expect(pm.info.eventName).to.equal('prerequest'); });

//// test_inside_timer
setTimeout(() => { pm.test('late', () => { pm.expect(true).to.be.false; }); }, 5);

//// test_inside_promise
Promise.resolve().then(() => pm.test('p', () => {}));
