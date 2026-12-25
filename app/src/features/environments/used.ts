import { splitTemplate } from '@/editor/template';
import type { BodyDoc, RequestDoc } from '@/engine/api';

/**
 * Tên các biến mà request dùng, theo thứ tự gặp lần đầu. `more` là những gì nó nhận từ cấp trên,
 * như header và xác thực. Biến có sẵn như `$guid` không tính, vì không ai phải đặt giá trị cho nó.
 */
export function usedNames(request: RequestDoc, more: unknown = null): string[] {
  const { url, params, pathParams, headers, auth, body } = request;
  const names = new Set<string>();
  collect([url, params, pathParams, headers, auth, sentPart(body), more], names);
  return [...names];
}

function sentPart(body: BodyDoc): unknown {
  switch (body.type) {
    case 'none':
      return null;
    case 'form':
      return body.form;
    case 'multipart':
      return body.parts;
    case 'file':
      return body.file;
    case 'graphql':
      return [body.query, body.variables, body.operationName];
    default:
      return body.text;
  }
}

function collect(value: unknown, names: Set<string>): void {
  if (typeof value === 'string') {
    for (const { name } of splitTemplate(value)) {
      if (name && !name.startsWith('$')) names.add(name);
    }
  } else if (Array.isArray(value)) {
    for (const item of value) collect(item, names);
  } else if (value && typeof value === 'object') {
    if ('enabled' in value && value.enabled === false) return;
    const { description: _, ...rest } = value as Record<string, unknown>;
    collect(Object.values(rest), names);
  }
}
