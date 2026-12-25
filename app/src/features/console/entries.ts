import type { ConsoleBody, ConsoleEntry, JsonValue } from '@/engine/api';
import { fold } from '@/search/match';

export type Filter = 'all' | 'error' | 'warn' | 'log' | 'network';

/** Các loại mà một dòng thuộc về. Lần gửi hỏng vừa là mạng vừa là lỗi. */
function kindsOf(body: ConsoleBody): Filter[] {
  switch (body.type) {
    case 'log':
      return [body.level === 'error' || body.level === 'warn' ? body.level : 'log'];
    case 'warning':
      return ['warn'];
    case 'traffic':
      return body.error ? ['network', 'error'] : ['network'];
    default:
      return ['error'];
  }
}

export const isError = ({ body }: ConsoleEntry) => kindsOf(body).includes('error');

const valueText = (value: JsonValue) => (typeof value === 'string' ? value : JSON.stringify(value));

/** Nội dung của dòng ở dạng chữ, để tìm và để chép. */
export function textOf({ body }: ConsoleEntry): string {
  switch (body.type) {
    case 'log':
      return body.values.map(valueText).join(' ');
    case 'warning':
      return body.text;
    case 'scriptError':
      return `${body.problem.name}: ${body.problem.message}`;
    case 'testFailed':
      return [body.test.name, body.test.message].filter(Boolean).join(': ');
    case 'traffic': {
      const last = body.hops.at(-1);
      return [last?.method, last?.url, body.error?.message ?? last?.response?.status]
        .filter((part) => part !== undefined)
        .join(' ');
    }
  }
}

export function isShown(entry: ConsoleEntry, filter: Filter, query: string): boolean {
  if (filter !== 'all' && !kindsOf(entry.body).includes(filter)) return false;
  return !query || fold(`${textOf(entry)} ${entry.name ?? ''}`).includes(fold(query));
}
