import type { MockDoc, MockHelper } from '@/engine/api';
import { editDoc } from '@/state/docs';

/** The mock's code files, paths relative to its folder. */
export const scenarioFile = (name: string) => `${name}.js`;
export const helperFile = (name: string) => `lib/${name}.js`;

export function codeOf(doc: MockDoc, file: string): string | undefined {
  const scenario = doc.scenarios.find((one) => scenarioFile(one.name) === file);
  if (scenario) return scenario.code ?? '';
  return doc.helpers?.find((one) => helperFile(one.name) === file)?.code;
}

export function writeCode(id: string, file: string, code: string): void {
  editDoc<'mock'>(id, (doc) =>
    doc.scenarios.some((one) => scenarioFile(one.name) === file)
      ? {
          scenarios: doc.scenarios.map((one) =>
            scenarioFile(one.name) === file ? { ...one, code } : one,
          ),
        }
      : {
          helpers: (doc.helpers ?? []).map((one) =>
            helperFile(one.name) === file ? { ...one, code } : one,
          ),
        },
  );
}

/**
 * The file holding the field at `pointer`, for example `/scenarios/0/code`. `undefined` when the field is not
 * code.
 */
export function fileAt(doc: MockDoc, pointer: string): string | undefined {
  const [, part, index, field] = pointer.split('/');
  if (field !== 'code') return undefined;
  const at = Number(index);
  const scenario = part === 'scenarios' ? doc.scenarios[at] : undefined;
  const helper = part === 'helpers' ? doc.helpers?.[at] : undefined;
  return scenario ? scenarioFile(scenario.name) : helper && helperFile(helper.name);
}

/** The reverse of `fileAt`. */
export function placeOfFile(doc: MockDoc, file: string): string | undefined {
  const scenario = doc.scenarios.findIndex((one) => scenarioFile(one.name) === file);
  if (scenario >= 0) return `/scenarios/${scenario}/code`;
  const helper = doc.helpers?.findIndex((one) => helperFile(one.name) === file) ?? -1;
  return helper >= 0 ? `/helpers/${helper}/code` : undefined;
}

export const setHelpers = (id: string, helpers: MockHelper[]): void =>
  editDoc<'mock'>(id, { helpers });

/** The file in an error place `default.js:12:5` or `lib/rest.js:3`. */
export function placeIn(at: string): { file: string; line: number } | null {
  const found = /^(.+?\.js):(\d+)(?::\d+)?$/.exec(at);
  return found?.[1] ? { file: found[1], line: Number(found[2]) } : null;
}

/** A sample address at the top of the file, after the opening comment lines. */
export function withEndpoint(code: string): { code: string; line: number } {
  const lines = code.split('\n');
  const start = lines.findIndex((line) => !line.trimStart().startsWith('//'));
  const at = start < 0 ? lines.length : start;
  lines.splice(at, 0, '// @endpoint GET /');
  return { code: lines.join('\n'), line: at + 1 };
}
