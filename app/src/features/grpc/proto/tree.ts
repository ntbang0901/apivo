import { syntaxTree } from '@codemirror/language';
import type { EditorState } from '@codemirror/state';
import type { SyntaxNode } from '@lezer/common';
import type { Step } from './shape';

export const textOf = (state: EditorState, node: SyntaxNode): string =>
  state.sliceDoc(node.from, node.to);

/** The content of a JSON string, even half typed. */
export function unquote(text: string): string {
  try {
    return String(JSON.parse(text));
  } catch {
    return text.replace(/^"|"$/g, '');
  }
}

export const nameOfProperty = (state: EditorState, property: SyntaxNode): string => {
  const name = property.getChild('PropertyName');
  return name ? unquote(textOf(state, name)) : '';
};

/** The path from the root to an object or array. */
export function pathTo(state: EditorState, container: SyntaxNode): Step[] {
  const path: Step[] = [];
  for (let node = container; node.parent; node = node.parent) {
    if (node.parent.name === 'Array') path.unshift(null);
    if (node.parent.name === 'Property') path.unshift(nameOfProperty(state, node.parent));
  }
  return path;
}

/** The smallest object or array around this place. */
export function containerAt(state: EditorState, position: number): SyntaxNode | null {
  let node: SyntaxNode | null = syntaxTree(state).resolveInner(position, -1);
  while (node) {
    const inside = node.from < position && position <= node.to;
    if ((node.name === 'Object' || node.name === 'Array') && inside) {
      // Right after the closing sign is already outside.
      const closed = state.sliceDoc(node.to - 1, node.to) === (node.name === 'Object' ? '}' : ']');
      if (!(closed && position === node.to)) return node;
    }
    node = node.parent;
  }
  return null;
}
