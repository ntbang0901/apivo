import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import type { VisibleVariable } from '@/engine/api';
import { blankEnvironment } from '@/state/blank';
import { setTrial, TRIAL, trials } from '@/state/trials';
import { chooseEnvironment } from '@/state/variables';
import { type FakeEngine, fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { VariableCard } from './VariableCard';

let engine: FakeEngine;
const onClose = vi.fn();
/** jsdom chưa biết mở popover nên coi thẻ là đang ẩn. */
const hidden = true;
const button = (name: string) => screen.getByRole('button', { name, hidden });

const variable = (name: string, extra: Partial<VisibleVariable> = {}): VisibleVariable => ({
  name,
  value: 'x',
  secret: false,
  origin: 'environment',
  scope: 'env',
  scopeName: 'Máy tôi',
  shadowed: false,
  empty: false,
  ...extra,
});

const show = (name: string, variables: VisibleVariable[] = []) =>
  render(
    <VariableCard name={name} place={document.body} variables={variables} onClose={onClose} />,
  );

beforeEach(() => {
  vi.clearAllMocks();
  fillWorld([{ id: 'env', doc: { kind: 'environment', ...blankEnvironment('Máy tôi') } }]);
  chooseEnvironment('env');
  for (const name of Object.keys(trials())) setTrial(name, null);
  engine = fakeEngine();
});

it('biến chưa khai báo: giá trị thử chỉ nằm trong bộ nhớ', () => {
  show('mã đơn');
  const input = screen.getByLabelText('Giá trị thử');
  expect(button('Dùng thử')).toBeDisabled();
  fireEvent.change(input, { target: { value: '42 🎉' } });
  fireEvent.click(button('Dùng thử'));
  expect(trials()).toEqual({ 'mã đơn': '42 🎉' });
  expect(engine.calls.filter(({ method }) => method !== 'variables.dynamic')).toEqual([
    expect.objectContaining({ method: 'variables.functions' }),
  ]);
  expect(onClose).toHaveBeenCalledOnce();
});

it('đang gõ mà bấm hay Tab sang chỗ khác thì giá trị được giữ, còn Escape là bỏ', async () => {
  const typeIn = (label: string, value: string) =>
    fireEvent.change(screen.getByLabelText(label), { target: { value } });
  const place = document.body.appendChild(document.createElement('span'));
  const open = (name: string, variables: VisibleVariable[] = []) =>
    render(<VariableCard name={name} place={place} variables={variables} onClose={onClose} />);
  const outside = document.body.appendChild(document.createElement('button'));

  const first = open('mã đơn');
  typeIn('Giá trị thử', '42');
  fireEvent.keyDown(screen.getByLabelText('Giá trị thử'), { key: 'Escape' });
  fireEvent.pointerDown(outside);
  expect(trials()).toEqual({});
  first.unmount();

  const again = open('mã đơn');
  typeIn('Giá trị thử', '42');
  fireEvent.pointerDown(outside);
  expect(trials()).toEqual({ 'mã đơn': '42' });
  again.unmount();

  const third = open('mã khác');
  typeIn('Giá trị thử', '7');
  fireEvent.focusIn(outside, { relatedTarget: screen.getByLabelText('Giá trị thử') });
  expect(trials()).toEqual({ 'mã đơn': '42', 'mã khác': '7' });
  third.unmount();

  const second = open('host', [variable('host')]);
  fireEvent.pointerDown(outside);
  expect(engine.paramsOf('variables.set')).toEqual([]);
  second.unmount();

  const last = open('host', [variable('host')]);
  typeIn('Giá trị trên máy này', 'y');
  fireEvent.keyDown(screen.getByLabelText('Giá trị trên máy này'), { key: 'Enter', metaKey: true });
  await vi.waitFor(() =>
    expect(engine.paramsOf('variables.set')).toEqual([
      { scope: 'env', name: 'host', value: 'y', secret: false },
    ]),
  );
  last.unmount();
});

it('thêm giá trị đang thử vào một nơi thì thôi thử', async () => {
  setTrial('mã đơn', '42');
  show('mã đơn', [variable('mã đơn', { scope: TRIAL, value: '42' })]);
  fireEvent.click(button('Máy tôi'));
  await vi.waitFor(() => expect(trials()).toEqual({}));
  expect(engine.paramsOf('variables.keep')).toEqual([
    { scope: 'env', name: 'mã đơn', value: '42', secret: false },
  ]);
});

it('nói biến đang che giá trị nào, và không lộ giá trị bí mật', () => {
  show('token', [
    variable('token', { secret: true, value: null }),
    variable('token', { scope: 'c', scopeName: 'Cửa hàng', value: 'cũ', shadowed: true }),
  ]);
  expect(screen.getByText('Che giá trị ở Cửa hàng: cũ')).toBeInTheDocument();
  expect(screen.getByLabelText('Giá trị trên máy này')).toHaveAttribute('type', 'password');
  expect(screen.queryByText('Chưa có biến này')).toBeNull();
});

it('biến nằm trong một hàm thì sửa đúng biến còn thiếu', () => {
  show('token | hmacSha256(khóa)', [variable('token')]);
  expect(screen.getByText('khóa')).toBeInTheDocument();
  expect(screen.getByText('Rồi đưa qua: hmacSha256(khóa)')).toBeInTheDocument();
  expect(screen.getByLabelText('Giá trị thử')).toBeInTheDocument();
});
