import type { MockDoc, MockHelper } from '@/engine/api';
import { editDoc } from '@/state/docs';

/** Các file code của mock, đường dẫn tính từ thư mục của nó. */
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

export const setHelpers = (id: string, helpers: MockHelper[]): void =>
  editDoc<'mock'>(id, { helpers });

/** File trong chỗ lỗi `default.js:12:5` hay `lib/rest.js:3`. */
export function placeIn(at: string): { file: string; line: number } | null {
  const found = /^(.+?\.js):(\d+)(?::\d+)?$/.exec(at);
  return found?.[1] ? { file: found[1], line: Number(found[2]) } : null;
}

/** Một địa chỉ mẫu đứng đầu file, sau các dòng chú thích mở đầu. */
export function withEndpoint(code: string): { code: string; line: number } {
  const lines = code.split('\n');
  const start = lines.findIndex((line) => !line.trimStart().startsWith('//'));
  const at = start < 0 ? lines.length : start;
  lines.splice(at, 0, '// @endpoint GET /');
  return { code: lines.join('\n'), line: at + 1 };
}
