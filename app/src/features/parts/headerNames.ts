/** Names of commonly sent headers, to suggest while typing. */
export const HEADER_NAMES = [
  'Accept',
  'Accept-Encoding',
  'Accept-Language',
  'Access-Control-Request-Headers',
  'Access-Control-Request-Method',
  'Authorization',
  'Cache-Control',
  'Connection',
  'Content-Disposition',
  'Content-Encoding',
  'Content-Language',
  'Content-Length',
  'Content-Type',
  'Cookie',
  'Date',
  'Expect',
  'Forwarded',
  'Host',
  'Idempotency-Key',
  'If-Match',
  'If-Modified-Since',
  'If-None-Match',
  'If-Range',
  'If-Unmodified-Since',
  'Origin',
  'Pragma',
  'Prefer',
  'Proxy-Authorization',
  'Range',
  'Referer',
  'TE',
  'Traceparent',
  'Transfer-Encoding',
  'Upgrade',
  'User-Agent',
  'X-API-Key',
  'X-Correlation-ID',
  'X-CSRF-Token',
  'X-Forwarded-For',
  'X-Forwarded-Host',
  'X-Forwarded-Proto',
  'X-HTTP-Method-Override',
  'x-mock-match-request-body',
  'x-mock-match-request-headers',
  'x-mock-response-code',
  'x-mock-response-delay',
  'x-mock-response-id',
  'x-mock-response-name',
  'x-mock-scenario',
  'X-Request-ID',
  'X-Requested-With',
  'X-XSRF-Token',
];

const MEDIA = [
  'application/json',
  'application/xml',
  'application/x-www-form-urlencoded',
  'multipart/form-data',
  'text/plain',
  'text/html',
  'application/octet-stream',
  'application/problem+json',
  'application/graphql-response+json',
  'text/event-stream',
];

const VALUES: Record<string, string[]> = {
  accept: ['*/*', ...MEDIA],
  'content-type': MEDIA,
  'accept-encoding': ['gzip, deflate, br', 'gzip', 'identity'],
  'accept-language': ['vi', 'en', 'vi, en;q=0.8'],
  'cache-control': ['no-cache', 'no-store', 'max-age=0'],
  connection: ['keep-alive', 'close'],
  expect: ['100-continue'],
  pragma: ['no-cache'],
  prefer: ['return=minimal', 'return=representation', 'respond-async'],
  'x-requested-with': ['XMLHttpRequest'],
  'x-mock-match-request-body': ['true'],
  'x-mock-response-code': ['200', '201', '400', '401', '404', '409', '429', '500', '503'],
};

export const headerValues = (name: string) => VALUES[name.trim().toLowerCase()];

/** Differs by exactly one typo: one letter extra, missing or wrong, or two adjacent letters swapped. */
function isOneSlip(a: string, b: string): boolean {
  if (a.length > b.length) return isOneSlip(b, a);
  let at = 0;
  while (at < a.length && a[at] === b[at]) at++;
  if (a.length < b.length) return a.slice(at) === b.slice(at + 1);
  const isSwapped = a[at] === b[at + 1] && a[at + 1] === b[at];
  return a.slice(at + 1) === b.slice(at + 1) || (isSwapped && a.slice(at + 2) === b.slice(at + 2));
}

/** With a short name one different letter is already another name. */
const SHORTEST = 6;

/** The familiar header this name is probably a typo of. */
export function meantHeader(name: string): string | null {
  const typed = name.trim().toLowerCase();
  if (typed.length < SHORTEST) return null;
  const known = HEADER_NAMES.map((one) => one.toLowerCase());
  // Half typing a familiar name is not a typo yet.
  if (known.some((one) => one.startsWith(typed))) return null;
  return HEADER_NAMES[known.findIndex((one) => isOneSlip(typed, one))] ?? null;
}
