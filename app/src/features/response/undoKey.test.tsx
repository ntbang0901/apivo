import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { undoable } from '../parts/undo';
import { useUndoKey } from './undoKey';

function Pane() {
  useUndoKey();
  return (
    <>
      <input aria-label="ô gõ" />
      <button type="button">ngoài khung</button>
      <div data-half="response">
        <input aria-label="ô lọc" />
        {/* biome-ignore lint/a11y/useSemanticElements: giống vùng chữ chỉ đọc của khung response */}
        <div
          role="textbox"
          tabIndex={0}
          contentEditable
          aria-readonly="true"
          aria-label="chỉ đọc"
        />
      </div>
    </>
  );
}

const pressUndo = () => userEvent.keyboard('{Control>}z{/Control}{Meta>}z{/Meta}');
const stand = (role: string, name: string) => userEvent.click(screen.getByRole(role, { name }));

test('phím hoàn tác làm ngược được ở khung response, không giành phím của ô đang gõ', async () => {
  const undo = vi.fn();
  render(<Pane />);
  act(() => undoable('Đã xóa', undo, { quiet: true }));
  for (const [role, name] of [
    ['textbox', 'ô gõ'],
    ['textbox', 'ô lọc'],
    ['button', 'ngoài khung'],
  ] as const) {
    await stand(role, name);
    await act(pressUndo);
  }
  expect(undo).not.toHaveBeenCalled();
  await stand('textbox', 'chỉ đọc');
  await act(pressUndo);
  expect(undo).toHaveBeenCalledTimes(1);
});
