import { jsonPath, type Path } from '@/features/parts/jsonPath';
import { accessor, soundsSecret } from './path';

/** Object dài hơn mức này thì so từng chữ chỉ làm script khó đọc. */
const LONGEST = 2000;

interface Checked {
  code: string;
  /** Chỉ kiểm tra kiểu, vì giá trị trông như bí mật hoặc quá dài. */
  onlyKind: boolean;
}

/** Đoạn `pm.test` kiểm tra đúng giá trị này. `raw` là chữ JSON của nó. */
export function checkFor(path: Path, raw: string): Checked {
  const kind = kindOf(raw);
  const onlyKind = raw.length > LONGEST || holdsSecret(path, kind, raw);
  const claim = onlyKind
    ? `to.be.${/^[ao]/.test(kind) ? 'an' : 'a'}('${kind}')`
    : `to.eql(${raw.replace(/\n/g, '\n  ')})`;
  const title = JSON.stringify(jsonPath(path));
  const code = `pm.test(${title}, () => {\n  pm.expect(${accessor(path)}).${claim};\n});\n`;
  return { code, onlyKind };
}

/** Script nằm trong file của workspace, nên không được chép vào đó thứ có thể là bí mật. */
function holdsSecret(path: Path, kind: string, raw: string): boolean {
  if (kind === 'object' || kind === 'array') {
    const names = raw.matchAll(/"((?:[^"\\]|\\.)*)"\s*:/g);
    if ([...names].some(([, name = '']) => soundsSecret(name))) return true;
  } else if (kind !== 'string') return false;
  return path.some((part) => typeof part === 'string' && soundsSecret(part));
}

function kindOf(raw: string): 'object' | 'array' | 'string' | 'number' | 'boolean' | 'null' {
  if (raw.startsWith('{')) return 'object';
  if (raw.startsWith('[')) return 'array';
  if (raw.startsWith('"')) return 'string';
  if (raw === 'null') return 'null';
  return raw === 'true' || raw === 'false' ? 'boolean' : 'number';
}

/** Nối đoạn mới vào cuối script, cách một dòng trống. */
export function append(script: string, code: string): string {
  const before = script.trimEnd();
  return before ? `${before}\n\n${code}` : code;
}
