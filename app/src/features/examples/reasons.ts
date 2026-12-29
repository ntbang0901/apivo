/** Standard names of common status codes, so users only type the number. */
const REASONS: Record<number, string> = {
  200: 'OK',
  201: 'Created',
  202: 'Accepted',
  204: 'No Content',
  206: 'Partial Content',
  301: 'Moved Permanently',
  302: 'Found',
  303: 'See Other',
  304: 'Not Modified',
  307: 'Temporary Redirect',
  308: 'Permanent Redirect',
  400: 'Bad Request',
  401: 'Unauthorized',
  403: 'Forbidden',
  404: 'Not Found',
  405: 'Method Not Allowed',
  406: 'Not Acceptable',
  408: 'Request Timeout',
  409: 'Conflict',
  410: 'Gone',
  412: 'Precondition Failed',
  413: 'Content Too Large',
  415: 'Unsupported Media Type',
  422: 'Unprocessable Content',
  429: 'Too Many Requests',
  500: 'Internal Server Error',
  501: 'Not Implemented',
  502: 'Bad Gateway',
  503: 'Service Unavailable',
  504: 'Gateway Timeout',
};

export const reasonOf = (status: number): string => REASONS[status] ?? '';

export const STATUSES: readonly string[] = Object.entries(REASONS).map(
  ([status, reason]) => `${status} ${reason}`,
);

export interface Status {
  status: number;
  reason: string;
}

export const showStatus = ({ status, reason }: Status): string =>
  [status || '', reason].join(' ').trim();

/**
 * Reads `404 Not Found`, or just `404`. The old code's standard name must not stick to the new code. `null`
 * when the text starts with a number that is not a code, like `20` or `2000`.
 */
export function readStatus(text: string): Status | null {
  const [, digits = '', rest = ''] = /^(\d*)(.*)$/s.exec(text.trim()) ?? [];
  if (digits && !/^[1-9]\d\d$/.test(digits)) return null;
  const status = Number(digits);
  return { status, reason: rest.trim() || reasonOf(status) };
}
