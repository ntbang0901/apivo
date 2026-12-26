/**
 * Đoạn script phải thay để đọc một biến thay cho giá trị viết thẳng: cả chuỗi chứa phần đang chọn,
 * hoặc con số đang chọn. `null` khi chỗ đó không phải một giá trị trọn vẹn.
 */
export function literalAround(
  code: string,
  from: number,
  to: number,
): { from: number; to: number } | null {
  const chosen = code.slice(from, to);
  const [before, after] = [code[from - 1] ?? '', code[to] ?? ''];
  const isInQuotes = /['"`]/.test(before) && before === after && !chosen.includes(before);
  if (isInQuotes && !chosen.includes('${')) return { from: from - 1, to: to + 1 };
  const isWhole =
    /^(-?\d+(\.\d+)?|(['"])(?:(?!\3).)*\3)$/s.test(chosen) && !/[\w.$]/.test(before + after);
  return isWhole ? { from, to } : null;
}

export const readsVariable = (name: string): string => `pm.variables.get(${JSON.stringify(name)})`;
