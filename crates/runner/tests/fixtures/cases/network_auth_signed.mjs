// Kiểu xác thực ký sẵn trước khi gửi: Hawk, OAuth 1, EdgeGrid, với nonce và giờ cố định.
import { createHash, createHmac } from 'node:crypto';
import { script } from '../helpers.mjs';

const auth = (type, values) => ({ type, [type]: Object.entries(values).map(([key, value]) => ({ key, value })) });
const json = { mode: 'raw', raw: '{"a":"ộ"}', options: { raw: { language: 'json' } } };
const form = {
  mode: 'urlencoded',
  urlencoded: [
    { key: 'x', value: 'y z' },
    { key: 'đ', value: '1' },
    { key: 'tắt', value: '1', disabled: true },
  ],
};

// Chữ ký có cả số cổng, mà server của bộ so mỗi lần chạy một cổng khác. Vì vậy phần lớn các ca này gửi tới một cổng cố
// định không ai nghe, rồi đọc header đã ký trong script test.
const nobody = 'http://127.0.0.1:1/p?b=2&a=1%20x&k=đ';
const signed = script('test', "console.log(pm.info.requestName, pm.request.headers.get('Authorization'), pm.request.headers.get('Content-Type'));");
const sign = (name, type, values, more) => ({ name, request: { method: 'GET', url: nobody, auth: auth(type, values), ...more } });
const authorization = script('test', "console.log(pm.info.requestName, pm.request.headers.get('Authorization'));");
const hawk = { authId: 'id', authKey: 'khóa', algorithm: 'sha256', nonce: 'nn', timestamp: '1700000000' };
const oauth1 = {
  consumerKey: 'ck',
  consumerSecret: 'cs',
  token: 'tk',
  tokenSecret: 'ts',
  signatureMethod: 'HMAC-SHA1',
  timestamp: '1700000000',
  nonce: 'nn',
  version: '1.0',
  addParamsToHeader: true,
};
// PLAINTEXT không băm địa chỉ, nên gửi được tới server của bộ so và xem được cả URL lẫn body.
const sent = (name, values, more) => ({
  name,
  request: { method: 'GET', url: '__BASE__/a?z=1', auth: auth('oauth1', { ...oauth1, signatureMethod: 'PLAINTEXT', ...values }), ...more },
});
const edgegrid = { accessToken: 'at', clientToken: 'ct', clientSecret: 'cs', nonce: 'nn', timestamp: '20260101T00:00:00+0000' };
/** Mỗi cặp là một request mà Postman ký theo cách không dùng được, và request ghi rõ điều người dùng muốn. */
const sameAsNext = ({ console }) => {
  for (let at = 0; at < console.length; at += 2) console[at][2] = console[at + 1][2];
};

export default [
  {
    name: 'hawk: ext, app, dlg và mã băm của body',
    collection: {
      event: [signed],
      item: [
        sign('A', 'hawk', hawk),
        sign('B', 'hawk', { ...hawk, algorithm: 'sha1', extraData: 'thêm "x"', app: 'app', delegation: 'dlg', user: 'u' }),
        sign('C', 'hawk', { ...hawk, includePayloadHash: true }, { method: 'POST', body: json }),
      ],
    },
  },
  {
    name: 'hawk: mã băm của body form tính cả Content-Type',
    why: 'Chuẩn Hawk băm Content-Type cùng với body. Postman băm lúc chưa đặt Content-Type nên server kiểm sẽ thấy sai',
    ours: ({ console }) => {
      const body = 'x=y%20z&%C4%91=1';
      const payload = createHash('sha256').update(`hawk.1.payload\napplication/x-www-form-urlencoded\n${body}\n`).digest('base64');
      const text = ['hawk.1.header', 1700000000, 'nn', 'POST', '/p?b=2&a=1%20x&k=%C4%91', '127.0.0.1', 1, payload, '', ''].join('\n');
      console[0][2] = `Hawk id="id", ts="1700000000", nonce="nn", hash="${payload}", mac="${createHmac('sha256', 'khóa').update(text).digest('base64')}"`;
    },
    collection: {
      event: [authorization],
      item: [sign('A', 'hawk', { ...hawk, includePayloadHash: true }, { method: 'POST', body: form })],
    },
  },
  {
    name: 'oauth1: realm, callback, verifier, mã băm của body, body form',
    collection: {
      event: [authorization],
      item: [
        sign('A', 'oauth1', oauth1),
        sign('B', 'oauth1', { ...oauth1, signatureMethod: 'HMAC-SHA256', realm: 'r', callback: 'http://cb/x?y=1', verifier: 'v' }),
        sign('C', 'oauth1', { ...oauth1, includeBodyHash: true }, { method: 'POST', body: json }),
        sign('D', 'oauth1', oauth1, { method: 'POST', body: form }),
        sign('E', 'oauth1', { ...oauth1, token: '', tokenSecret: '', addEmptyParamsToSign: true }),
      ],
    },
  },
  {
    name: 'oauth1: đặt tham số vào header, URL hoặc body form',
    collection: {
      item: [
        sent('A', {}),
        sent('B', { addParamsToHeader: false }),
        sent('C', { addParamsToHeader: false }, { method: 'POST', body: form }),
        sent('D', { addParamsToHeader: false }, { method: 'POST', body: json }),
      ],
    },
  },
  {
    name: 'hawk, oauth1: ô chưa chọn và ô bật tắt chứa chữ "false"',
    why: 'Chưa chọn cách ký thì Postman gửi chữ ký server không kiểm được, còn chữ "false" thì Postman coi là bật',
    ours: sameAsNext,
    collection: {
      event: [signed],
      item: [
        sign('A', 'hawk', { ...hawk, algorithm: undefined }),
        sign('A đúng', 'hawk', hawk),
        sign('B', 'hawk', { ...hawk, includePayloadHash: 'false' }, { method: 'POST', body: json }),
        sign('B đúng', 'hawk', { ...hawk, includePayloadHash: false }, { method: 'POST', body: json }),
        sign('C', 'oauth1', { ...oauth1, signatureMethod: undefined }),
        sign('C đúng', 'oauth1', oauth1),
        sign('D', 'oauth1', { ...oauth1, includeBodyHash: 'false' }),
        sign('D đúng', 'oauth1', { ...oauth1, includeBodyHash: false }),
      ],
    },
  },
  {
    name: 'oauth1: body form gõ tay cũng được đưa vào chữ ký',
    why: 'RFC 5849 mục 3.4.1.3.1 tính mọi body có Content-Type urlencoded, không riêng body do app dựng',
    ours: sameAsNext,
    collection: {
      event: [signed],
      item: [
        sign('A', 'oauth1', oauth1, {
          method: 'POST',
          header: [{ key: 'Content-Type', value: 'application/x-www-form-urlencoded' }],
          body: { mode: 'raw', raw: 'a=1&b=2' },
        }),
        sign('A đúng', 'oauth1', oauth1, {
          method: 'POST',
          header: [{ key: 'Content-Type', value: 'application/x-www-form-urlencoded' }],
          body: {
            mode: 'urlencoded',
            urlencoded: [
              { key: 'a', value: '1' },
              { key: 'b', value: '2' },
            ],
          },
        }),
      ],
    },
  },
  {
    name: 'edgegrid: ký body của POST, header được chọn và host trong baseURL',
    collection: {
      event: [authorization],
      item: [
        sign('A', 'edgegrid', edgegrid),
        sign(
          'B',
          'edgegrid',
          { ...edgegrid, baseURL: 'https://API.vidu.test/x', headersToSign: 'X-Mot, x-hai,X-Khong-Co' },
          {
            header: [
              { key: 'X-Hai', value: 'c' },
              { key: 'X-Mot', value: ' a   b ' },
            ],
          },
        ),
        sign('C', 'edgegrid', edgegrid, { method: 'POST', body: json }),
        sign('D', 'edgegrid', { ...edgegrid, maxBodySize: '5' }, { method: 'POST', body: json }),
        sign('E', 'edgegrid', edgegrid, { method: 'POST', body: form }),
        sign('F', 'edgegrid', edgegrid, { method: 'PUT', body: json }),
      ],
    },
  },
];
