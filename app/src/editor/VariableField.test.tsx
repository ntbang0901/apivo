import { act, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Plus } from 'lucide-react';
import { useState } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { VisibleVariable } from '@/engine/api';
import { reveal } from '@/state/reveal';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../tests/engine';
import { ItemContext } from './place';
import type { Offer } from './Suggestions';
import { addTextActions, SETTLE } from './textActions';
import { VariableField } from './VariableField';

const run = vi.fn();
const enter = vi.fn();
const offers: Offer[] = ['Một', 'Hai'].map((name) => ({
  key: name,
  content: name,
  run: () => run(name),
}));
const host = { name: 'host', value: 'a.test', scope: 's', scopeName: 'Shop' } as VisibleVariable;

function Field() {
  const [value, setValue] = useState('');
  return (
    <VariableField
      label="Địa chỉ"
      value={value}
      onChange={setValue}
      variables={[host]}
      offers={offers}
      onEnter={enter}
    />
  );
}

const input = () => screen.getByRole('combobox');
/** jsdom cannot open a popover yet, so it treats the list as hidden. */
const hidden = true;
const chosen = () => screen.queryByRole('option', { selected: true, hidden })?.textContent;
const list = () => screen.queryByRole('listbox', { hidden });
const row = (name: string) => screen.getByText(name);

beforeEach(() => {
  vi.clearAllMocks();
  fakeEngine({ 'variables.dynamic': () => [] });
  render(<Field />);
});

describe("the caller's list inside the input", () => {
  it('before entering the list Enter still belongs to the field, and the list closes', async () => {
    await userEvent.type(input(), 'ab');
    expect(screen.getAllByRole('option', { hidden })).toHaveLength(2);
    expect(chosen()).toBeUndefined();
    expect(input()).not.toHaveAttribute('aria-activedescendant');
    await userEvent.keyboard('{Enter}');
    expect(enter).toHaveBeenCalledOnce();
    expect(run).not.toHaveBeenCalled();
    expect(list()).not.toBeInTheDocument();
  });

  it('arrows go into the list and past its end back to the input', async () => {
    await userEvent.type(input(), 'ab{ArrowDown}');
    expect(chosen()).toBe('Một');
    await userEvent.keyboard('{ArrowDown}');
    expect(chosen()).toBe('Hai');
    await userEvent.keyboard('{ArrowDown}');
    expect(chosen()).toBeUndefined();
    await userEvent.keyboard('{ArrowUp}{Enter}');
    expect(run).toHaveBeenCalledExactlyOnceWith('Hai');
    expect(enter).not.toHaveBeenCalled();
  });

  it('Esc closes, and typing shows it again from the start', async () => {
    await userEvent.type(input(), 'ab{ArrowDown}{Escape}');
    expect(list()).not.toBeInTheDocument();
    await userEvent.type(input(), 'c');
    expect(list()).toBeInTheDocument();
    expect(chosen()).toBeUndefined();
  });

  it('hovering a row does not make Enter pick it; clicking does', async () => {
    await userEvent.type(input(), 'ab');
    fireEvent.pointerMove(row('Hai'));
    await userEvent.keyboard('{Enter}');
    expect(run).not.toHaveBeenCalled();
    await userEvent.type(input(), 'c');
    await userEvent.click(row('Hai'));
    expect(run).toHaveBeenCalledExactlyOnceWith('Hai');
    expect(input()).toHaveFocus();
  });

  it('while typing a variable name only variables are suggested, the first preselected', async () => {
    await userEvent.type(input(), 'ab{{{{ho');
    expect(chosen()).toContain('host');
    await userEvent.keyboard('{Enter}');
    expect(input()).toHaveValue('ab{{host}}');
    expect(enter).not.toHaveBeenCalled();
    await userEvent.type(input(), '{{{{khong');
    expect(list()).not.toBeInTheDocument();
  });
});

describe('suggestions for the whole field', () => {
  function Path() {
    const [value, setValue] = useState('');
    return (
      <VariableField
        label="Đường dẫn"
        value={value}
        onChange={setValue}
        variables={[host]}
        suggestions={['$.items', '$.items[0]', '$.items[0].id']}
        onEnter={enter}
      />
    );
  }
  const path = () => screen.getByRole('combobox', { name: 'Đường dẫn' });
  beforeEach(() => {
    render(<Path />);
  });

  it('with a half-typed word Enter takes the first suggestion, and another Enter belongs to the field', async () => {
    await userEvent.type(path(), '$.it{Enter}');
    expect(path()).toHaveValue('$.items');
    expect(enter).not.toHaveBeenCalled();
    await userEvent.keyboard('{Enter}');
    expect(path()).toHaveValue('$.items');
    expect(enter).toHaveBeenCalledOnce();
  });

  it('after typing a whole suggestion Tab keeps the text even when longer suggestions exist', async () => {
    await userEvent.type(path(), '$.items');
    expect(list()).toBeInTheDocument();
    await userEvent.tab();
    expect(path()).toHaveValue('$.items');
    expect(path()).not.toHaveFocus();
  });

  it('after typing it whole you can still arrow down to a longer suggestion', async () => {
    await userEvent.type(path(), '$.items{ArrowDown}{Enter}');
    expect(path()).toHaveValue('$.items[0]');
  });
});

describe('secret input', () => {
  const shown = (text: string) => {
    const { container } = render(
      <VariableField label="Token" value={text} onChange={() => {}} variables={[host]} masked />,
    );
    return [...container.querySelectorAll('[class*="masked"]')].map((one) => one.textContent);
  };

  it('text typed directly is masked, while variable names stay readable', () => {
    expect(shown('mat khau')).toEqual(['mat khau']);
    expect(shown('a{{host}}b')).toEqual(['a', 'b']);
  });

  it('a half-typed variable name is not masked yet, and is once you move away without closing the braces', async () => {
    function Secret() {
      const [value, setValue] = useState('');
      return (
        <VariableField label="Token" value={value} onChange={setValue} variables={[host]} masked />
      );
    }
    const { container } = render(<Secret />);
    const masked = () =>
      [...container.querySelectorAll('[class*="masked"]')].map((one) => one.textContent).join('|');
    const field = screen.getByRole('combobox', { name: 'Token' });
    await userEvent.type(field, 'x {{{{ho');
    expect(masked()).toBe('x ');
    await userEvent.click(document.body);
    expect(masked()).toBe('x {{ho');
  });

  it('a password with two unclosed braces is still masked', () => {
    expect(shown('P{{ssw0rd')).toEqual(['P{{ssw0rd']);
  });
});

it('with variable suggestions off in settings, typing `{{` shows no list', async () => {
  useSettings.setState(({ editor }) => ({ editor: { ...editor, variableSuggestions: false } }));
  await userEvent.type(input(), '{{{{ho');
  expect(list()).not.toBeInTheDocument();
});

describe('variables are reachable by keyboard', () => {
  const spot = vi.fn();
  const trail = [{ from: 9, to: 12, tone: 'unknown' as const }];
  const place = () =>
    render(
      <VariableField
        label="URL"
        value="{{host}}/:id"
        onChange={() => {}}
        variables={[host]}
        spots={trail}
        onSpot={spot}
        onEnter={enter}
      />,
    );
  const url = () => screen.getByRole('combobox', { name: 'URL' });

  it('Tab goes from the input to each variable, and Enter opens its card instead of sending', async () => {
    place();
    await userEvent.click(url());
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'Open variable host' })).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    expect(screen.getByLabelText('Variable host')).toHaveAttribute('role', 'dialog');
    expect(enter).not.toHaveBeenCalled();
  });

  it('a path segment is also a stop, and Enter goes to its value cell', async () => {
    place();
    await userEvent.click(url());
    await userEvent.tab();
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'Go to the value of :id' })).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    expect(spot).toHaveBeenCalledWith(trail[0]);
  });

  it('a field keeping a pasted multiline block verbatim adds no stops', () => {
    render(
      <VariableField
        plain
        label="Tên"
        value={'{\n "a": {{host}}\n}'}
        onChange={() => {}}
        variables={[host]}
      />,
    );
    expect(screen.queryByRole('button', { name: 'Open variable host' })).toBeNull();
  });
});

it('being led to a word does not offer what to do with it, selecting it does', async () => {
  addTextActions([{ id: 'x', order: 1, title: () => 'Cất', icon: Plus, run: vi.fn() }]);
  const field = (
    <VariableField label="Tên" place="/name" value="host 2" variables={[]} onChange={vi.fn()} />
  );
  render(<ItemContext value="shop">{field}</ItemContext>);
  const input = screen.getByRole<HTMLTextAreaElement>('combobox', { name: 'Tên' });
  act(() => reveal({ id: 'shop', pointer: '/name', from: 0, to: 6, focus: true }));
  await vi.waitFor(() => expect(input.selectionEnd).toBe(6));
  fireEvent.select(input);
  await act(() => new Promise((done) => setTimeout(done, SETTLE + 50)));
  expect(screen.queryByRole('toolbar', { hidden })).toBeNull();
  input.setSelectionRange(0, 4);
  fireEvent.select(input);
  expect(await screen.findByRole('toolbar', { hidden })).toBeInTheDocument();
});
