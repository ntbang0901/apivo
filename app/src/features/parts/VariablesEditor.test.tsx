import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Doc, EnvironmentDoc, LocalValue, VariableDoc } from '@/engine/api';
import { blankEnvironment } from '@/state/blank';
import { docOf, useDocs } from '@/state/docs';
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
const show = (values: LocalValue[] = local, more: Parameters<typeof fakeEngine>[0] = {}) => {
  const doc = { kind: 'environment', name: 'Thử', variables: rows };
  const engine = fakeEngine({
    'variables.local': () => values,
    'item.read': () => ({ doc, revision: '1' }) as never,
    'item.save': () => ({ revision: '2' }) as never,
    ...more,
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

  it('ô biến mất khi con trỏ còn ở trong thì chữ đang gõ vẫn được cất', async () => {
    const engine = show([]);
    await userEvent.type(current(1), 'moi');
    cleanup();
    show([]);
    await userEvent.type(screen.getByLabelText('Giá trị bí mật, dòng 3'), 'kin');
    const second = show([]);
    cleanup();
    expect(engine.paramsOf('variables.set')).toEqual([
      { scope: 'e', name: 'goc', value: 'moi', secret: false },
    ]);
    expect(second.paramsOf('variables.set')).toEqual([
      { scope: 'e', name: 'khoa', value: 'kin', secret: true },
    ]);
  });

  it('Persist ghi giá trị mới nhất, không phải bản đã cũ trên màn hình', async () => {
    const values = [own('goc', 'cu')];
    const engine = show(values);
    const button = await screen.findByRole('button', { name: 'Persist' });
    values[0] = own('goc', 'script vừa đổi');
    await userEvent.click(button);
    await screen.findByText('Đã ghi giá trị của “goc” vào Initial');
    const [saved] = engine.paramsOf('item.save');
    expect((saved as { doc: { variables: VariableDoc[] } }).doc.variables[0]?.value).toBe(
      'script vừa đổi',
    );
  });

  it('hoàn tác Persist trả lại cả Initial đang sửa mà chưa lưu', async () => {
    const saved = { kind: 'environment' as const, ...blankEnvironment('Thử'), variables: rows };
    const doc = { ...saved, variables: [row('goc', 'chưa lưu'), ...rows.slice(1)] };
    const open = { id: 'e', doc, saved: { doc: saved, revision: '1' }, parent: null };
    let file: Doc = saved;
    show([own('goc', 'rieng')], {
      'item.read': () => ({ doc: file, revision: '1' }) as never,
      'item.save': (params) => {
        file = (params as { doc: Doc }).doc;
        return { revision: '1' } as never;
      },
    });
    useDocs.setState({ docs: { e: { ...open, dirty: true, outside: null } } });
    const initial = (of?: Doc) => (of as EnvironmentDoc | undefined)?.variables[0]?.value;

    await userEvent.click(await screen.findByRole('button', { name: 'Persist' }));
    await vi.waitFor(() => expect(initial(docOf('e')?.doc)).toBe('rieng'));
    await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
    await vi.waitFor(() => expect(initial(docOf('e')?.doc)).toBe('chưa lưu'));
    expect(initial(file)).toBe('chung');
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
    expect(methods.indexOf('item.save')).toBeLessThan(methods.indexOf('variables.forgetAll'));
    expect(engine.paramsOf('variables.forgetAll')).toEqual([
      { scope: 'e', names: ['goc', 'cong'] },
    ]);
  });

  it('Reset all bỏ Current rồi hoàn tác được, và không đụng biến bí mật', async () => {
    const engine = show();
    await userEvent.click(await screen.findByRole('button', { name: 'Reset all' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Bỏ' }));
    await screen.findByText('Đã bỏ 2 giá trị Current');
    expect(engine.paramsOf('variables.forgetAll')).toEqual([
      { scope: 'e', names: ['goc', 'cong'] },
    ]);

    await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
    expect(engine.paramsOf('variables.setAll')).toEqual([
      {
        scope: 'e',
        values: [
          { name: 'goc', value: 'rieng', removed: false },
          { name: 'cong', value: '81', removed: false },
        ],
      },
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
