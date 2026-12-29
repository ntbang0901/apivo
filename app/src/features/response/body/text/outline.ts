/** The indent outline of the whole body, computed once so folding works without parsing. */
export interface Outline {
  /**
   * For each foldable line: the number (from 1) of the first line no longer inside it. 0 means nothing
   * inside.
   */
  ends: Uint32Array;
  /** How many levels this line is inside. */
  depths: Uint8Array;
}

const NEWLINE = 10;
const SPACE = 32;
const TAB = 9;

/**
 * `text` only uses `
 * ` for line breaks.
 */
export function outlineOf(text: string): Outline {
  let lines = 1;
  for (let at = text.indexOf('\n'); at >= 0; at = text.indexOf('\n', at + 1)) lines++;
  const ends = new Uint32Array(lines);
  const depths = new Uint8Array(lines);
  // Lines still open, outermost first.
  const open: { line: number; indent: number; filled: boolean }[] = [];
  let start = 0;
  for (let line = 1; line <= lines; line++) {
    let at = start;
    while (text.charCodeAt(at) === SPACE || text.charCodeAt(at) === TAB) at++;
    const isBlank = at >= text.length || text.charCodeAt(at) === NEWLINE;
    if (!isBlank) {
      const indent = at - start;
      for (let last = open.at(-1); last && last.indent >= indent; last = open.at(-1)) {
        if (last.filled) ends[last.line - 1] = line;
        open.pop();
      }
      const parent = open.at(-1);
      if (parent) parent.filled = true;
      depths[line - 1] = Math.min(open.length, 255);
      open.push({ line, indent, filled: false });
    }
    const end = text.indexOf('\n', at);
    start = end < 0 ? text.length : end + 1;
  }
  for (const { line, filled } of open) if (filled) ends[line - 1] = lines + 1;
  return { ends, depths };
}
