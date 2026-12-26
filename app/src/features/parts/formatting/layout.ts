interface Change {
  from: number;
  to: number;
  insert: string;
}

const isBlank = (char: string | undefined) => char !== undefined && /\s/.test(char);

function skipBlank(text: string, from: number): number {
  let at = from;
  while (isBlank(text[at])) at++;
  return at;
}

/**
 * Những khoảng trắng phải đổi để `old` thành `next`. Đổi từng khoảng thì con trỏ đứng yên cạnh chữ
 * cũ. `null` khi hai bên khác nhau cả ở chữ, tức là không còn chỉ là trình bày lại.
 */
export function layoutChanges(old: string, next: string): Change[] | null {
  const changes: Change[] = [];
  let from = 0;
  let nextFrom = 0;
  for (;;) {
    const to = skipBlank(old, from);
    const nextTo = skipBlank(next, nextFrom);
    const insert = next.slice(nextFrom, nextTo);
    if (old.slice(from, to) !== insert) changes.push({ from, to, insert });
    if (old[to] !== next[nextTo]) return null;
    if (to === old.length) return changes;
    from = to + 1;
    nextFrom = nextTo + 1;
  }
}
