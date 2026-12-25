//// environment_get_and_has
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.environment.get('a'));
console.log(pm.environment.get('b'));
console.log(pm.environment.get('zz'));
console.log(pm.environment.has('a'));
console.log(pm.environment.has('zz'));

//// disabled_variable_is_not_read
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.environment.get('off'));
console.log(pm.environment.has('off'));
console.log(pm.environment.toObject());

//// duplicate_key_reads_and_writes_the_last
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
pm.environment.set('dup', '3');
console.log(pm.environment.get('dup'));

//// set_on_disabled_key_adds_a_new_variable
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
pm.environment.set('off', 'on');
console.log(pm.environment.get('off'));

//// set_keeps_value_types
pm.environment.set('n', 5); pm.environment.set('o', { a: [1, null] }); pm.environment.set('t', true); pm.environment.set('z', null);
console.log(pm.environment.get('n'));
console.log(pm.environment.get('o'));
console.log(pm.environment.get('t'));
console.log(pm.environment.get('z'));

//// set_undefined_function_and_date
pm.environment.set('u'); pm.environment.set('f', () => 1); pm.environment.set('d', new Date(0));
console.log(pm.environment.has('u'));
console.log(pm.environment.get('f'));
console.log(pm.environment.get('d'));

//// set_with_a_type_casts_on_read
//: why: "Postman đọc ra số 5 trong script nhưng lưu lại chuỗi \"5\"; s1post lưu cùng giá trị mà script đã đọc được"
//: ours: {"scopes":{"local":[],"environment":[{"key":"n","value":5}],"globals":[],"collection":[]}}
pm.environment.set('n', '5', 'number');
console.log(pm.environment.get('n'));

//// number_keys_become_text
pm.environment.set(5, 'five');
console.log(pm.environment.get(5));
console.log(pm.environment.get('5'));

//// unset_and_clear
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
pm.environment.unset('a'); pm.globals.clear(); pm.collectionVariables.unset('zz');
console.log(pm.environment.get('a'));
console.log(pm.globals.toObject());

//// unset_removes_every_duplicate
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
pm.environment.unset('dup');
console.log(pm.environment.get('dup'));

//// environment_and_globals_have_names
console.log(pm.environment.name);
console.log(pm.globals.name);
console.log(pm.collectionVariables.name);
console.log(typeof pm.environment.id);

//// setters_return_undefined
console.log(pm.environment.set('a', 1));
console.log(pm.environment.unset('a'));
console.log(pm.variables.set('b', 2));
console.log(pm.globals.clear());

//// precedence_from_local_to_globals
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.variables.get('a'));
console.log(pm.variables.get('d'));
console.log(pm.variables.get('b'));
console.log(pm.variables.get('cv'));
console.log(pm.variables.get('g'));
pm.variables.set('a', 'la');
console.log(pm.variables.get('a'));
console.log(pm.environment.get('a'));
pm.variables.unset('a');
console.log(pm.variables.get('a'));

//// environment_wins_over_collection
//: environment: {"k":"e"}
//: variables: {"k":"c"}
//: globals: {"k":"g"}
console.log(pm.variables.get('k'));
pm.environment.unset('k');
console.log(pm.variables.get('k'));
pm.collectionVariables.unset('k');
console.log(pm.variables.get('k'));

//// variables_to_object_merges_scopes
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.variables.toObject());

//// variables_clear_only_touches_local
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
pm.variables.set('x', 1); pm.variables.clear();
console.log(pm.variables.get('x'));
console.log(pm.variables.get('g'));
console.log(pm.variables.has('d'));

//// local_variables_survive_the_script
pm.variables.set('l', { q: 1 });

//// replace_in_text
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.variables.replaceIn('{{a}}/{{d}}/{{n}}/{{zz}}'));
console.log(pm.environment.replaceIn('{{a}} {{b}} {{n}} {{zz}} {{g}}'));
console.log(pm.variables.replaceIn('{{ a }}'));

//// replace_in_nested_names
//: environment: {"a1":"found","i":"1"}
console.log(pm.variables.replaceIn('{{a{{i}}}}'));

//// replace_in_object_value_becomes_json
//: why: "[object Object] không dùng được vào việc gì; request của s1post cũng ghép object thành JSON"
//: ours: {"console":[["log","{\"x\":1}"]]}
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.variables.replaceIn('{{nested}}'));

//// replace_in_objects_and_arrays
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.variables.replaceIn({ x: '{{a}}', y: ['{{d}}', 1, null], '{{a}}': true }));

//// replace_in_other_types
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.variables.replaceIn(5));
console.log(pm.variables.replaceIn());
console.log(pm.variables.replaceIn(null));
console.log(pm.variables.replaceIn(''));

//// replace_in_null_and_empty_values
//: environment: {"e":"","n":null,"z":0,"f":false}
console.log(pm.variables.replaceIn('[{{e}}][{{n}}][{{z}}][{{f}}]'));

//// replace_in_array_values
//: environment: {"list":[1,2.5,"a b"],"nested":[1,[2,[3,null]],true],"empty":[]}
console.log(pm.variables.replaceIn('[{{list}}][{{nested}}][{{empty}}]'));

//// replace_in_array_of_objects_becomes_json
//: why: "[object Object] không dùng được vào việc gì; request của s1post cũng ghép object thành JSON"
//: ours: {"console":[["log","[{\"a\":1},2]"]]}
//: environment: {"list":[{"a":1},2]}
console.log(pm.variables.replaceIn('{{list}}'));

//// replace_in_circular_variables_stops
//: environment: {"a":"{{b}}","b":"{{a}}"}
console.log(pm.variables.replaceIn('{{a}}').length);

//// replace_in_unknown_dynamic_variable
console.log(pm.variables.replaceIn('{{$nope}}'));

//// replace_in_dynamic_variables
const text = pm.variables.replaceIn('{{$guid}}|{{$timestamp}}|{{$randomInt}}');
console.log(/^[0-9a-f-]{36}\|\d{10}\|\d+$/.test(text));
console.log(pm.environment.replaceIn('{{$timestamp}}').length);
console.log(pm.collectionVariables.replaceIn('{{$timestamp}}').length);

//// user_variable_beats_dynamic_variable
//: environment: {"$guid":"mine"}
console.log(pm.variables.replaceIn('{{$guid}}'));

//// iteration_data
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.iterationData.get('d'));
console.log(pm.iterationData.has('d'));
console.log(pm.iterationData.toObject());
console.log(pm.iterationData.toJSON().values);
pm.iterationData.unset('d');
console.log(pm.iterationData.get('d'));

//// collection_variables
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
pm.collectionVariables.set('cv', 9);
console.log(pm.collectionVariables.get('cv'));
console.log(pm.collectionVariables.toObject());
console.log(pm.collectionVariables.replaceIn('{{cv}}'));
console.log(pm.variables.get('cv'));

//// globals
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
pm.globals.set('g', 'y'); pm.globals.set('h', [1]);
console.log(pm.globals.get('g'));
console.log(pm.globals.toObject());
console.log(pm.globals.has('h'));

//// values_list_is_reachable
//: environment: [{"key":"a","value":"1"},{"key":"b","value":2},{"key":"off","value":"q","disabled":true},{"key":"dup","value":"1"},{"key":"dup","value":"2"},{"key":"n","value":"{{a}}-{{b}}"}]
//: globals: {"g":"x","a":"ga"}
//: data: {"d":1,"a":"da","nested":{"x":1}}
//: variables: {"cv":"c","a":"ca"}
console.log(pm.environment.values.count());
console.log(pm.environment.values.map((v) => v.key));
console.log(pm.environment.toJSON().values[0]);
console.log(pm.environment.values.one('a').value);
