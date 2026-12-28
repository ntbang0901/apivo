import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useCallback, useState } from 'react';
import { expect, test, vi } from 'vitest';
import type { Expression } from '../state';
import { FilterBar } from './FilterBar';
import type { Shape } from './shape';
import type { FilterLanguage } from './suggest';

const applied = vi.fn();
const closed = vi.fn();

const NO_KEYS: Shape = {};
const BOOKS: Shape = { '': ['items', 'total'] };

function Bar({ isLive = true, shape = NO_KEYS }: { isLive?: boolean; shape?: Shape }) {
  const [draft, setDraft] = useState('');
  const [filter, setFilter] = useState<Expression | null>(null);
  const [language, setLanguage] = useState<FilterLanguage>('jsonpath');
  const loadShape = useCallback(async () => shape, [shape]);
  return (
    <FilterBar
      isMarkup={false}
      isLive={isLive}
      draft={draft}
      language={language}
      filter={filter}
      results={filter ? 2 : null}
      problem={filter?.text.endsWith('[') ? { message: 'thiếu dấu ]', at: null } : null}
      isLoading={false}
      recent={[]}
      loadShape={loadShape}
      input={{ current: null }}
      onDraft={setDraft}
      onLanguage={setLanguage}
      onApply={(used, isAsked) => {
        applied(used.text, isAsked, used.language);
        setFilter(used);
      }}
      onClear={() => setFilter(null)}
      onClose={closed}
    />
  );
}

test('gõ là lọc ngay, gõ dở thì chỉ nói chưa chạy được', async () => {
  applied.mockClear();
  const user = userEvent.setup();
  render(<Bar />);
  const input = screen.getByRole('combobox', { name: 'Filter expression' });
  await user.type(input, '$.items');
  await expect.poll(() => applied.mock.calls.at(-1)).toEqual(['$.items', false, 'jsonpath']);
  await user.type(input, '[[');
  await expect.poll(() => screen.queryByText("Can't filter yet")).not.toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
  await user.keyboard('{Enter}');
  expect(applied.mock.calls.at(-1)).toEqual(['$.items[', true, 'jsonpath']);
  expect(screen.getByRole('alert')).toHaveTextContent('thiếu dấu ]');
});

test('Esc lần đầu bỏ lọc, lần nữa mới đóng ô', async () => {
  closed.mockClear();
  const user = userEvent.setup();
  render(<Bar />);
  const input = screen.getByRole('combobox', { name: 'Filter expression' });
  await user.type(input, '$.a');
  await expect.poll(() => screen.queryByText('2 results')).not.toBeNull();
  await user.keyboard('{Escape}');
  expect(input).toHaveValue('');
  expect(screen.queryByText('2 results')).toBeNull();
  expect(closed).not.toHaveBeenCalled();
  await user.keyboard('{Escape}');
  expect(closed).toHaveBeenCalledOnce();
});

test('bỏ lọc bằng Esc thì không mở lại gợi ý, nên Esc lần nữa là đóng ô', async () => {
  closed.mockClear();
  const user = userEvent.setup();
  render(<Bar shape={BOOKS} />);
  const input = screen.getByRole('combobox', { name: 'Filter expression' });
  await user.type(input, '$.xyz{Escape}');
  expect(input).toHaveValue('');
  expect(screen.queryByRole('listbox')).toBeNull();
  await user.keyboard('{Escape}');
  expect(closed).toHaveBeenCalledOnce();
});

test('body quá lớn thì đợi Enter mới lọc', async () => {
  applied.mockClear();
  const user = userEvent.setup();
  render(<Bar isLive={false} />);
  await user.type(screen.getByRole('combobox', { name: 'Filter expression' }), '$.a');
  await new Promise((done) => setTimeout(done, 400));
  expect(applied).not.toHaveBeenCalled();
  await user.keyboard('{Enter}');
  expect(applied).toHaveBeenCalledExactlyOnceWith('$.a', true, 'jsonpath');
});

test('bấm Enter ngay sau khi gõ thì lời báo lỗi ở lại, không bị lượt lọc theo nhịp gõ đè lên', async () => {
  applied.mockClear();
  const user = userEvent.setup();
  render(<Bar />);
  await user.type(screen.getByRole('combobox', { name: 'Filter expression' }), '$.a[[{Enter}');
  expect(screen.getByRole('alert')).toBeVisible();
  await new Promise((done) => setTimeout(done, 400));
  expect(screen.getByRole('alert')).toBeVisible();
  expect(applied.mock.calls.filter(([, isAsked]) => !isAsked)).toEqual([]);
});

test('đổi ngôn ngữ sau khi đã lọc thì lọc lại bằng ngôn ngữ mới', async () => {
  applied.mockClear();
  const user = userEvent.setup();
  render(<Bar />);
  await user.type(screen.getByRole('combobox', { name: 'Filter expression' }), '.a{Enter}');
  await user.click(screen.getByText('jq'));
  await expect.poll(() => applied.mock.calls.at(-1)).toEqual(['.a', false, 'jq']);
});

test('body lớn không lọc theo nhịp gõ thì đổi ngôn ngữ xong nút Lọc bấm được', async () => {
  const user = userEvent.setup();
  render(<Bar isLive={false} />);
  await user.type(screen.getByRole('combobox', { name: 'Filter expression' }), '.a{Enter}');
  const button = screen.getByRole('button', { name: 'Filter' });
  expect(button).toBeDisabled();
  await user.click(screen.getByText('jq'));
  expect(button).toBeEnabled();
});
