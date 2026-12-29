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

describe('choosing a custom color', () => {
  it('choosing a color tints the background, on this machine only', async () => {
    const saved = show();
    expect(screen.queryByText('Who sees this color')).not.toBeInTheDocument();
    await click('radio', 'Teal');
    expect(await saved()).toEqual([
      expect.objectContaining({ look: { accent: '#0f7f80', tint: 'soft' }, shared: false }),
    ]);
    expect(screen.getByRole('radio', { name: 'Teal' })).toBeChecked();
  });

  it('short codes work, and a half-typed one changes nothing yet', async () => {
    const saved = show();
    const code = screen.getByRole('textbox', { name: 'Color code' });
    await userEvent.type(code, '#0');
    expect(code).toBeInvalid();
    expect(await saved()).toEqual([]);
    await userEvent.type(code, 'a8');
    expect(await saved()).toEqual([
      expect.objectContaining({ look: { accent: '#00aa88', tint: 'soft' } }),
    ]);
  });

  it('a color near red warns it is easy to mistake', () => {
    show({ ownLook: { accent: '#d32f2f', tint: 'soft' } });
    expect(screen.getByText(/easy to misread/)).toBeInTheDocument();
  });

  it("removing this machine's color leaves the shared one and can go back", async () => {
    const saved = show({ sharedLook: BLUE, ownLook: { accent: '#0f7f80', tint: 'soft' } });
    await click('radio', 'App color');
    expect((await saved()).at(-1)).toMatchObject({ look: { accent: '' }, shared: false });
    await click('button', 'Use the shared color');
    expect((await saved()).at(-1)).toMatchObject({ look: null, shared: false });
  });

  it('both samples of the scratch area carry its name, not the name in the file', () => {
    show({ name: 'scratch', scratch: true, ownLook: BLUE });
    expect(screen.getAllByText('Scratch space')).toHaveLength(2);
    expect(screen.queryByText('scratch')).not.toBeInTheDocument();
  });
});
