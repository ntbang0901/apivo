import { describe, expect, it } from 'vitest';
import { hop, hopResponse } from '../../../tests/report';
import { hasSecret, rawRequest, rawResponse } from './raw';

const sent = hop({
  method: 'POST',
  url: 'https://an:mk@a.vn/đơn?token=that&q=1#cuoi',
  maskedUrl: 'https://an:mk@a.vn/đơn?token=****&q=1#cuoi',
  headers: [
    { name: 'Host', value: 'a.vn', secret: false },
    { name: 'Authorization', value: 'Bearer that', secret: true },
  ],
  body: { text: 'pin=1234', masked: 'pin=****', bytes: 8, truncated: false },
});

describe('request nguyên văn', () => {
  it('che bí mật cho tới khi được mở', () => {
    expect(hasSecret(sent)).toBe(true);
    expect(rawRequest(sent, false)).toBe(
      'POST /đơn?token=****&q=1 HTTP/1.1\nHost: a.vn\nAuthorization: ****\n\npin=****',
    );
    expect(rawRequest(sent, true)).toBe(
      'POST /đơn?token=that&q=1 HTTP/1.1\nHost: a.vn\nAuthorization: Bearer that\n\npin=1234',
    );
  });

  it('không có đường dẫn thì vẫn gửi dấu gạch chéo', () => {
    expect(rawRequest(hop({ url: 'http://a.vn' }), false)).toMatch(/^GET \/ HTTP/);
    expect(rawRequest(hop({ url: 'http://a.vn?a=1' }), false)).toMatch(/^GET \/\?a=1 HTTP/);
  });

  it('gửi thẳng cho proxy thì dòng đầu có cả địa chỉ, còn https thì đi trong đường hầm', () => {
    const connection = {
      local: null,
      remote: null,
      reused: false,
      proxy: 'http://p:1',
      tls: null,
      mock: null,
    };
    expect(rawRequest(hop({ url: 'http://a.vn/x', connection }), false)).toMatch(
      /^GET http:\/\/a.vn\/x HTTP/,
    );
    expect(rawRequest(hop({ url: 'https://a.vn/x', connection }), false)).toMatch(/^GET \/x HTTP/);
  });

  it('HTTP/2 thì viết các trường giả thay cho dòng đầu', () => {
    const second = hop({ version: 'HTTP/2', response: hopResponse({ version: 'HTTP/2' }) });
    expect(rawRequest(second, false)).toMatch(
      /^:method: GET\n:scheme: https\n:authority: a.test\n:path: \/x\n/,
    );
    expect(rawResponse(second, false)).toMatch(/^:status: 200\n/);
  });
});

describe('response nguyên văn', () => {
  it('body không phải chữ hoặc bị cắt thì nói rõ', () => {
    const body = { text: null, masked: null, bytes: 2048, truncated: false };
    expect(rawResponse(hop({ response: hopResponse({ body }) }), false)).toContain(
      '<2 KB không phải là chữ>',
    );
    const long = { text: 'a', masked: null, bytes: 2048, truncated: true };
    expect(rawResponse(hop({ response: hopResponse({ body: long }) }), false)).toContain(
      'a\n<còn nữa, cả body nặng 2 KB>',
    );
  });

  it('chưa có response thì trống', () => {
    expect(rawResponse(hop({ response: null }), true)).toBe('');
  });
});
