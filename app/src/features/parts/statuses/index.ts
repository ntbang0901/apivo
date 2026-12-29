import { t } from '@/i18n';

const TEXTS: Record<number, () => string> = {
  100: () => t('The server has the headers and is waiting for the body.'),
  101: () => t('The server agrees to switch protocols, for example to WebSocket.'),
  102: () => t('The server has the request and is still working on it.'),
  103: () =>
    t(
      'The server sent some headers early so resources can be preloaded. The real response follows.',
    ),
  200: () => t('The request succeeded.'),
  201: () => t('Something was created. Its URL is usually in the Location header.'),
  202: () => t('The server accepted the work but has not finished it.'),
  203: () => t('Success, but a proxy in between changed the content.'),
  204: () => t('Success, with nothing to return.'),
  205: () => t('Success. The server wants the sender to clear the form.'),
  206: () => t('Only part of the content, as asked by the Range header.'),
  207: () => t('Each operation in the request has its own result. See the body.'),
  208: () => t('These items were already listed earlier in the response.'),
  226: () => t('The content is the difference from a version you already have.'),
  300: () => t('There are several versions and the server did not pick one.'),
  301: () => t('This URL has moved permanently.'),
  302: () => t('Temporarily available at another URL.'),
  303: () => t('The result is at another URL. Fetch it with GET.'),
  304: () => t('The content has not changed since your copy, so the server did not resend it.'),
  305: () => t('A proxy is required. This code is no longer used.'),
  307: () => t('Temporarily moved. Keep the same method and body.'),
  308: () => t('Moved permanently. Keep the same method and body.'),
  400: () => t('The server could not understand this request.'),
  401: () => t('The server does not know who you are: credentials are missing, wrong or expired.'),
  402: () => t('Payment is required, or a quota has run out.'),
  403: () => t('The server knows who you are but does not allow this.'),
  404: () => t('There is nothing at this URL.'),
  405: () => t('The URL exists but does not accept this method.'),
  406: () => t('The server has no content type that matches the Accept header.'),
  407: () => t('A proxy in between requires you to sign in.'),
  408: () => t('The server gave up waiting for the whole request.'),
  409: () =>
    t(
      'The request conflicts with the current state, such as a duplicate name or an outdated version.',
    ),
  410: () => t('This used to exist and was removed permanently.'),
  411: () => t('The server requires a Content-Length header.'),
  412: () => t('A condition in a header such as If-Match is no longer true.'),
  413: () => t('The body is larger than the server accepts.'),
  414: () => t('The URL is longer than the server accepts.'),
  415: () => t('The server does not accept this content type in the body.'),
  416: () => t('The requested Range is outside the content.'),
  417: () => t('The server could not meet the Expect header.'),
  418: () =>
    t(
      'A teapot cannot brew coffee. This code began as a joke and is sometimes used to block bots.',
    ),
  421: () =>
    t(
      'The request reached the wrong server, usually because a connection was shared between domains.',
    ),
  422: () => t('The body was readable but the values in it are not valid.'),
  423: () => t('The resource is locked.'),
  424: () => t('This failed because something it depends on failed.'),
  425: () => t('The server will not process a request sent this early in the TLS handshake.'),
  426: () => t('The server requires a newer protocol. See the Upgrade header.'),
  428: () =>
    t('The server requires a condition such as If-Match to prevent accidental overwrites.'),
  429: () => t('Too many requests were sent in a period of time.'),
  431: () => t('The headers are too large, often because of a long cookie or token.'),
  451: () => t('Blocked for legal reasons.'),
  499: () =>
    t('The sender closed the connection before the server finished. An nginx-specific code.'),
  500: () => t('The server hit an error while handling this request.'),
  501: () => t('The server does not support this feature.'),
  502: () => t('A gateway got a bad answer from the server behind it.'),
  503: () => t('The server is overloaded or under maintenance.'),
  504: () => t('A gateway waited too long for the server behind it.'),
  505: () => t('The server does not accept this HTTP version.'),
  506: () => t('The server is misconfigured and loops while choosing content.'),
  507: () => t('The server is out of storage.'),
  508: () => t('The server found itself in an endless loop.'),
  510: () => t('The request lacks an extension the server needs.'),
  511: () => t('This network requires you to sign in, often public Wi-Fi.'),
  520: () => t('Cloudflare got an unexpected answer from the origin server.'),
  521: () => t('The origin server refused the connection from Cloudflare.'),
  522: () => t('Cloudflare timed out connecting to the origin server.'),
  523: () => t('Cloudflare could not reach the origin server.'),
  524: () => t('Cloudflare connected, but the origin server answered too slowly.'),
  525: () => t('The TLS handshake between Cloudflare and the origin server failed.'),
  526: () => t('Cloudflare does not trust the origin server certificate.'),
};

/** The HTTP standard says to read an unknown code by its first digit. */
const CLASSES: Record<number, () => string> = {
  1: () => t('Interim information. The real response follows.'),
  2: () => t('The request succeeded.'),
  3: () => t('One more step is needed, usually at another URL.'),
  4: () => t('The server found something wrong with the request.'),
  5: () => t('The server failed. The request itself may be fine.'),
};

/** One sentence saying what this status code means. */
export function explainStatus(status: number): string {
  const known = TEXTS[status] ?? CLASSES[Math.floor(status / 100)];
  return known?.() ?? t('This code is not part of the HTTP standard.');
}
