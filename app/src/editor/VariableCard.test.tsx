import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import type { VisibleVariable } from '@/engine/api';
import { blankEnvironment } from '@/state/blank';
import { setTrial, TRIAL, trials } from '@/state/trials';
import { chooseEnvironment } from '@/state/variables';
import { type FakeEngine, fakeEngine } from '../../tests/engine';
import { fakeVault, vaultItem } from '../../tests/vault';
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
  fromVault: null,
  ...extra,
});

const show = (name: string, variables: VisibleVariable[] = [], place = document.body) =>
  render(<VariableCard name={name} place={place} variables={variables} onClose={onClose} />);
const outside = (tag: 'span' | 'button') => document.body.appendChild(document.createElement(tag));

beforeEach(() => {
  vi.clearAllMocks();
  fillWorld([{ id: 'env', doc: { kind: 'environment', ...blankEnvironment('Máy tôi') } }]);
  chooseEnvironment('env');
  for (const name of Object.keys(trials())) setTrial(name, null);
  engine = fakeEngine();
});

it('biến chưa khai báo: giá trị thử chỉ nằm trong bộ nhớ', () => {
  show('mã đơn');
  const input = screen.getByLabelText('Temporary value');
  expect(button('Try it')).toBeDisabled();
  fireEvent.change(input, { target: { value: '42 🎉' } });
  fireEvent.click(button('Try it'));
  expect(trials()).toEqual({ 'mã đơn': '42 🎉' });
  expect(JSON.stringify(engine.calls)).not.toContain('42');
  expect(onClose).toHaveBeenCalledOnce();
});

it('đang gõ mà bấm hay Tab sang chỗ khác thì giá trị được giữ, còn Escape là bỏ', async () => {
  const typeIn = (label: string, value: string) =>
    fireEvent.change(screen.getByLabelText(label), { target: { value } });
  const place = outside('span');
  const open = (name: string, variables: VisibleVariable[] = []) => show(name, variables, place);
  const elsewhere = outside('button');

  const first = open('mã đơn');
  typeIn('Temporary value', '42');
  fireEvent.keyDown(screen.getByLabelText('Temporary value'), { key: 'Escape' });
  fireEvent.pointerDown(elsewhere);
  expect(trials()).toEqual({});
  first.unmount();

  const again = open('mã đơn');
  typeIn('Temporary value', '42');
  fireEvent.pointerDown(elsewhere);
  expect(trials()).toEqual({ 'mã đơn': '42' });
  again.unmount();

  const third = open('mã khác');
  typeIn('Temporary value', '7');
  fireEvent.focusIn(elsewhere, { relatedTarget: screen.getByLabelText('Temporary value') });
  expect(trials()).toEqual({ 'mã đơn': '42', 'mã khác': '7' });
  third.unmount();

  const second = open('host', [variable('host')]);
  fireEvent.pointerDown(elsewhere);
  expect(engine.paramsOf('variables.set')).toEqual([]);
  second.unmount();

  const last = open('host', [variable('host')]);
  typeIn('Value on this machine', 'y');
  fireEvent.keyDown(screen.getByLabelText('Value on this machine'), {
    key: 'Enter',
    metaKey: true,
  });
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
  expect(screen.getByText('Hides the value in Cửa hàng: cũ')).toBeInTheDocument();
  expect(screen.getByLabelText('Value on this machine')).toHaveAttribute('type', 'password');
  expect(screen.queryByText('No such variable yet')).toBeNull();
});

it('biến nằm trong một hàm thì sửa đúng biến còn thiếu', () => {
  show('token | hmacSha256(khóa)', [variable('token')]);
  expect(screen.getByText('khóa')).toBeInTheDocument();
  expect(screen.getByText('Then applies: hmacSha256(khóa)')).toBeInTheDocument();
  expect(screen.getByLabelText('Temporary value')).toBeInTheDocument();
});

it('mục của két nằm trong một hàm: điền ngay ở đây, bấm sang chỗ khác vẫn được cất', async () => {
  const vault = fakeVault([vaultItem('khóa', { hasValue: false })]);
  show('token | hmacSha256(vault: khóa)', [variable('token')], outside('span'));
  expect(screen.getByText('No value in the vault')).toBeInTheDocument();
  expect(screen.getByText('Then applies: hmacSha256(vault: khóa)')).toBeInTheDocument();
  // Két có trang riêng để đổi tên và xem nơi dùng.
  expect(screen.queryByRole('button', { name: 'Rename…', hidden })).toBeNull();
  fireEvent.change(screen.getByLabelText('Value in the vault'), { target: { value: 'k-1' } });
  fireEvent.pointerDown(outside('button'));
  await vi.waitFor(() =>
    expect(vault.paramsOf('vault.setValue')).toEqual([{ id: 'id khóa', value: 'k-1' }]),
  );
  expect(onClose).toHaveBeenCalledOnce();
});

it('biến của môi trường lấy giá trị từ két thì nói rõ mục nào', () => {
  fakeVault([vaultItem('Khóa thanh toán')]);
  show('khóa', [variable('khóa', { secret: true, value: null, fromVault: 'Khóa thanh toán' })]);
  expect(screen.getByText('Taken from “Khóa thanh toán” in the vault')).toBeInTheDocument();
  expect(screen.getByText('Máy tôi')).toBeInTheDocument();
  expect(screen.getByLabelText('Value in the vault')).toBeInTheDocument();
  expect(
    screen.queryByText('Changes this machine only. The shared file stays as it is.'),
  ).toBeNull();
});
