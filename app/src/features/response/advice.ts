import type { SendReport } from '@/engine/api';
import { openProxy } from '@/features/parts/openProxy';
import { formatDate, formatNumber, t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { undoable } from '../parts/undo';
import { send } from '../request/UrlBar';
import { jsonBodyOf } from './asJson';

export interface Step {
  label: string;
  run: () => void;
}

export interface Advice {
  text: string;
  steps: Step[];
}

/** What to look at next for this status code. `null` when there is nothing to do. */
export function adviceFor(id: string, { response }: SendReport): Advice | null {
  if (!response) return null;
  const { status, headers } = response;
  const header = (wanted: string) =>
    headers.find(({ name }) => name.toLowerCase() === wanted)?.value.trim() ?? '';
  const inRequest = (section: string, label: string): Step => ({
    label,
    run: () => showSection('request', id, section),
  });
  const inResponse = (section: string, label: string): Step => ({
    label,
    run: () => showSection('response', id, section),
  });
  const readBody = inResponse('body', t('View body'));
  const openAuth = inRequest('auth', t('Open Authorization'));
  const again: Step = { label: t('Send again'), run: () => void send(id) };

  switch (status) {
    case 301:
    case 302:
    case 303:
    case 307:
    case 308:
      return {
        text: t(
          'The new URL is in the Location header. The app only follows it when that is turned on in Settings.',
        ),
        steps: [
          inResponse('headers', t('View headers')),
          inRequest('settings', t('Open request settings')),
        ],
      };
    case 400:
    case 422:
      return {
        text: t('The response body usually says what is wrong.'),
        steps: [readBody, inRequest('body', t('Edit the body being sent'))],
      };
    case 401: {
      const [scheme] = header('www-authenticate').split(/[\s,]/);
      return {
        text: scheme
          ? t('The server asks for {scheme} sign-in.', { scheme })
          : t('Check the auth type and whether the token has expired.'),
        steps: [openAuth],
      };
    }
    case 403:
      return {
        text: t('Check whether the account or token in use has this permission.'),
        steps: [openAuth, readBody],
      };
    case 404:
      return {
        text: t('Check the path and the values of the variables in it.'),
        steps: [inRequest('params', t('Open Params')), readBody],
      };
    case 405: {
      const methods = header('allow')
        .split(',')
        .flatMap((one) => one.trim().toUpperCase() || []);
      return {
        text: methods.length
          ? t('The server accepts: {methods}.', { methods: methods.join(', ') })
          : t('Choose another method at the start of the URL bar.'),
        steps: methods.slice(0, MOST_METHODS).map((method) => ({
          label: t('Change to {method}', { method }),
          run: () => editDoc<'request'>(id, { method }),
        })),
      };
    }
    case 406:
      return {
        text: t('Change or remove the Accept header.'),
        steps: [inRequest('headers', t('Open Headers'))],
      };
    case 407:
      return {
        text: t('Enter the proxy username and password.'),
        steps: [{ label: t('Open proxy settings'), run: () => void openProxy(id) }],
      };
    case 409:
      return {
        text: t(
          'Fetch the latest version and try again. The body usually says what the conflict is.',
        ),
        steps: [readBody],
      };
    case 415:
      return {
        text: t('Choose the right body type, or change the Content-Type header.'),
        steps: [
          ...switchToJson(id),
          inRequest('body', t('Open Body')),
          inRequest('headers', t('Open Headers')),
        ],
      };
    case 429:
    case 503: {
      const wait = waitFrom(header('retry-after'));
      return { text: wait ?? t('Wait a moment, then send again.'), steps: [again] };
    }
  }
  if (status < 500 || status > 599) return null;
  return {
    text: t('The response body and the server log usually say why.'),
    steps: [readBody, again],
  };
}

const MOST_METHODS = 4;

/** The server wants JSON while the body is a form or text: convert at once. */
function switchToJson(id: string): Step[] {
  const doc = docOf(id)?.doc;
  const text = doc?.kind === 'request' ? jsonBodyOf(doc.body) : null;
  if (doc?.kind !== 'request' || text === null) return [];
  const run = () => {
    const { body, headers } = doc;
    // A typed header beats the type the app sets from the body, so turn off the one forcing another.
    const freed = headers.map((header) =>
      /^content-type$/i.test(header.name) && !/json/i.test(header.value ?? '')
        ? { ...header, enabled: false }
        : header,
    );
    editDoc<'request'>(id, { body: { ...body, type: 'json', text }, headers: freed });
    undoable(t('Body switched to JSON'), () => editDoc<'request'>(id, { body, headers }));
  };
  return [{ label: t('Switch the body to JSON'), run }];
}

/** `Retry-After` is seconds, or a moment in time. */
function waitFrom(value: string): string | null {
  if (/^\d+$/.test(value)) {
    return t('The server wants you to wait {count} {count:second|seconds} before sending again.', {
      count: formatNumber(Number(value)),
    });
  }
  const at = Date.parse(value);
  if (Number.isNaN(at)) return null;
  const time = formatDate(at, { dateStyle: 'medium', timeStyle: 'medium' });
  return t('The server wants you to wait until {time} before sending again.', { time });
}
