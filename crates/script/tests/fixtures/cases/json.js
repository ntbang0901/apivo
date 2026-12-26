//// parse_error_1
const text = "{\"a\":}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_2
const text = "{\"a\":1,}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_3
const text = "[1,2";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_4
const text = "{a:1}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_5
const text = "  ";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_6
const text = "nul";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_7
const text = "\"abc";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_8
const text = "{\"a\":1}x";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_9
const text = "{\n \"a\": 1,\n \"b\": tru\n}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_10
const text = "1 2";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_11
const text = "<!DOCTYPE html><html><head><title>Long title here to see how truncation happens in the message</title></head></html>";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_12
const text = "[1,,2]";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_13
const text = "01";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_14
const text = "[1,]";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_15
const text = "{\"a\" 1}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_16
const text = "{\"a\":1 \"b\":2}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_17
const text = "{,}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_18
const text = "{'a':1}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_19
const text = "[1,\n2,\n  oops, 3]";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_20
const text = "{\"k\":\"yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy\" }}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_21
const text = "\"\\u12\"";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_22
const text = "\"a\tb\"";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_23
const text = "{\"a\":1}}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_24
const text = "1.";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_25
const text = "-";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_26
const text = "[true,fals]";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_27
const text = "{\"a\":[1,{\"b\":}]}";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_28
const text = "é";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_29
const text = "{\"a\":";
try { JSON.parse(text); } catch (e) { console.log(e.name, e.message); }

//// parse_error_of_cut_text
const cut = ['{"a": 1', '{"a": 1 ', '{"a": 1\n', '{"a": 1\n ', '[1', '[1 ', '{"a"', '{"a":', '{', '[', '[ ', '[\n', '"abc', '{"a": 1,', '{"a": tru', '{"a": "x', '{"a": [1', '{"a": [', '{"a": {"b": 2', '{"a": {"b": 2}', '[{"a": 1', '{"a": null', '[1,', '[1, ', '"a\n', '"a\nb"', '["a\n', '{"a": "x\n', '{"a": [1,', '[[', '{"a": [ ', '{"a": [[', '[{"a": [', '{"a": {"b": [', '{"a": 1\n\n', '{"a": 1]'];
for (const text of cut) { try { JSON.parse(text); } catch (error) { console.log(text, error.message, error.row, error.column); } }

//// parse_success_and_reviver
console.log(JSON.parse('{"a":1}'));
console.log(JSON.parse('\uFEFF{"a":1}'));
console.log(JSON.parse('{"a":1}', (k, v) => (k === 'a' ? 2 : v)));
console.log(JSON.parse(null));

//// parse_non_text
for (const v of [undefined, {}]) { try { JSON.parse(v); } catch (e) { console.log(e.message); } }

//// response_json_error_reaches_the_test
//: reply: {"status":502,"reason":"Bad Gateway","headers":[["Content-Type","text/html"]],"body":"<html>no"}
pm.test('j', () => { pm.response.json(); });
