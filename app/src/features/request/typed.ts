import { Plus, Terminal } from 'lucide-react';
import type { RequestDoc } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import type { PaletteReader, TypedRow } from '@/shell/registry';
import { toast } from '@/ui/toast';
import { startRequest } from './start';
import { readUrl } from './url';

const METHOD = /^(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)\s+/i;
/** Máy này: `:3000`, `localhost:3000`, `127.0.0.1`. Không ai gõ những thứ này để tìm tên. */
const LOCAL = /^(localhost|\d{1,3}(\.\d{1,3}){3}|\[[\da-f:]+\])(:\d+)?([/?#]|$)/i;
const PORT_ONLY = /^:\d{2,5}([/?#]|$)/;
const DOMAIN = /^([a-z0-9-]+\.)+[a-z]{2,}(?<port>:\d+)?(?<path>[/?#]|$)/i;

export interface Address {
  method: string;
  url: string;
  /** Không thể là thứ gì khác ngoài một địa chỉ. `readme.md` thì có thể là tên. */
  sure: boolean;
}

export function addressIn(text: string): Address | null {
  const method = METHOD.exec(text)?.[1]?.toUpperCase() ?? 'GET';
  const url = text.replace(METHOD, '').trim();
  // Địa chỉ chép từ nơi khác có khi còn dấu cách chưa mã hóa ở sau tên máy.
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
    title: t('Tạo request {method} {url}', { method, url }),
    icon: Plus,
    action: t('Tạo'),
    first: sure,
    run: () => startRequest({ method, ...readUrl(url, { url: '', params: [], pathParams: [] }) }),
  };
}

interface Parsed {
  requests: RequestDoc[];
  /** Những phần của lệnh không đưa vào request được. */
  notes: { place: string; text: string }[];
}

// TODO: bỏ ép kiểu khi `curl.parse` có mặt trong `engine/api.ts`.
const parseCurl = call as unknown as (
  method: 'curl.parse',
  params: { text: string },
) => Promise<Parsed | null>;

/** Phần ruột chưa có bộ đọc cURL thì không hứa gì với người dùng. */
const isMissing = (error: unknown) =>
  error instanceof EngineError && error.message.includes('curl.parse');

async function readCurl(text: string): Promise<TypedRow | null> {
  if (!/^\$?\s*curl(\.exe)?\s+\S/i.test(text)) return null;
  const row = { icon: Terminal, action: t('Tạo'), first: true };
  try {
    const parsed = await parseCurl('curl.parse', { text });
    const [first] = parsed?.requests ?? [];
    if (!parsed || !first) return null;
    const { requests, notes } = parsed;
    return {
      ...row,
      title:
        requests.length > 1
          ? t('Tạo {count} request từ lệnh cURL', { count: requests.length })
          : t('Tạo request từ lệnh cURL'),
      detail: `${first.method} ${first.url}`,
      run: () => {
        for (const request of requests) startRequest(request);
        if (!notes.length) return;
        toast(t('Có phần của lệnh cURL chưa đưa vào request được'), {
          description: notes.map(({ text }) => text).join('\n'),
        });
      },
    };
  } catch (error) {
    if (isMissing(error)) return null;
    return { ...row, title: t('Chưa đọc được lệnh cURL'), detail: errorMessage(error) };
  }
}

export const paletteReaders: PaletteReader[] = [
  { id: 'address', order: 10, read: readAddress },
  { id: 'curl', order: 20, read: readCurl },
];
