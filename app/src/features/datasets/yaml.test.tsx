import { EditorView } from '@codemirror/view';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { fillMemory } from '@/state/memory';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
import { YamlTab } from './yaml';

const open = (id: string) => render(<YamlTab tab={{ type: 'datasetText', id }} />);
const shown = async () =>
  EditorView.findFromDOM(
    await screen.findByRole('textbox', { name: 'YAML content' }),
  ) as EditorView;
const save = () => screen.getByRole('button', { name: /Save/ });
const engineWith = (text: () => string) =>
  fakeEngine({ 'dataset.text': () => ({ text: text(), revision: '1' }) });

test('chữ YAML đang sửa dở được ghi lại để tải lại app không mất', async () => {
  const engine = engineWith(() => 'name: cũ');
  moveTo('a');
  fillMemory({ app: {}, workspace: {} }, 'a');
  open('d1');
  const editor = await shown();

  act(() =>
    editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: 'name: đang gõ' } }),
  );

  await vi.waitFor(() =>
    expect(engine.paramsOf('state.set').map((one) => JSON.stringify(one.value))).toContainEqual(
      expect.stringContaining('name: đang gõ'),
    ),
  );
});

test('mở lại app thì thấy đúng chữ đang sửa dở chứ không phải file', async () => {
  engineWith(() => 'name: cũ');
  moveTo('a');
  fillMemory(
    {
      app: {},
      workspace: {
        'dataset yaml text d2': { text: 'name: dở', saved: 'name: cũ', revision: '1' },
      },
    },
    'a',
  );
  open('d2');

  expect((await shown()).state.doc.toString()).toBe('name: dở');
  expect(save()).toBeEnabled();
});

test('hai workspace có cùng ID không lẫn chữ của nhau', async () => {
  let text = 'name: của a';
  engineWith(() => text);
  moveTo('a');
  fillMemory({ app: {}, workspace: {} }, 'a');
  const first = open('d3');
  const editor = await shown();
  act(() => editor.dispatch({ changes: { from: 0, insert: '# sửa\n' } }));
  first.unmount();

  text = 'name: của b';
  moveTo('b');
  fillMemory({ app: {}, workspace: {} }, 'b');
  open('d3');

  await vi.waitFor(async () => expect((await shown()).state.doc.toString()).toBe('name: của b'));
  expect(save()).toBeDisabled();
});

test('đọc lại từ file khi còn chữ chưa lưu thì hỏi trước', async () => {
  engineWith(() => 'name: cũ');
  moveTo('c');
  fillMemory({ app: {}, workspace: {} }, 'c');
  open('d4');
  render(<DialogHost onBroken={() => {}} />);
  const editor = await shown();
  act(() => editor.dispatch({ changes: { from: 0, insert: '# đang gõ\n' } }));

  await userEvent.click(screen.getByRole('button', { name: 'Reload from file' }));
  expect(await screen.findByText('Discard unsaved text?')).toBeInTheDocument();
  expect(editor.state.doc.toString()).toContain('# đang gõ');
  await userEvent.click(screen.getByRole('button', { name: 'Discard' }));

  await vi.waitFor(async () => expect((await shown()).state.doc.toString()).toBe('name: cũ'));
});
