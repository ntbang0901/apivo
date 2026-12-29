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

test('typing filters at once, and half typing only says it cannot run yet', async () => {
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

test('the first Esc clears the filter, the next closes the box', async () => {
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

test('clearing the filter with Esc does not reopen suggestions, so another Esc closes the box', async () => {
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

test('a too large body waits for Enter before filtering', async () => {
  applied.mockClear();
  const user = userEvent.setup();
  render(<Bar isLive={false} />);
  await user.type(screen.getByRole('combobox', { name: 'Filter expression' }), '$.a');
  await new Promise((done) => setTimeout(done, 400));
  expect(applied).not.toHaveBeenCalled();
  await user.keyboard('{Enter}');
  expect(applied).toHaveBeenCalledExactlyOnceWith('$.a', true, 'jsonpath');
});

test('pressing Enter right after typing keeps the error message, not overwritten by the delayed run', async () => {
  applied.mockClear();
  const user = userEvent.setup();
  render(<Bar />);
  await user.type(screen.getByRole('combobox', { name: 'Filter expression' }), '$.a[[{Enter}');
  expect(screen.getByRole('alert')).toBeVisible();
  await new Promise((done) => setTimeout(done, 400));
  expect(screen.getByRole('alert')).toBeVisible();
  expect(applied.mock.calls.filter(([, isAsked]) => !isAsked)).toEqual([]);
});

test('changing language after filtering filters again in the new language', async () => {
  applied.mockClear();
  const user = userEvent.setup();
  render(<Bar />);
  await user.type(screen.getByRole('combobox', { name: 'Filter expression' }), '.a{Enter}');
  await user.click(screen.getByText('jq'));
  await expect.poll(() => applied.mock.calls.at(-1)).toEqual(['.a', false, 'jq']);
});

test('for a large body that does not filter as you type, changing language leaves the Filter button usable', async () => {
  const user = userEvent.setup();
  render(<Bar isLive={false} />);
  await user.type(screen.getByRole('combobox', { name: 'Filter expression' }), '.a{Enter}');
  const button = screen.getByRole('button', { name: 'Filter' });
  expect(button).toBeDisabled();
  await user.click(screen.getByText('jq'));
  expect(button).toBeEnabled();
});
