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
/** jsdom chưa biết mở popover nên coi danh sách là đang ẩn. */
const hidden = true;
const chosen = () => screen.queryByRole('option', { selected: true, hidden })?.textContent;
const list = () => screen.queryByRole('listbox', { hidden });
const row = (name: string) => screen.getByText(name);

beforeEach(() => {
  vi.clearAllMocks();
  fakeEngine({ 'variables.dynamic': () => [] });
  render(<Field />);
});

describe('danh sách của nơi gọi trong ô nhập', () => {
  it('chưa vào danh sách thì Enter vẫn là việc của ô, và danh sách đóng lại', async () => {
    await userEvent.type(input(), 'ab');
    expect(screen.getAllByRole('option', { hidden })).toHaveLength(2);
    expect(chosen()).toBeUndefined();
    expect(input()).not.toHaveAttribute('aria-activedescendant');
    await userEvent.keyboard('{Enter}');
    expect(enter).toHaveBeenCalledOnce();
    expect(run).not.toHaveBeenCalled();
    expect(list()).not.toBeInTheDocument();
  });

  it('mũi tên đi vào danh sách rồi đi hết thì về lại ô nhập', async () => {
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

  it('Esc đóng, gõ tiếp thì hiện lại từ đầu', async () => {
    await userEvent.type(input(), 'ab{ArrowDown}{Escape}');
    expect(list()).not.toBeInTheDocument();
    await userEvent.type(input(), 'c');
    expect(list()).toBeInTheDocument();
    expect(chosen()).toBeUndefined();
  });

  it('rê chuột qua một dòng không làm Enter chọn dòng đó, bấm thì mới chọn', async () => {
    await userEvent.type(input(), 'ab');
    fireEvent.pointerMove(row('Hai'));
    await userEvent.keyboard('{Enter}');
    expect(run).not.toHaveBeenCalled();
    await userEvent.type(input(), 'c');
    await userEvent.click(row('Hai'));
    expect(run).toHaveBeenCalledExactlyOnceWith('Hai');
    expect(input()).toHaveFocus();
  });

  it('đang gõ tên biến thì chỉ gợi ý biến, dòng đầu được chọn sẵn', async () => {
    await userEvent.type(input(), 'ab{{{{ho');
    expect(chosen()).toContain('host');
    await userEvent.keyboard('{Enter}');
    expect(input()).toHaveValue('ab{{host}}');
    expect(enter).not.toHaveBeenCalled();
    await userEvent.type(input(), '{{{{khong');
    expect(list()).not.toBeInTheDocument();
  });
});

describe('gợi ý cho cả ô', () => {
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

  it('gõ dở thì Enter lấy gợi ý đầu, và Enter lần nữa là việc của ô', async () => {
    await userEvent.type(path(), '$.it{Enter}');
    expect(path()).toHaveValue('$.items');
    expect(enter).not.toHaveBeenCalled();
    await userEvent.keyboard('{Enter}');
    expect(path()).toHaveValue('$.items');
    expect(enter).toHaveBeenCalledOnce();
  });

  it('gõ đủ một gợi ý thì Tab giữ nguyên chữ dù còn gợi ý dài hơn', async () => {
    await userEvent.type(path(), '$.items');
    expect(list()).toBeInTheDocument();
    await userEvent.tab();
    expect(path()).toHaveValue('$.items');
    expect(path()).not.toHaveFocus();
  });

  it('gõ đủ rồi vẫn xuống danh sách chọn gợi ý dài hơn được', async () => {
    await userEvent.type(path(), '$.items{ArrowDown}{Enter}');
    expect(path()).toHaveValue('$.items[0]');
  });
});

describe('ô nhập bí mật', () => {
  const shown = (text: string) => {
    const { container } = render(
      <VariableField label="Token" value={text} onChange={() => {}} variables={[host]} masked />,
    );
    return [...container.querySelectorAll('[class*="masked"]')].map((one) => one.textContent);
  };

  it('chữ gõ thẳng bị che, còn tên biến vẫn đọc được', () => {
    expect(shown('mat khau')).toEqual(['mat khau']);
    expect(shown('a{{host}}b')).toEqual(['a', 'b']);
  });

  it('tên biến đang gõ dở thì chưa che, gõ xong đi chỗ khác mà chưa đóng ngoặc thì che', async () => {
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

  it('mật khẩu có hai ngoặc nhọn không đóng vẫn bị che', () => {
    expect(shown('P{{ssw0rd')).toEqual(['P{{ssw0rd']);
  });
});

it('tắt gợi ý biến trong cài đặt thì gõ `{{` không hiện danh sách', async () => {
  useSettings.setState(({ editor }) => ({ editor: { ...editor, variableSuggestions: false } }));
  await userEvent.type(input(), '{{{{ho');
  expect(list()).not.toBeInTheDocument();
});

describe('biến đi tới được bằng phím', () => {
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

  it('Tab từ ô gõ tới từng biến, Enter mở thẻ của nó chứ không gửi', async () => {
    place();
    await userEvent.click(url());
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'Open variable host' })).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    expect(screen.getByLabelText('Variable host')).toHaveAttribute('role', 'dialog');
    expect(enter).not.toHaveBeenCalled();
  });

  it('đoạn đường dẫn cũng là một chỗ dừng, Enter đi tới ô giá trị của nó', async () => {
    place();
    await userEvent.click(url());
    await userEvent.tab();
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'Go to the value of :id' })).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    expect(spot).toHaveBeenCalledWith(trail[0]);
  });

  it('ô giữ nguyên khối nhiều dòng vừa dán thì không thêm chỗ dừng', () => {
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
