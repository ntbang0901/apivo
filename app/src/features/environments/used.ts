import { isBuiltIn, readExpression } from '@/editor/expression';
import { splitTemplate } from '@/editor/template';
import type { BodyDoc, VisibleVariable } from '@/engine/api';
import type { CommonDoc } from '@/features/parts/common';
import { valueText } from '@/state/localValues';
import { findVariable } from '@/state/variables';

/**
 * Names of the variables a request uses, in order of first appearance. `more` is what it inherits from
 * parents, like headers and authorization. Built-ins like `$guid` do not count, since nobody sets them.
 */
export function usedNames(
  item: CommonDoc & { body?: BodyDoc; message?: { text: string } },
  more: unknown = null,
  variables: VisibleVariable[] = [],
): string[] {
  const { url, params, pathParams, headers, auth, body, message } = item;
  const content = body ? sentPart(body) : message?.text;
  const names = new Set<string>();
  collect([url, params, pathParams, headers, auth, content, more], names, variables);
  // A variable's value can mention other variables. This set grows while being walked.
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
      // A name already containing a pipe is that very variable, not one passed through a function.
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
