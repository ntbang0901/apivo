import { isBuiltIn, readExpression } from '@/editor/expression';
import { splitTemplate } from '@/editor/template';
import type { BodyDoc, RequestDoc, VisibleVariable } from '@/engine/api';
import { valueText } from '@/state/localValues';
import { findVariable } from '@/state/variables';

/**
 * Tên các biến mà request dùng, theo thứ tự gặp lần đầu. `more` là những gì nó nhận từ cấp trên,
 * như header và xác thực. Biến có sẵn như `$guid` không tính, vì không ai phải đặt giá trị cho nó.
 */
export function usedNames(
  request: RequestDoc,
  more: unknown = null,
  variables: VisibleVariable[] = [],
): string[] {
  const { url, params, pathParams, headers, auth, body } = request;
  const names = new Set<string>();
  collect([url, params, pathParams, headers, auth, sentPart(body), more], names, variables);
  // Giá trị của biến lại có thể nhắc tới biến khác. Tập này dài thêm trong lúc đi hết nó.
  for (const name of names) {
    const variable = findVariable(variables, name);
    if (variable && !variable.secret) collect(valueText(variable.value), names, variables);
  }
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

function collect(value: unknown, names: Set<string>, variables: VisibleVariable[]): void {
  if (typeof value === 'string') {
    for (const { name } of splitTemplate(value)) {
      if (!name) continue;
      // Tên có sẵn dấu gạch đứng thì là đúng biến tên đó, không phải biến đi qua một hàm.
      const isWhole = findVariable(variables, name) !== undefined;
      const read = isWhole ? null : readExpression(name);
      for (const one of read?.variables ?? [name]) if (!isBuiltIn(one)) names.add(one);
    }
  } else if (Array.isArray(value)) {
    for (const item of value) collect(item, names, variables);
  } else if (value && typeof value === 'object') {
    if ('enabled' in value && value.enabled === false) return;
    const { description: _, ...rest } = value as Record<string, unknown>;
    collect(Object.values(rest), names, variables);
  }
}
