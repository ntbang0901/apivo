import { Plus, Terminal } from 'lucide-react';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import type { PaletteReader, TypedRow } from '@/shell/registry';
import { readUrl } from '../parts/url';
import { isCurl, isTooMany, openCurl, titleFor } from './curl';
import { startRequest } from './start';

const METHOD = /^(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)\s+/i;
/** This machine: `:3000`, `localhost:3000`, `127.0.0.1`. Nobody types these to search for a name. */
const LOCAL = /^(localhost|\d{1,3}(\.\d{1,3}){3}|\[[\da-f:]+\])(:\d+)?([/?#]|$)/i;
const PORT_ONLY = /^:\d{2,5}([/?#]|$)/;
const DOMAIN = /^([a-z0-9-]+\.)+[a-z]{2,}(?<port>:\d+)?(?<path>[/?#]|$)/i;

export interface Address {
  method: string;
  url: string;
  /** Cannot be anything but an address. `readme.md` could be a name. */
  sure: boolean;
}

export function addressIn(text: string): Address | null {
  const method = METHOD.exec(text)?.[1]?.toUpperCase() ?? 'GET';
  const url = text.replace(METHOD, '').trim();
  // Addresses copied from elsewhere sometimes still have unencoded spaces after the host.
  if (/\s/.test(url.replace(/\{\{[^{}]*\}\}/g, '')) && !/^https?:\/\/[^\s/?#]+[/?#]/i.test(url)) {
    return null;
  }
  if (/^https?:\/\/[^\s/]/i.test(url) || /^\{\{[^{}]+\}\}\//.test(url)) {
    return { method, url, sure: true };
  }
  if (PORT_ONLY.test(url)) return { method, url: `http://localhost${url}`, sure: true };
  if (LOCAL.test(url)) return { method, url: `http://${url}`, sure: true };
  const domain = DOMAIN.exec(url)?.groups;
  return domain ? { method, url, sure: Boolean(domain.port || domain.path) } : null;
}

function readAddress(text: string): TypedRow | null {
  const found = addressIn(text);
  if (!found) return null;
  const { method, url, sure } = found;
  return {
    title: t('Create request {method} {url}', { method, url }),
    icon: Plus,
    action: t('Create'),
    first: sure,
    run: () => startRequest({ method, ...readUrl(url, { url: '', params: [], pathParams: [] }) }),
  };
}

async function readCurl(text: string): Promise<TypedRow | null> {
  if (!isCurl(text)) return null;
  const row = { icon: Terminal, action: t('Create'), first: true };
  try {
    const { requests, notes } = await call('curl.parse', { text });
    const [first] = requests;
    if (!first) return null;
    return {
      ...row,
      title: titleFor(requests),
      detail: `${first.method} ${first.url}`,
      action: isTooMany(requests) ? t('Import') : row.action,
      run: () => openCurl(requests, notes, text),
    };
  } catch (error) {
    return { ...row, title: t("Couldn't read the cURL command"), detail: errorMessage(error) };
  }
}

export const paletteReaders: PaletteReader[] = [
  { id: 'address', order: 10, read: readAddress },
  { id: 'curl', order: 20, read: readCurl },
];
