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

describe('the raw request', () => {
  it('masks secrets until opened', () => {
    expect(hasSecret(sent)).toBe(true);
    expect(rawRequest(sent, false)).toBe(
      'POST /đơn?token=****&q=1 HTTP/1.1\nHost: a.vn\nAuthorization: ****\n\npin=****',
    );
    expect(rawRequest(sent, true)).toBe(
      'POST /đơn?token=that&q=1 HTTP/1.1\nHost: a.vn\nAuthorization: Bearer that\n\npin=1234',
    );
  });

  it('without a path it still sends a slash', () => {
    expect(rawRequest(hop({ url: 'http://a.vn' }), false)).toMatch(/^GET \/ HTTP/);
    expect(rawRequest(hop({ url: 'http://a.vn?a=1' }), false)).toMatch(/^GET \/\?a=1 HTTP/);
  });

  it('sent straight to a proxy the first line has the full address, while https goes through a tunnel', () => {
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

  it('HTTP/2 writes pseudo-fields instead of a first line', () => {
    const second = hop({ version: 'HTTP/2', response: hopResponse({ version: 'HTTP/2' }) });
    expect(rawRequest(second, false)).toMatch(
      /^:method: GET\n:scheme: https\n:authority: a.test\n:path: \/x\n/,
    );
    expect(rawResponse(second, false)).toMatch(/^:status: 200\n/);
  });
});

describe('the raw response', () => {
  it('says when the body is not text or is truncated', () => {
    const body = { text: null, masked: null, bytes: 2048, truncated: false };
    expect(rawResponse(hop({ response: hopResponse({ body }) }), false)).toContain(
      '<2 KB that is not text>',
    );
    const long = { text: 'a', masked: null, bytes: 2048, truncated: true };
    expect(rawResponse(hop({ response: hopResponse({ body: long }) }), false)).toContain(
      'a\n<more, the full body is 2 KB>',
    );
  });

  it('empty without a response', () => {
    expect(rawResponse(hop({ response: null }), true)).toBe('');
  });
});
