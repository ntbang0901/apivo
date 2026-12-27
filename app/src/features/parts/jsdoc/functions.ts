import { ensureSyntaxTree, language, syntaxTree } from '@codemirror/language';
import { type EditorState, Facet } from '@codemirror/state';
import type { SyntaxNode } from '@lezer/common';
import { type DocComment, readComment } from './comment';

/** Script của cấp khác, mà hàm nó để lại gọi được từ script đang soạn. */
export interface OuterScript {
  /** Tên nơi chứa script, để nói hàm khai ở đâu. */
  from: string;
  code: string;
}

export interface Documented {
  /** Như lúc gọi: `tong` hay `kho.doi`. */
  name: string;
  params: string[];
  doc: DocComment | null;
  /** `null` là khai ngay trong script đang soạn. */
  from: string | null;
}

/** Cấp gần nhất đứng đầu. */
export const outerScripts = Facet.define<readonly OuterScript[], readonly OuterScript[]>({
  combine: (values) => values.flat(),
});

interface Definition extends Omit<Documented, 'from'> {
  /** Sống sang script chạy sau, như Postman: chỉ biến gán mà không khai báo. */
  isGlobal: boolean;
}

type Text = (node: SyntaxNode) => string;

function children(node: SyntaxNode): SyntaxNode[] {
  const found: SyntaxNode[] = [];
  for (let child = node.firstChild; child; child = child.nextSibling) found.push(child);
  return found;
}

/** `a.b.c` thành `['a', 'b', 'c']`. `null` khi có khúc không đọc được tên, như `a[0].b`. */
function path(node: SyntaxNode, text: Text): string[] | null {
  if (node.name === 'VariableName') return [text(node)];
  const { firstChild: object, lastChild: property } = node;
  if (node.name !== 'MemberExpression' || property?.name !== 'PropertyName' || !object) return null;
  const head = path(object, text);
  return head && [...head, text(property)];
}

export function calledName(node: SyntaxNode, text: Text): string | null {
  const parts = path(node, text);
  if (!parts) return null;
  return (parts[0] === 'globalThis' ? parts.slice(1) : parts).join('.');
}

function paramsOf(list: SyntaxNode | null, text: Text): string[] {
  if (!list) return [];
  const groups: SyntaxNode[][] = [[]];
  for (const child of children(list)) {
    if (child.name === ',') groups.push([]);
    else if (child.name !== '(' && child.name !== ')') groups.at(-1)?.push(child);
  }
  return groups.flatMap((group) => {
    const [first, last] = [group[0], group.at(-1)];
    return first && last ? [text({ from: first.from, to: last.to } as SyntaxNode)] : [];
  });
}

/** Những hàm khai ở ngoài cùng của một script. */
function definitions(root: SyntaxNode, text: Text): Definition[] {
  const found: Definition[] = [];
  const locals = new Set<string>();

  const add = (name: string, holder: SyntaxNode, at: SyntaxNode, isGlobal: boolean) => {
    const before = at.prevSibling;
    const doc = before?.name === 'BlockComment' ? readComment(text(before)) : null;
    found.push({ name, params: paramsOf(holder.getChild('ParamList'), text), doc, isGlobal });
  };
  const value = (name: string, node: SyntaxNode, at: SyntaxNode, isGlobal: boolean) => {
    if (node.name === 'ArrowFunction' || node.name === 'FunctionExpression') {
      add(name, node, at, isGlobal);
    } else if (node.name === 'ObjectExpression') {
      for (const property of node.getChildren('Property')) {
        const key = property.getChild('PropertyDefinition');
        if (!key || property.getChild('get') || property.getChild('set')) continue;
        const inside = `${name}.${text(key)}`;
        if (property.getChild('ParamList')) add(inside, property, property, isGlobal);
        else if (property.lastChild) value(inside, property.lastChild, property, isGlobal);
      }
    }
  };

  for (const node of children(root)) {
    if (node.name === 'FunctionDeclaration') {
      const name = node.getChild('VariableDefinition');
      if (!name) continue;
      locals.add(text(name));
      add(text(name), node, node, false);
    } else if (node.name === 'VariableDeclaration') {
      let name = '';
      for (const child of children(node)) {
        if (child.name === 'VariableDefinition') {
          name = text(child);
          locals.add(name);
        } else if (child.name === 'Equals' && name && child.nextSibling) {
          value(name, child.nextSibling, node, false);
        }
      }
    } else if (node.name === 'ExpressionStatement') {
      const assignment = node.getChild('AssignmentExpression');
      const target = assignment?.firstChild;
      const name = target && calledName(target, text);
      if (!assignment?.getChild('Equals') || !assignment.lastChild || !name) continue;
      value(name, assignment.lastChild, node, !locals.has(name.split('.')[0] ?? ''));
    }
  }
  return found;
}

export const textOf =
  (state: EditorState): Text =>
  ({ from, to }) =>
    state.sliceDoc(from, to);

export const treeOf = (state: EditorState) =>
  ensureSyntaxTree(state, state.doc.length, 50) ?? syntaxTree(state);

const parsed = new Map<string, Definition[]>();

function outerDefinitions(state: EditorState, code: string): Definition[] {
  const parser = state.facet(language)?.parser;
  if (!parser) return [];
  let found = parsed.get(code);
  if (!found) {
    if (parsed.size > 40) parsed.clear();
    found = definitions(parser.parse(code).topNode, ({ from, to }) => code.slice(from, to));
    parsed.set(code, found);
  }
  return found;
}

/** Mọi hàm gọi được trong script đang soạn. Trùng tên thì bản gần nhất thắng. */
export function known(state: EditorState): Documented[] {
  const found = new Map<string, Documented>();
  const keep = ({ isGlobal: _, ...one }: Definition, from: string | null) => {
    if (!found.has(one.name)) found.set(one.name, { ...one, from });
  };
  for (const one of definitions(treeOf(state).topNode, textOf(state))) keep(one, null);
  for (const { from, code } of state.facet(outerScripts)) {
    for (const one of outerDefinitions(state, code)) if (one.isGlobal) keep(one, from);
  }
  return [...found.values()];
}

/** Lời gọi mà con trỏ đang đứng trong phần tham số, và đang ở tham số thứ mấy. */
export function callAt(
  state: EditorState,
  pos: number,
): { name: string; index: number; open: number } | null {
  // Khoảng trắng sau dấu phẩy của lời gọi chưa đóng ngoặc không thuộc nút nào của nó.
  const back = state.sliceDoc(0, pos).trimEnd().length;
  let node: SyntaxNode | null = treeOf(state).resolveInner(back, -1);
  for (; node; node = node.parent) {
    if (node.name !== 'ArgList' || pos <= node.from) continue;
    if (node.lastChild?.name === ')' && pos >= node.to) continue;
    const callee = node.parent?.name === 'CallExpression' ? node.parent.firstChild : null;
    const name = callee && calledName(callee, textOf(state));
    if (!name) continue;
    const commas = node.getChildren(',').filter(({ from }) => from < pos);
    return { name, index: commas.length, open: node.from };
  }
  return null;
}
