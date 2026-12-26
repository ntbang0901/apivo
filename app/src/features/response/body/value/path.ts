import { type Path, steps } from '@/features/parts/jsonPath';

/** Đoạn JavaScript đọc giá trị đó trong script sau response. */
export const accessor = (path: Path): string => `pm.response.json()${steps(path)}`;

/** Tên gần nhất trên đường đi, để đặt tên cho biến. */
export function lastName(path: Path): string {
  const name = path.findLast((part) => typeof part === 'string');
  return typeof name === 'string' ? name : '';
}

/** Tên cho biết giá trị có thể là bí mật, nên không được tự ghi nó vào file của workspace. */
export const soundsSecret = (name: string): boolean =>
  /token|secret|passw|pwd|api.?key|credential|authori[sz]ation|cookie|session|jwt|private|mat.?khau|mật.?khẩu/i.test(
    name,
  );
