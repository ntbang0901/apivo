//// url_read
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
console.log(pm.request.url.toString());
console.log(String(pm.request.url));
console.log(pm.request.url.getHost());
console.log(pm.request.url.getPath());
console.log(pm.request.url.getPath({ unresolved: true }));
console.log(pm.request.url.getPathWithQuery());
console.log(pm.request.url.getQueryString());
console.log(pm.request.url.getRemote());
console.log(pm.request.url.getOAuth1BaseUrl());
console.log(pm.request.url.getOAuth1BaseUrl());

//// url_parts
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
console.log(pm.request.url.host);
console.log(pm.request.url.path);
console.log(pm.request.url.protocol);
console.log(pm.request.url.port);
console.log(pm.request.url.hash);
console.log(pm.request.url.toJSON());
console.log(pm.request.url.auth);

//// url_query_read
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
console.log(pm.request.url.query);
console.log(pm.request.url.query.toString());
console.log(pm.request.url.query.get('x'));
console.log(pm.request.url.query.get('y'));
console.log(pm.request.url.query.get('z'));
console.log(pm.request.url.query.has('d'));
console.log(pm.request.url.query.toObject());
console.log(pm.request.url.query.toObject(true));
console.log(pm.request.url.query.all().length);

//// url_variables_read
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
console.log(pm.request.url.variables);
console.log(pm.request.url.variables.get('id'));
console.log(pm.request.url.variables.toObject());

//// headers_read
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
console.log(pm.request.headers);
console.log(pm.request.headers.get('h1'));
console.log(pm.request.headers.toObject());
console.log(pm.request.getHeaders());
console.log(pm.request.getHeaders({ enabled: true }));
console.log(pm.request.getHeaders({ ignoreCase: true, enabled: true }));
console.log(pm.request.headers.has('dis'));

//// body_and_auth_read
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
console.log(pm.request.method);
console.log(pm.request.body);
console.log(pm.request.body.raw);
console.log(pm.request.body.mode);
console.log(pm.request.body.toString());
console.log(pm.request.body.isEmpty());
console.log(pm.request.auth);
console.log(pm.request.auth.type);
console.log(pm.request.auth.parameters().toObject());
console.log(pm.request.auth.bearer.get('token'));
console.log(pm.request.size());

//// to_json
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
console.log(pm.request.toJSON());
console.log(JSON.parse(JSON.stringify(pm.request)));
console.log(pm.request);

//// request_without_body
//: phase: "prerequest"
console.log(pm.request.body);
console.log(pm.request.auth);
console.log(pm.request.headers.count());
console.log(pm.request.url.query.count());

//// variables_are_not_resolved_yet
//: phase: "prerequest"
//: environment: {"q":"5"}
//: request: {"method":"GET","url":"__BASE__/x?a={{q}}"}
//: why: "The script sees the same as in the reference; the request in the result keeps {{q}} because s1post substitutes after the script"
//: ours: {"request":{"method":"GET","url":"__BASE__/x?a={{q}}"}}
console.log(pm.request.url.toString());
console.log(pm.request.url.query.get('a'));

//// add_and_upsert_headers
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.headers.add({ key: 'N', value: '1' }); pm.request.headers.add('S: 2'); pm.request.headers.upsert({ key: 'new', value: 'n' }); pm.request.headers.upsert({ key: 'new', value: 'm' });
console.log(pm.request.headers.upsert({ key: 'new', value: 'k' }), pm.request.headers.upsert({ key: 'zzz', value: 'm' }), pm.request.headers.add({ key: 'q' }));

//// upsert_changes_the_last_duplicate
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.headers.upsert({ key: 'H1', value: 'up' });

//// remove_header
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.headers.remove('H1'); pm.request.headers.remove('nope');

//// remove_header_by_function
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.headers.remove((h) => h.value === 'v1');

//// request_header_helpers
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.addHeader({ key: 'AH', value: '1' }); pm.request.addHeader('BH: 2'); pm.request.removeHeader('H1'); pm.request.upsertHeader({ key: 'AH', value: '3' });

//// remove_header_ignoring_case
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.removeHeader('H1', { ignoreCase: true });

//// header_list_editing
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
const h = pm.request.headers;
h.clear(); h.populate([{ key: '1', value: '2' }]); h.populate('a: b\nc: d'); h.assimilate([{ key: 'a', value: 'z' }, { key: 'e', value: 'f' }]);
h.insert({ key: 'ins', value: '1' }, h.idx(0)); h.prepend({ key: 'pre', value: '1' }); h.append({ key: 'a', value: 'again' }); h.insertAfter({ key: 'aft', value: '1' }, 'pre');
h.each((x) => console.log(x.key));
console.log(h.reduce((a, x) => a + x.key, ''));

//// repopulate_headers
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.headers.repopulate([{ key: 'only', value: '1' }]);

//// clear_headers
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.headers.clear();

//// set_url_text
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.url = '__BASE__/x?q=1';
console.log(pm.request.url.toString());

//// update_url
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.url.update('__BASE__/x?z=9#h');

//// edit_url_parts
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.url.path.push('more'); pm.request.url.protocol = 'http'; pm.request.url.hash = 'zz';
console.log(pm.request.url.toString());

//// set_url_path_text
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.url.path = '/x/new';

//// edit_query
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
const q = pm.request.url.query;
q.add({ key: 'n', value: 'vw' }); q.add('p=q'); q.remove('x'); q.upsert({ key: 'y', value: 'yy' });
pm.request.addQueryParams('k1=v1&k2=v2'); pm.request.addQueryParams([{ key: 'k3', value: 'v3' }]); pm.request.removeQueryParams('k1'); pm.request.removeQueryParams(['z']);
console.log(pm.request.url.toString());

//// edit_url_query_params
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.url.addQueryParams({ key: 'one', value: '1' }); pm.request.url.removeQueryParams('x');
console.log(pm.request.url.toString());

//// edit_path_variables
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.url.variables.upsert({ key: 'id', value: '9' });
console.log(pm.request.url.toString(), pm.request.url.getPath());

//// set_method
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.method = 'put';

//// set_raw_body
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.body.raw = 'new';

//// set_raw_body_object
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
//: why: "The reference turns objects into JSON when sending; s1post does it in the result, so the wire is the same"
//: ours: {"request":{"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"{\"a\":1}"}}}
pm.request.body.raw = { a: 1 };
console.log(pm.request.body.toString());

//// replace_body_with_text
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.body = 'str';

//// replace_body_with_object
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.body = { mode: 'raw', raw: 'x' };

//// update_body
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.body.update({ mode: 'urlencoded', urlencoded: [{ key: 'a', value: 'b' }] });
console.log(pm.request.body.toString());

//// update_body_with_text
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.body.update('plain');

//// delete_body_is_ignored
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
delete pm.request.body;

//// urlencoded_body
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x","body":{"mode":"urlencoded","urlencoded":[{"key":"a","value":"1 2"},{"key":"b","value":"x","disabled":true}]}}
const f = pm.request.body.urlencoded;
f.add({ key: 'c', value: 'd' });
console.log(f.toString(), pm.request.body.toString(), f.get('a'));
f.remove('a');

//// formdata_body
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x","body":{"mode":"formdata","formdata":[{"key":"a","value":"1","type":"text"}]}}
pm.request.body.formdata.add({ key: 'c', value: 'd' });
console.log(pm.request.body.formdata.toObject(), pm.request.body.isEmpty());

//// graphql_body
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x","body":{"mode":"graphql","graphql":{"query":"{a}","variables":"{}"}}}
console.log(pm.request.body.graphql.query);
console.log(pm.request.body.mode);
console.log(pm.request.body.isEmpty());

//// update_auth_value
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.auth.update([{ key: 'token', value: 'N' }]);
console.log(pm.request.auth);

//// use_other_auth
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
pm.request.auth.use('basic', { username: 'a', password: 'b' });
console.log(pm.request.auth.type, pm.request.auth.parameters().toObject());

//// replace_auth
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.auth = { type: 'basic', basic: [{ key: 'username', value: 'u' }] };
console.log(pm.request.auth);

//// request_update
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request.update({ url: '__BASE__/x', method: 'patch', header: [{ key: 'z', value: '1' }], body: 't' });

//// replace_pm_request_is_ignored
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H1","value":"v1"}],"body":{"mode":"raw","raw":"orig"}}
pm.request = { url: 'http://x' };

//// read_only_script_changes_nothing
//: phase: "prerequest"
//: request: {"method":"POST","url":{"raw":"__BASE__/x/:id/b?x=1&y=&z&x=2&d=9#frag","protocol":"http","host":["127","0","0","1"],"port":"__PORT__","path":["x",":id","b"],"query":[{"key":"x","value":"1"},{"key":"y","value":""},{"key":"z","value":null},{"key":"x","value":"2"},{"key":"d","value":"9","disabled":true}],"hash":"frag","variable":[{"key":"id","value":"7"}]},"header":[{"key":"H1","value":"v1"},{"key":"dis","value":"q","disabled":true},{"key":"h1","value":"v2"}],"body":{"mode":"raw","raw":"{\"k\":\"v\"}","options":{"raw":{"language":"json"}}},"auth":{"type":"bearer","bearer":[{"key":"token","value":"T","type":"string"}]}}
console.log(pm.request.url.toString());

//// request_seen_after_sending
//: request: {"method":"POST","url":"__BASE__/x?a=1","header":[{"key":"H","value":"1"}],"body":{"mode":"raw","raw":"{}"}}
console.log(pm.request.method);
console.log(pm.request.url.toString());
console.log(pm.request.headers.get('h'));
console.log(pm.request.body.raw);
console.log(pm.request.headers.has('user-agent'));
