import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { WorkspaceInfo } from '@/engine/api';
import { writeNow } from '@/state/later';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../tests/engine';
import { fillKnown, known } from '../../../tests/workspaces';
import { appSettings } from '../../../tests/world';
import { LookPicker } from './LookPicker';

const BLUE = { accent: '#1f75d1', tint: 'soft' } as const;

function show(change: Partial<WorkspaceInfo> = {}) {
  const engine = fakeEngine({
    'workspace.setLook': ({ look, shared }) => ({
      ...(useSession.getState().workspace as WorkspaceInfo),
      [shared ? 'sharedLook' : 'ownLook']: look,
    }),
  });
  fillKnown([known('kho')], change);
  useSettings.setState(appSettings(), true);
  render(<Connected />);
  return async () => {
    await writeNow();
    return engine.paramsOf('workspace.setLook');
  };
}

function Connected() {
  const workspace = useSession((state) => state.workspace);
  return workspace && <LookPicker workspace={workspace} />;
}

const click = (role: 'radio' | 'button', name: string) =>
  userEvent.click(screen.getByRole(role, { name }));

describe('chọn màu riêng', () => {
  it('chọn màu là phủ nhẹ lên nền, chỉ ở máy này', async () => {
    const saved = show();
    expect(screen.queryByText('Ai thấy màu này')).not.toBeInTheDocument();
    await click('radio', 'Ngọc');
    expect(await saved()).toEqual([
      expect.objectContaining({ look: { accent: '#0f7f80', tint: 'soft' }, shared: false }),
    ]);
    expect(screen.getByRole('radio', { name: 'Ngọc' })).toBeChecked();
  });

  it('gõ mã ngắn cũng được, mã dở dang thì chưa đổi gì', async () => {
    const saved = show();
    const code = screen.getByRole('textbox', { name: 'Mã màu' });
    await userEvent.type(code, '#0');
    expect(code).toBeInvalid();
    expect(await saved()).toEqual([]);
    await userEvent.type(code, 'a8');
    expect(await saved()).toEqual([
      expect.objectContaining({ look: { accent: '#00aa88', tint: 'soft' } }),
    ]);
  });

  it('màu gần đỏ thì nhắc là dễ nhầm', () => {
    show({ ownLook: { accent: '#d32f2f', tint: 'soft' } });
    expect(screen.getByText(/dễ nhìn nhầm/)).toBeInTheDocument();
  });

  it('bỏ màu ở máy này không đụng tới màu chung, và quay lại được', async () => {
    const saved = show({ sharedLook: BLUE, ownLook: { accent: '#0f7f80', tint: 'soft' } });
    await click('radio', 'Màu của app');
    expect((await saved()).at(-1)).toMatchObject({ look: { accent: '' }, shared: false });
    await click('button', 'Dùng màu chung');
    expect((await saved()).at(-1)).toMatchObject({ look: null, shared: false });
  });

  it('hai mẫu của khu nháp mang tên khu nháp, không phải tên ghi trong file', () => {
    show({ name: 'scratch', scratch: true, ownLook: BLUE });
    expect(screen.getAllByText('Khu nháp')).toHaveLength(2);
    expect(screen.queryByText('scratch')).not.toBeInTheDocument();
  });
});
