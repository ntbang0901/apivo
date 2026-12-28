// The list of cases to compare with the reference. See generate.mjs.
import { fileURLToPath } from 'node:url';
import { base64, key, oneLine } from './keys.mjs';

const here = name => fileURLToPath(new URL(name, import.meta.url));
const PLAIN = 'http://example.com/p?b=1&a=x%20y';
const get = (url = PLAIN, ...headers) => ({ method: 'GET', url, header: headers.map(([key, value]) => ({ key, value })) });
const post = (body, url = 'http://example.com/p?q=1', method = 'POST', ...headers) => ({ ...get(url, ...headers), method, body });
const raw = (text, language) => ({ mode: 'raw', raw: text, ...(language ? { options: { raw: { language } } } : {}) });
const form = (...pairs) => ({ mode: 'urlencoded', urlencoded: pairs.map(([key, value]) => ({ key, value })) });
const file = { mode: 'file', file: { src: here('file.bin') } };
const MINE = ['authorization', 'Mine'];
const list = (request, entries) => Object.entries(entries).map(([id, params]) => ({ id, request, params }));

const ASCII = Array.from({ length: 95 }, (_, i) => String.fromCharCode(32 + i)).join('');

const basic = [
  ...list(get(), {
    full: { username: 'u', password: 'p' }, no_password: { username: 'u' }, empty_password: { username: 'u', password: '' },
    no_username: { password: 'p' }, nothing: {}, nulls: { username: null, password: null }, numbers: { username: 12, password: 34 },
    zero: { username: 0, password: 0 }, unicode: { username: 'tên', password: 'mật' }, colon: { username: 'a:b', password: 'c:d' },
  }),
  { id: 'replaces_user_header', request: get(PLAIN, MINE, ['X-A', '1'], ['AUTHORIZATION', 'Two']), params: { username: 'u', password: 'p' } },
];

const bearer = [
  ...list(get(), { full: { token: 't' }, empty: { token: '' }, missing: {}, null: { token: null }, number: { token: 123 }, zero: { token: 0 }, spaces: { token: ' a b' }, has_prefix: { token: 'Bearer x' } }),
  ...list(get(PLAIN, MINE, ['X-A', '1']), { replaces_user_header: { token: 't' }, empty_keeps_user_header: { token: '' } }),
];

const apikey = [
  ...list(get(), {
    default_place: { key: 'X-K', value: 'v' }, header: { key: 'X-K', value: 'v', in: 'header' }, unknown_place: { key: 'X-K', value: 'v', in: 'cookie' },
    empty_place: { key: 'X-K', value: 'v', in: '' }, no_key: { value: 'v' }, no_value: { key: 'X-K' }, null_value: { key: 'X-K', value: null },
    number_value: { key: 'X-K', value: 5 }, number_key: { key: 5, value: 5 }, custom_authorization: { key: 'Authorization', value: 'Foo x' },
    query: { key: 'k', value: 'v', in: 'query' }, query_replaces: { key: 'b', value: 'é &=', in: 'query' }, query_empty_value: { key: 'k', value: '', in: 'query' },
    query_no_value: { key: 'k', in: 'query' }, query_null_value: { key: 'k', value: null, in: 'query' }, query_no_key: { value: 'v', in: 'query' },
    query_ascii_value: { key: 'k', value: ASCII + 'é', in: 'query' }, query_ascii_key: { key: ASCII, value: 'v', in: 'query' }, query_control: { key: 'k', value: 'a\nb\tc%zz%4', in: 'query' },
  }),
  { id: 'replaces_user_header', request: get(PLAIN, ['x-k', 'Mine'], ['X-A', '1'], ['X-K', '2']), params: { key: 'X-K', value: 'v' } },
  ...Object.entries({ dup: 'http://example.com/p?k=1&z=2&k=3&K=4', only: 'http://example.com/p?k=1', none: 'http://example.com/p', empty: 'http://example.com/p?' })
    .map(([id, url]) => ({ id: 'query_url_' + id, request: get(url, MINE), params: { key: 'k', value: 'v', in: 'query' } })),
];

const oauth2 = [
  ...list(get(PLAIN, MINE, ['X-A', '1']), {
    default: { accessToken: 't' }, header: { accessToken: 't', addTokenTo: 'header' }, empty_place: { accessToken: 't', addTokenTo: '' }, prefix: { accessToken: 't', headerPrefix: 'Foo' },
    prefix_space: { accessToken: 't', headerPrefix: '  Foo  Bar  ' }, prefix_empty: { accessToken: 't', headerPrefix: '' }, prefix_null: { accessToken: 't', headerPrefix: null }, prefix_number: { accessToken: 't', headerPrefix: 5 },
    query: { accessToken: ASCII, addTokenTo: 'queryParams' }, query_prefix: { accessToken: 't', addTokenTo: 'queryParams', headerPrefix: 'Foo' },
    empty: { accessToken: '' }, missing: {}, number: { accessToken: 12 }, mac: { accessToken: 't', tokenType: 'mac' }, mac_upper: { accessToken: 't', tokenType: 'MAC' }, other_type: { accessToken: 't', tokenType: 'foo' },
  }),
  { id: 'query_replaces', request: get('http://example.com/p?access_token=1&x=2'), params: { accessToken: 't', addTokenTo: 'queryParams' } },
];

const claims = { algorithm: 'HS256', payload: '{"b": 1,"a":"é"}', secret: 's' };
const jwt = [
  ...list(get(PLAIN, MINE), {
    hs256: claims, hs384: { ...claims, algorithm: 'HS384' }, hs512: { ...claims, algorithm: 'HS512' },
    secret_base64: { ...claims, secret: 'c2VjcmV0', isSecretBase64Encoded: true }, secret_base64_text: { ...claims, secret: 'c2VjcmV0', isSecretBase64Encoded: 'true' },
    secret_base64_dirty: { ...claims, secret: 'c2V*jcmV0==x', isSecretBase64Encoded: true }, secret_base64_url: { ...claims, secret: '_-8', isSecretBase64Encoded: true },
    secret_unicode: { ...claims, secret: 'mật' }, no_secret: { ...claims, secret: '' }, nothing: {}, bad_algorithm: { ...claims, algorithm: 'none' },
    header: { ...claims, header: '{"kid":"k","typ":"X","alg":"none"}' }, header_alg_first: { ...claims, header: '{"alg":"none","kid":"k"}' }, header_object: { ...claims, header: { kid: 'k' } }, header_empty: { ...claims, header: '' }, header_bad: { ...claims, header: '{bad' },
    payload_object: { ...claims, payload: { z: 1, a: [1, { b: null }] } }, payload_empty: { ...claims, payload: '' }, payload_missing: { algorithm: 'HS256', secret: 's' }, payload_bad: { ...claims, payload: '{bad' }, payload_array: { ...claims, payload: '[1]' },
    payload_numbers: { ...claims, payload: '{"a":1.0,"b":1e3,"c":12345678901234567890,"d":0.1,"e":-0,"10":1,"2":3,"f":1e21,"g":1.5e-7,"h":0.000001,"i":-1.5e300,"j":123456789012345680000,"k":{"9":1,"x":2,"1":3},"l":9007199254740993,"01":5,"m":5e-324}' },
    payload_text: { ...claims, payload: '{"a":"\\u00e9\\u2028\\ud83d\\ude00/<\\/>\\u0001\\u007f\\b\\t\\\\\\""}' }, payload_duplicate: { ...claims, payload: '{"a":1,"b":2,"a":3}' },
    prefix: { ...claims, headerPrefix: 'JWT' }, prefix_empty: { ...claims, headerPrefix: '' }, prefix_space: { ...claims, headerPrefix: ' JWT ' }, prefix_null: { ...claims, headerPrefix: null },
    query: { ...claims, addTokenTo: 'queryParam' }, query_key: { ...claims, addTokenTo: 'queryParam', queryParamKey: 'b' }, query_key_empty: { ...claims, addTokenTo: 'queryParam', queryParamKey: '' }, place_unknown: { ...claims, addTokenTo: 'zz' }, place_empty: { ...claims, addTokenTo: '' },
    rs256: { ...claims, algorithm: 'RS256', privateKey: key('rsa-pkcs8') }, rs384: { ...claims, algorithm: 'RS384', privateKey: key('rsa-pkcs8') }, rs512: { ...claims, algorithm: 'RS512', privateKey: key('rsa-pkcs8') },
    rs256_one_line: { ...claims, algorithm: 'RS256', privateKey: oneLine('rsa-pkcs8') },
    ps256: { ...claims, algorithm: 'PS256', privateKey: key('rsa-pkcs8') }, ps512: { ...claims, algorithm: 'PS512', privateKey: key('rsa-pkcs8') },
    es256: { ...claims, algorithm: 'ES256', privateKey: key('ec256') }, es384: { ...claims, algorithm: 'ES384', privateKey: key('ec384') }, es512: { ...claims, algorithm: 'ES512', privateKey: key('ec521') },
    es256_wrong_curve: { ...claims, algorithm: 'ES256', privateKey: key('ec384') }, rs256_with_ec_key: { ...claims, algorithm: 'RS256', privateKey: key('ec256') }, rs256_no_key: { ...claims, algorithm: 'RS256' }, rs256_garbage_key: { ...claims, algorithm: 'RS256', privateKey: 'garbage' },
  }),
];

const service = { alg: 'RS256', kid: 'kid', iss: 'iss', aud: 'aud', privateKey: key('rsa-pkcs8'), claims: '{"jti":"J"}' };
const der = base64('rsa-pkcs8');
const asap = list(get(PLAIN, MINE), {
  full: service, no_algorithm: { ...service, alg: '' }, subject: { ...service, sub: 'sub' }, expiry: { ...service, exp: 60 }, expiry_text: { ...service, exp: '60' }, expiry_unit: { ...service, exp: '5m' }, expiry_zero: { ...service, exp: 0 }, expiry_bad: { ...service, exp: 'abc' }, expiry_negative: { ...service, exp: -5 },
  claims: { ...service, claims: '{"x":1,"iss":"other","sub":"S","exp":5,"jti":"J","iat":7,"aud":["a","b"]}' }, claims_issuer: { ...service, iss: '', claims: '{"iss":"z","jti":"J"}' }, claims_audience: { ...service, aud: '', claims: '{"aud":"z","jti":"J"}' }, claims_object: { ...service, claims: { x: 1, jti: 'J' } }, claims_bad: { ...service, claims: '{bad' },
  no_kid: { ...service, kid: '' }, no_issuer: { ...service, iss: '' }, no_audience: { ...service, aud: '' }, no_key: { ...service, privateKey: '' }, nothing: {},
  numbers: { ...service, iss: 5, aud: 6, kid: 7 }, audience_list: { ...service, aud: ['x', 'y'] }, hmac_is_refused: { ...service, alg: 'HS256' },
  data_uri: { ...service, kid: 'my/kid', privateKey: 'data:application/pkcs8;kid=my%2Fkid;base64,' + der }, data_uri_other_kid: { ...service, privateKey: 'data:application/pkcs8;kid=other;base64,' + der },
  ps256: { ...service, alg: 'PS256' }, es256: { ...service, alg: 'ES256', privateKey: key('ec256') }, es512: { ...service, alg: 'ES512', privateKey: key('ec521') },
});

const hk = { authId: 'dh37', authKey: 'werx', algorithm: 'sha256', nonce: 'Ygvqdz', timestamp: '1353788437' };
const hkBody = { ...hk, includePayloadHash: true };
const hawk = [
  ...list(get(PLAIN, MINE, ['X-A', '1']), {
    sha256: hk, sha1: { ...hk, algorithm: 'sha1' }, no_id: { ...hk, authId: '' }, no_key: { ...hk, authKey: '' }, nothing: {},
    ext: { ...hk, extraData: 'some-app-ext-data' }, ext_escaped: { ...hk, extraData: 'a"b\\c' }, app_dlg: { ...hk, app: 'a1', delegation: 'd1' }, app_only: { ...hk, app: 'a1' }, dlg_only: { ...hk, delegation: 'd1' }, user_is_unused: { ...hk, user: 'steve' },
    number_timestamp: { ...hk, timestamp: 1353788437 }, own_timestamp: { ...hk, timestamp: '' }, text_timestamp: { ...hk, timestamp: 'abc' }, own_nonce: { ...hk, nonce: '' }, payload_without_body: hkBody, payload_flag_text: { ...hk, includePayloadHash: 'true' },
  }),
  ...Object.entries({ root: 'http://example.com', empty_query: 'http://example.com/a?', mixed: 'http://EXAMPLE.com:8080/a b/c?q=é&&x=1&x=2#f', https: 'https://example.com/a', ipv6: 'http://[::1]:80/a' }).map(([id, url]) => ({ id: 'url_' + id, request: get(url), params: hk })),
  { id: 'host_header_is_ignored', request: get(PLAIN, ['Host', 'other.com:99']), params: hk },
  { id: 'json', request: post(raw('{"a":1}', 'json')), params: hkBody },
  { id: 'typed_content_type', request: post(raw('{"a":1}'), undefined, 'PUT', ['content-type', 'Text/Plain ; charset=utf-8']), params: hkBody },
  { id: 'sha1_body', request: post(raw('{"a":1}', 'json')), params: { ...hkBody, algorithm: 'sha1' } },
  { id: 'body_without_payload_hash', request: post(raw('hello é')), params: hk },
  { id: 'raw', request: post(raw('hello é')), params: hkBody }, { id: 'urlencoded', request: post(form(['a', '1 2'], ['é', '&'])), params: hkBody },
  { id: 'file', request: post(file), params: hkBody }, { id: 'empty_body', request: post(raw('')), params: hkBody },
];

const o1 = { consumerKey: 'ck', consumerSecret: 'cs&', token: 'tk', tokenSecret: 'ts', signatureMethod: 'HMAC-SHA1', nonce: 'non', timestamp: '1700000001', version: '1.0', addParamsToHeader: true };
const o1Url = { ...o1, addParamsToHeader: false };
const o1Rsa = { ...o1, privateKey: key('rsa-pkcs8') };
const o1Short = { consumerKey: 'ck', consumerSecret: 'cs', nonce: 'n', timestamp: '1', addEmptyParamsToSign: true };
const BUSY = 'http://example.com/p q?b=5&a3=a&c%40=&a2=r%20b&a3=2 q&c2&é=ê&z=a+b';
const oauth1 = [
  ...list(get(BUSY, ['X-A', '1'], MINE, ['X-B', '2']), {
    header: o1, url: o1Url, minimal: { consumerKey: 'ck', consumerSecret: 'cs' }, nothing: {}, no_consumer_key: { ...o1, consumerKey: '' }, no_consumer_secret: { ...o1, consumerSecret: '' }, no_token: { ...o1, token: '', tokenSecret: '' }, no_token_secret: { ...o1, tokenSecret: '' }, no_version: { ...o1, version: '' }, version2: { ...o1, version: '2' },
    sha256: { ...o1, signatureMethod: 'HMAC-SHA256' }, sha512: { ...o1, signatureMethod: 'HMAC-SHA512' }, plaintext: { ...o1, signatureMethod: 'PLAINTEXT' }, plaintext_url: { ...o1Url, signatureMethod: 'PLAINTEXT' }, unknown_method: { ...o1, signatureMethod: 'FOO' }, no_method: { ...o1, signatureMethod: '' },
    rsa_sha1: { ...o1Rsa, signatureMethod: 'RSA-SHA1' }, rsa_sha256: { ...o1Rsa, signatureMethod: 'RSA-SHA256' }, rsa_sha512: { ...o1Rsa, signatureMethod: 'RSA-SHA512' }, rsa_pkcs1: { ...o1, signatureMethod: 'RSA-SHA1', privateKey: key('rsa-pkcs1') }, rsa_no_secret: { ...o1Rsa, signatureMethod: 'RSA-SHA1', consumerSecret: '' }, rsa_no_key: { ...o1, signatureMethod: 'RSA-SHA1' }, rsa_bad_key: { ...o1, signatureMethod: 'RSA-SHA1', privateKey: 'x' },
    realm: { ...o1, realm: 'r e"al' }, realm_url: { ...o1Url, realm: 'r' }, callback_verifier: { ...o1, callback: 'http://cb/?a=1', verifier: 've r' }, number_values: { ...o1, consumerKey: 1, consumerSecret: 2, token: 3, timestamp: 5 }, own_time_and_nonce: { ...o1, timestamp: '', nonce: '' },
    special_token: { ...o1, token: "t/+ ='é!*()~-._" }, special_token_url: { ...o1Url, token: "t/+ ='é!*()~-._" }, raw_header: { ...o1, disableHeaderEncoding: true, token: "t/+ ='" },
    empty_signed: { ...o1, addEmptyParamsToSign: true, token: '', callback: '' }, hash_without_body: { ...o1, includeBodyHash: true },
  }),
  ...list(get('http://example.com/'), {
    empty_callback: { ...o1Short, signatureMethod: 'HMAC-SHA1', callback: '', verifier: 'v', token: 't', version: '1.0', addParamsToHeader: true }, empty_verifier: { ...o1Short, signatureMethod: 'HMAC-SHA1', callback: 'c', verifier: '', addParamsToHeader: true }, empty_all: { ...o1Short, signatureMethod: 'HMAC-SHA1', addParamsToHeader: true }, empty_all_url: { ...o1Short, signatureMethod: 'HMAC-SHA1' }, empty_all_realm: { ...o1Short, signatureMethod: 'HMAC-SHA1', realm: '', callback: '', verifier: '', token: '', tokenSecret: '', version: '', addParamsToHeader: true },
  }),
  ...Object.entries({
    encoded: "http://example.com/?a=%C3%A9&c=!*'()~&d=%2B&e=%20&f=%7e&g=[x]&h={y}&i=a%26b&j=a/b:c@d?e;,$", oauth_params: 'http://example.com/?oauth_foo=1&oauth_callback=2&oauth_consumer_key=3&OAUTH_TOKEN=4&x=1&oauth_signature=5&realm=6&oauth_body_hash=7',
    equals: 'http://example.com/?a=b=c&=v&&d&e=&', plus: 'http://example.com/?a+b=c%2Bd&%61=1', order: 'http://example.com/?a=2&a=10&a=1&A=1&a%20b=1&a-b=2&ab=3', path: 'http://example.com/a%20b/c+d/%7E/(x)?', port80: 'http://Example.com:80/', port_other: 'https://example.com:80/A%7e/%c3%a9', no_path: 'https://example.com', ipv6: 'http://[::1]:81/a',
  }).flatMap(([id, url]) => [{ id: 'url_' + id, request: get(url), params: o1 }, { id: 'url_' + id + '_query', request: get(url), params: o1Url }]),
  ...Object.entries({
    urlencoded: post(form(['a', '1 2'], ['é', '&'], ['a', ''], ['x+y', 'a%20b'], ['e', "!*'()~"], ['h', 'a\nb'])), urlencoded_put: post(form(['a', '1']), undefined, 'PUT'), urlencoded_patch: post(form(['a', '1']), undefined, 'PATCH'), urlencoded_delete: post(form(['a', '1']), undefined, 'DELETE'),
    urlencoded_charset: post(form(['A', '1']), undefined, 'POST', ['Content-Type', 'application/x-www-form-urlencoded; charset=utf-8']), raw: post(raw('hello é\r\n')), json: post(raw('{"a":1}', 'json')), empty: post(raw('')), file: post(file),
  }).flatMap(([id, request]) => Object.entries({ header: o1, header_hash: { ...o1, includeBodyHash: true }, url: o1Url, url_hash: { ...o1Url, includeBodyHash: true, signatureMethod: 'HMAC-SHA256' }, sha512_hash: { ...o1, includeBodyHash: true, signatureMethod: 'HMAC-SHA512' }, plain_hash: { ...o1, includeBodyHash: true, signatureMethod: 'PLAINTEXT' } }).map(([how, params]) => ({ id: 'body_' + id + '_' + how, request, params }))),
  { id: 'body_oauth_param', request: post(form(['oauth_token', 'old'], ['a', '1'])), params: o1Url },
];

const aws = { accessKey: 'AKIDEXAMPLE', secretKey: 'wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY', region: 'us-west-2', service: 'svc' };
const awsWays = { header: aws, s3: { ...aws, service: 's3' }, query: { ...aws, addAuthDataToQuery: true }, s3_query: { ...aws, service: 's3', addAuthDataToQuery: true } };
const awsv4 = [
  ...list(get(PLAIN, MINE), {
    ...awsWays, no_region: { ...aws, region: '' }, no_service: { ...aws, service: '' }, only_keys: { accessKey: aws.accessKey, secretKey: aws.secretKey }, token: { ...aws, sessionToken: 'tok/+==' }, token_query: { ...aws, addAuthDataToQuery: true, sessionToken: 'tok/+==' }, token_s3: { ...aws, service: 's3', sessionToken: 't' }, token_s3_query: { ...aws, service: 's3', addAuthDataToQuery: true, sessionToken: 't' }, query_text_flag: { ...aws, addAuthDataToQuery: 'true' },
  }),
  ...['https://bucket.s3.eu-west-1.amazonaws.com/a', 'http://localhost:4566/a', 'http://[::1]:4566/a'].map((url, i) => ({ id: 'host_' + i, request: get(url), params: { accessKey: 'a', secretKey: 'b' } })),
  ...Object.entries({
    root: 'http://example.com', empty_query: 'http://example.com/?', dots: 'http://example.com/a//b/../c/./d', dots_end: 'http://example.com/a/b/..', slash_end: 'http://example.com/a/b/', path_chars: 'http://example.com/a b/%C3%A9/%41%7e*!()+=:@$,;&', path_quote: "http://example.com/it's", path_escapes: 'http://example.com/a%2Fb/%25', port: 'https://example.com:8443/a', order: 'http://example.com/?b=2&a=1&b=1&B=3&a=&a-b=1&ab=2&a%20=3',
    query_chars: "http://example.com/?x=a%20b&y=%20%2B&z=é~*!'()/:@&k", query_plus: 'http://example.com/?x=a+b', query_equals: 'http://example.com/a?b=c=d&&e&=f', fragment: 'http://example.com/a?q#frag', signed_already: 'http://example.com/?X-Amz-Foo=1&X-Amz-Expires=60&z=1',
  }).flatMap(([id, url]) => Object.entries(awsWays).map(([how, params]) => ({ id: 'url_' + id + '_' + how, request: get(url), params }))),
  ...Object.entries({ raw: raw('hello é'), json: raw('{"a":1}', 'json'), urlencoded: form(['a', '1 2'], ['é', '&']), file, empty: raw('') })
    .flatMap(([id, body]) => Object.entries(awsWays).filter(([how]) => id === 'empty' || how !== 'query').map(([how, params]) => ({ id: 'body_' + id + '_' + how, request: post(body, 'http://example.com/a'), params }))),
  ...Object.entries({
    spaces: [['X-B', '  two   spaces  '], ['x-a', '1']], quoted: [['X-A', 'a "b  c"  d']], common: [['User-Agent', 'me'], ['Accept', 'a'], ['Empty', '']], unsigned: [['Range', 'bytes=0-1'], ['X-Amzn-Trace-Id', 't'], ['Connection', 'close'], ['Expect', 'x']], more: [['Cookie', 'c=1'], ['Cache-Control', 'no'], ['Accept-Encoding', 'gzip'], ['Content-Type', 'a/b'], ['X-Amz-Target', 'T'], ['Referer', 'r'], ['TE', 'x'], ['Origin', 'o']], replaced: [['x-amz-date', '1'], ['x-amz-security-token', 'o'], ['x-amz-content-sha256', 'q'], ['X-Z', '1']], host: [['Host', 'other.com']],
  }).flatMap(([id, headers]) => [{ id: 'headers_' + id, request: get(PLAIN, ...headers), params: aws }, ...(id === 'replaced' ? [] : [{ id: 'headers_' + id + '_query', request: get(PLAIN, ...headers), params: awsWays.query }])]),
  { id: 'lower_method', request: { ...get(), method: 'put' }, params: aws },
];

const grid = { accessToken: 'akab-access-token-xxx-xxxxxxxxxxxxxxxx', clientToken: 'akab-client-token-xxx-xxxxxxxxxxxxxxxx', clientSecret: 'xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx=', nonce: 'nonce-xx-xxxx-xxxx-xxxx-xxxxxxxxxxxx', timestamp: '20140321T19:34:21+0000' };
const edgegrid = [
  ...[['get', get(PLAIN, ['x-test1', 't1'], ['X-Test2', '  T  2 \t b '], ['X-Test3', ''], MINE)], ['post', post(raw('datadatadatadata'), undefined, 'POST', ['X-Test1', 'a'])]].flatMap(([how, request]) => list(request, {
    [how]: grid, [how + '_base_url']: { ...grid, baseURL: 'https://akaa-baseurl-xxx.luna.akamaiapis.net/' }, [how + '_base_url_path']: { ...grid, baseURL: 'http://other.net:8080/x/y' }, [how + '_base_url_bare']: { ...grid, baseURL: 'other.net' }, [how + '_base_url_empty']: { ...grid, baseURL: '' }, [how + '_own_time']: { ...grid, timestamp: '' },
    [how + '_headers']: { ...grid, headersToSign: 'X-Test1, x-test2,X-Test3,Missing' }, [how + '_headers_order']: { ...grid, headersToSign: 'X-Test2,X-Test1' }, [how + '_headers_list']: { ...grid, headersToSign: ['X-Test1', 'X-Test2'] }, [how + '_no_access_token']: { ...grid, accessToken: '' }, [how + '_no_client_token']: { ...grid, clientToken: '' }, [how + '_no_secret']: { ...grid, clientSecret: '' }, [how + '_nothing']: {},
    [how + '_max_body']: { ...grid, maxBodySize: 3 }, [how + '_max_body_text']: { ...grid, maxBodySize: '3' }, [how + '_max_body_zero']: { ...grid, maxBodySize: 0 }, [how + '_max_body_empty']: { ...grid, maxBodySize: '' },
  })),
  ...Object.entries({ put: post(raw('body'), undefined, 'PUT'), urlencoded: post(form(['a', '1 2'], ['é', '&'])), file: post(file), empty: post(raw('')), json: post(raw('{"a":1}', 'json')), long: post(raw('é'.repeat(70000))), padded: post(raw('  x\n')) }).map(([id, request]) => ({ id: 'body_' + id, request, params: grid })),
  { id: 'body_cut_inside_a_letter', request: post(raw('ééééé')), params: { ...grid, maxBodySize: 3 } },
  ...Object.entries({ port: 'https://example.com:8443/a?q=1 2#f', no_path: 'https://Example.com', empty_query: 'https://example.com/a?' }).map(([id, url]) => ({ id: 'url_' + id, request: get(url), params: grid })),
  { id: 'host_header_is_ignored', request: get(PLAIN, ['Host', 'other.com']), params: grid }, { id: 'lower_method', request: { ...get(), method: 'patch' }, params: grid },
];

const user = { username: 'Mufasa', password: 'Circle of Life' };
const ask = (challenge, status = 401) => [{ status, headers: [].concat(challenge).map(c => ['WWW-Authenticate', c]) }, { status: 200 }];
const BASE = 'Digest realm="r", nonce="n"';
const AUTH = ask(BASE + ', qop="auth"');
const digest = [
  ...Object.entries({ no_qop: BASE, auth: BASE + ', qop="auth"', auth_int: BASE + ', qop="auth-int"', empty_qop: BASE + ', qop=""', bare_qop: BASE + ', opaque="op", qop=auth', empty_opaque: BASE + ', opaque="", qop=auth', md5: BASE + ', algorithm=MD5, qop="auth"', no_space: 'Digest realm="r",nonce="n",qop="auth"', lower_case: 'digest REALM="r", Nonce="n", QOP="auth"', comma_in_value: 'Digest realm="a, b", nonce="n, x", qop="auth"', after_basic: ['Basic realm="x"', BASE + ', qop="auth"'], before_basic: BASE + ', qop="auth", Basic realm="x"', after_others: ['Negotiate', 'NTLM', BASE + ', qop="auth"'], only_basic: 'Basic realm="x"' })
    .map(([id, challenge]) => ({ id: 'challenge_' + id, request: get(PLAIN, MINE), params: user, replies: ask(challenge) })),
  { id: 'status_403', request: get(), params: user, replies: ask(BASE + ', qop="auth"', 403) }, { id: 'status_400', request: get(), params: user, replies: ask(BASE, 400) }, { id: 'status_200', request: get(), params: user, replies: ask(BASE, 200) }, { id: 'refused_twice', request: get(), params: user, replies: AUTH.slice(0, 1) },
  ...Object.entries({ no_retry: { ...user, disableRetryRequest: true }, no_retry_text: { ...user, disableRetryRequest: 'true' }, own_nonce: { ...user, nonce: 'N' }, own_realm: { ...user, realm: 'R' }, own_algorithm: { ...user, algorithm: 'SHA-256' }, own_qop: { ...user, qop: 'auth-int' }, own_count: { ...user, clientNonce: 'zz', nonceCount: '00000007' }, own_opaque: { ...user, opaque: 'zz' }, no_password: { username: 'u' }, numbers: { username: 1, password: 2 }, unicode: { username: 'ten', password: 'mậ' } })
    .map(([id, params]) => ({ id: 'params_' + id, request: get(), params, replies: AUTH })),
  { id: 'server_algorithm_loses_to_own', request: get(), params: { ...user, algorithm: 'MD5' }, replies: ask(BASE + ', algorithm=SHA-256, qop="auth"') },
  ...Object.entries({ plain: {}, auth: { qop: 'auth', nonceCount: '0000000a', clientNonce: 'cn', opaque: 'O' }, auth_int: { qop: 'auth-int', nonceCount: '00000001', clientNonce: 'cn' }, md5_sess: { algorithm: 'MD5-sess', qop: 'auth', nonceCount: '00000001', clientNonce: 'cn' }, sha256: { algorithm: 'SHA-256', qop: 'auth', nonceCount: '00000001', clientNonce: 'cn' }, sha256_sess: { algorithm: 'SHA-256-sess', qop: 'auth', nonceCount: '00000001', clientNonce: 'cn' }, sha512_256: { algorithm: 'SHA-512-256', qop: 'auth', nonceCount: '00000001', clientNonce: 'cn' }, sha512_256_sess: { algorithm: 'SHA-512-256-sess', qop: 'auth-int', nonceCount: '00000001', clientNonce: 'cn' } })
    .map(([id, params]) => ({ id: 'preset_' + id, request: get(PLAIN, MINE, ['X-A', '1']), params: { ...user, realm: 'R', nonce: 'N', ...params }, replies: [{ status: 200 }] })),
  { id: 'preset_no_username', request: get(PLAIN, MINE), params: { password: 'p', realm: 'R', nonce: 'N' }, replies: [{ status: 200 }] },
  ...Object.entries({ raw: raw('hello é'), urlencoded: form(['a', '1 2']), file, empty: raw('') }).map(([id, body]) => ({ id: 'auth_int_' + id, request: post(body), params: user, replies: ask(BASE + ', qop="auth-int"') })),
  ...Object.entries({ root: 'http://example.com', empty_query: 'http://example.com/a?', encoded: 'http://example.com/a b?c="d"#f' }).map(([id, url]) => ({ id: 'url_' + id, request: get(url), params: user, replies: AUTH })),
];

const u16 = text => Buffer.from(text, 'utf16le');
function type2({ pairs = [[2, u16('Domain')], [1, u16('Server')]], flags = 0xe28a8233 } = {}) {
  const target = u16('Domain');
  const info = Buffer.concat([...pairs.map(([id, value]) => { const head = Buffer.alloc(4); head.writeUInt16LE(id, 0); head.writeUInt16LE(value.length, 2); return Buffer.concat([head, value]); }), Buffer.alloc(4)]);
  const head = Buffer.alloc(56);
  head.write('NTLMSSP\0', 0, 'latin1'); head.writeUInt32LE(2, 8);
  head.writeUInt16LE(target.length, 12); head.writeUInt16LE(target.length, 14); head.writeUInt32LE(56, 16);
  head.writeUInt32LE(flags, 20); head.write('0123456789abcdef', 24, 'hex');
  head.writeUInt16LE(info.length, 40); head.writeUInt16LE(info.length, 42); head.writeUInt32LE(56 + target.length, 44);
  head.write('060070170000000f', 48, 'hex');
  return Buffer.concat([head, target, info]).toString('base64');
}
const windows = (options, last = { status: 200 }, status = 401) => [{ status, headers: [['WWW-Authenticate', 'NTLM']] }, { status, headers: [['WWW-Authenticate', 'NTLM ' + type2(options)]] }, last];
const person = { username: 'User', password: 'Password', domain: 'Domain', workstation: 'COMPUTER' };
const ntlm = [
  ...Object.entries({ full: person, no_domain: { ...person, domain: '', workstation: '' }, only_workstation: { username: 'u', password: 'p', workstation: 'ws' }, lower_case: { ...person, domain: 'domain', workstation: 'comp' }, backslash: { username: 'DOM\\user', password: 'p' }, backslash_with_domain: { username: 'DOM\\user', password: 'p', domain: 'X' }, at: { username: 'user@dom.com', password: 'p' }, at_with_domain: { username: 'user@dom.com', password: 'p', domain: 'X' }, unicode: { username: 'ÉLÈVE tên', password: 'mật khẩu', domain: 'd' }, no_password: { username: 'u' }, no_retry: { ...person, disableRetryRequest: true } })
    .map(([id, params]) => ({ id, request: get(PLAIN, MINE), params, replies: windows() })),
  ...Object.entries({ oem: windows({ flags: 0xe28a8232 }), timestamp: windows({ pairs: [[2, u16('Domain')], [7, Buffer.from('00803ed5deb19d01', 'hex')]] }), empty_target_info: windows({ pairs: [] }), status_403: windows({}, { status: 200 }, 403), refused: windows({}, { status: 401, headers: [['WWW-Authenticate', 'NTLM']] }), after_negotiate: [{ status: 401, headers: [['WWW-Authenticate', 'Negotiate'], ['WWW-Authenticate', 'NTLM']] }, ...windows().slice(1)], negotiate_same_line: [{ status: 401, headers: [['WWW-Authenticate', 'Negotiate, NTLM']] }, ...windows().slice(1)], only_basic: [{ status: 401, headers: [['WWW-Authenticate', 'Basic realm="x"']] }], ok_at_once: [{ status: 200 }] })
    .map(([id, replies]) => ({ id: 'reply_' + id, request: get(), params: person, replies })),
  { id: 'with_body', request: post(raw('hi')), params: person, replies: windows() },
];

export const cases = { basic, bearer, apikey, oauth2, jwt, asap, hawk, oauth1, awsv4, edgegrid, digest, ntlm };
