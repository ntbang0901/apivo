import { undo } from '@codemirror/commands';
import { syntaxTree } from '@codemirror/language';
import { EditorView } from '@codemirror/view';
import { render, screen } from '@testing-library/react';
import { useRef, useState } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { CodeEditor } from '@/editor/CodeEditor';
import { EngineError } from '@/engine/client';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { type FormatKind, format, useFormatting } from '.';

function Composer({ kind, initial }: { kind: FormatKind; initial: string }) {
  const [text, setText] = useState(initial);
  const view = useRef<EditorView | null>(null);
  useFormatting('a', view, kind);
  return (
    <CodeEditor ref={view} label="Đang soạn" value={text} onChange={setText} language={kind} />
  );
}

beforeEach(() => {
  fillWorld();
  fakeEngine({
    'text.format': ({ text, indent }) => {
      try {
        return JSON.stringify(JSON.parse(text), null, indent);
      } catch {
        throw new EngineError({ code: 'refused', message: 'sai', detail: { line: 2, column: 4 } });
      }
    },
  });
});

/** Dấu `«` và `»` là hai đầu của vùng chọn. */
function open(kind: FormatKind, marked: string): EditorView {
  render(<Composer kind={kind} initial={marked.replace(/[«»]/g, '')} />);
  const editor = EditorView.findFromDOM(
    screen.getByLabelText('Đang soạn', { selector: 'section' }),
  );
  if (!editor) throw new Error('chưa có khung soạn');
  const anchor = Math.max(marked.indexOf('«'), 0);
  const head = marked.includes('»') ? marked.indexOf('»') - 1 : anchor;
  editor.dispatch({ selection: { anchor, head } });
  return editor;
}
const textOf = (view: EditorView) => view.state.doc.toString();

describe('làm đẹp khung đang soạn', () => {
  it('không chọn gì thì làm cả khung, con trỏ ở yên cạnh chữ cũ', async () => {
    const view = open('json', '{"a":1,"b«":[2]}');
    await format('a');
    expect(textOf(view)).toBe('{\n    "a": 1,\n    "b": [\n        2\n    ]\n}');
    expect(view.state.sliceDoc(view.state.selection.main.head)).toMatch(/^": \[/);
  });

  it('có chọn thì chỉ đụng tới phần đó, một lần hoàn tác là về như cũ', async () => {
    const start = '{\n  "a":[1,2],\n  "b":«{"c":3}»\n}';
    const view = open('json', start);
    await format('a');
    expect(textOf(view)).toBe('{\n  "a":[1,2],\n  "b":{\n      "c": 3\n  }\n}');
    undo(view);
    expect(textOf(view)).toBe(start.replace(/[«»]/g, ''));
  });

  it('HTML được thụt lại mà không đổi chữ nào', async () => {
    const view = open('html', '<ul><li>Sách</li><li>Vở</li></ul>');
    await format('a');
    expect(textOf(view)).toBe('<ul>\n    <li>Sách</li>\n    <li>Vở</li>\n</ul>');
  });

  it('chọn vài dòng của một object cũng làm được', async () => {
    const view = open('json', '{\n«  "a":1,"b":{"c":2},»\n  "d":3\n}');
    await format('a');
    expect(textOf(view)).toBe('{\n  "a": 1,\n  "b": {\n      "c": 2\n  },\n  "d":3\n}');
  });

  it('sai cú pháp thì giữ nguyên và đưa con trỏ tới chỗ sai', async () => {
    const view = open('json', '{\n"🙂" 1\n}');
    await format('a');
    expect(textOf(view)).toBe('{\n"🙂" 1\n}');
    expect(view.state.sliceDoc(view.state.selection.main.head)).toBe(' 1\n}');
  });

  it('truy vấn GraphQL làm được cả khung lẫn vài trường được chọn', async () => {
    const view = open('graphql', 'query{a{b c}}');
    await format('a');
    expect(textOf(view)).toBe('query {\n    a {\n        b\n        c\n    }\n}');
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: '{\n  d e\n}' },
      selection: { anchor: 4, head: 7 },
    });
    await format('a');
    expect(textOf(view)).toBe('{\n  d\n  e\n}');
  });

  it.each([
    ['graphql', '{ a(x: "y «    z» t") }'],
    ['json', '{ "a": "x «1,  2» y" }'],
    ['javascript', "log('Xin «    chào» bạn')"],
    ['javascript', "log('Xin «    chào');   x»()"],
    ['javascript', '// ghi  «chú   này»\nx()'],
    ['javascript', 'const a = /x «  y»/'],
    ['javascript', 'const a = `x «  y»`'],
  ] as const)('chọn một phần của chuỗi hay ghi chú thì không đụng: %s %s', async (kind, marked) => {
    const view = open(kind, marked);
    await vi.waitFor(() => expect(syntaxTree(view.state).topNode.firstChild).not.toBeNull());
    await format('a');
    expect(textOf(view)).toBe(marked.replace(/[«»]/g, ''));
  });

  it('code bên trong chuỗi mẫu vẫn làm đẹp được', async () => {
    const view = open('javascript', `const s = \`x  \${«a   +   b»}\``);
    await vi.waitFor(() => expect(syntaxTree(view.state).topNode.firstChild).not.toBeNull());
    await format('a');
    expect(textOf(view)).toBe(`const s = \`x  \${a + b}\``);
  });

  it('script giữ nguyên mọi chữ, chỉ đổi cách trình bày', async () => {
    const code = "pm.test('x',()=>{const a=b?.c??1;\nlet s=`a  b`;return a})";
    const view = open('javascript', code);
    await format('a');
    expect(textOf(view)).toContain('\n    const a = b?.c ?? 1;\n');
    expect(textOf(view)).toContain('`a  b`');
  });
});
