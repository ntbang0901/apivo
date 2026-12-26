import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { LocalValue, VariableDoc } from '@/engine/api';
import { useDocs } from '@/state/docs';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { appSettings, fillWorld } from '../../../tests/world';
import { VariablesEditor } from './VariablesEditor';

const row = (name: string, value: string, secret = false): VariableDoc => ({
  name,
  value: secret ? null : value,
  description: '',
  secret,
  enabled: true,
});

const own = (name: string, value: string, more: Partial<LocalValue> = {}): LocalValue => ({
  name,
  value,
  secret: false,
  removed: false,
  ...more,
});

const rows = [row('goc', 'chung'), row('cong', '80'), row('khoa', '', true)];
const local = [own('goc', 'rieng'), own('cong', '81'), own('khoa', '', { secret: true })];

beforeEach(() => {
  fillWorld();
  useDocs.setState({ docs: {} });
  useSession.setState({ workspace: { id: 'w', path: '/w', name: 'W' } as never });
});

/** Mục đã lưu trong file, để việc ghi vào file đi qua `item.read` và `item.save`. */
const show = (values: LocalValue[] = local) => {
  const doc = { kind: 'environment', name: 'Thử', variables: rows };
  const engine = fakeEngine({
    'variables.local': () => values,
    'item.read': () => ({ doc, revision: '1' }) as never,
    'item.save': () => ({ revision: '2' }) as never,
  });
  useSettings.setState({ ...appSettings(), variableColumns: 'two' });
  render(
    <>
      <VariablesEditor scope="e" rows={rows} onChange={vi.fn()} variables={[]} />
      <DialogHost />
      <ToastHost />
    </>,
  );
  return engine;
};

const current = (at: number) => screen.getByRole('combobox', { name: `Current, dòng ${at}` });

describe('bảng biến hai cột', () => {
  it('cất giá trị Current khi rời ô, và chỉ khi nó đổi', async () => {
    const engine = show([own('goc', 'rieng')]);
    await vi.waitFor(() => expect(current(1)).toHaveValue('rieng'));
    expect(current(2)).toHaveValue('');
    expect(current(2)).toHaveAttribute('placeholder', '80');

    await userEvent.click(current(1));
    await userEvent.tab();
    await userEvent.click(current(2));
    await userEvent.type(current(2), '8080');
    await userEvent.tab();

    expect(engine.paramsOf('variables.set')).toEqual([
      { scope: 'e', name: 'cong', value: '8080', secret: false },
    ]);
  });

  it('xóa trống ô Current là đặt giá trị rỗng, không phải quay về Initial', async () => {
    const engine = show([own('goc', 'rieng')]);
    await vi.waitFor(() => expect(current(1)).toHaveValue('rieng'));
    await userEvent.clear(current(1));
    await userEvent.tab();
    expect(engine.paramsOf('variables.set')).toEqual([
      { scope: 'e', name: 'goc', value: '', secret: false },
    ]);
  });

  it('Persist all hỏi trước, ghi vào file rồi mới bỏ Current, và chừa biến bí mật', async () => {
    const engine = show();
    await userEvent.click(await screen.findByRole('button', { name: 'Persist all' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Ghi vào file' }));

    expect(await screen.findByText('Đã ghi 2 giá trị vào Initial')).toBeVisible();
    expect(screen.getByText(/Bỏ qua 1 biến bí mật/)).toBeVisible();
    const [saved] = engine.paramsOf('item.save');
    expect((saved as { doc: { variables: VariableDoc[] } }).doc.variables).toEqual([
      row('goc', 'rieng'),
      row('cong', '81'),
      row('khoa', '', true),
    ]);
    const methods = engine.calls.map(({ method }) => method);
    expect(methods.indexOf('item.save')).toBeLessThan(methods.indexOf('variables.forget'));
    expect(engine.paramsOf('variables.forget')).toEqual([
      { scope: 'e', name: 'goc' },
      { scope: 'e', name: 'cong' },
    ]);
  });

  it('Reset all bỏ Current rồi hoàn tác được, và không đụng biến bí mật', async () => {
    const engine = show();
    await userEvent.click(await screen.findByRole('button', { name: 'Reset all' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Bỏ' }));
    expect(engine.paramsOf('variables.forget')).toEqual([
      { scope: 'e', name: 'goc' },
      { scope: 'e', name: 'cong' },
    ]);

    await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
    expect(engine.paramsOf('variables.set')).toEqual([
      { scope: 'e', name: 'goc', value: 'rieng', secret: false, removed: false },
      { scope: 'e', name: 'cong', value: '81', secret: false, removed: false },
    ]);
  });

  it('biến bí mật ghi rõ là không nằm trong file, chưa có Current thì không ghi được gì', async () => {
    show([]);
    expect(screen.getByText('Không nằm trong file')).toBeVisible();
    await vi.waitFor(() =>
      expect(screen.getByRole('button', { name: 'Persist all' })).toBeDisabled(),
    );
  });
});
