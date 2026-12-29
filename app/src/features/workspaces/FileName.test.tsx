import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { WorkspaceInfo } from '@/engine/api';
import { useSession } from '@/state/session';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillKnown, known } from '../../../tests/workspaces';
import { FileName } from './FileName';

const EARLIER = 's1post.yaml';

function show(manifest: string) {
  const engine = fakeEngine({
    'workspace.renameManifest': () => ({
      ...(useSession.getState().workspace as WorkspaceInfo),
      manifest: 'apivo.yaml',
    }),
  });
  fillKnown([known('kho')], { manifest });
  render(
    <>
      <Connected />
      <DialogHost onBroken={() => {}} />
    </>,
  );
  return () => engine.paramsOf('workspace.renameManifest');
}

function Connected() {
  const workspace = useSession((state) => state.workspace);
  return workspace && <FileName workspace={workspace} />;
}

const rename = () => screen.queryByRole('button', { name: 'Rename to apivo.yaml…' });

describe('a workspace file named before the app was renamed', () => {
  it('a workspace with the current file name is not asked anything', () => {
    show('apivo.yaml');
    expect(rename()).not.toBeInTheDocument();
  });

  it('nothing is renamed until the user agrees, knowing older versions lose it', async () => {
    const renamed = show(EARLIER);
    await userEvent.click(rename() as HTMLElement);
    expect(await screen.findByRole('dialog')).toHaveTextContent(
      "Teammates on a version from before the rename can't open this workspace",
    );
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(renamed()).toEqual([]);

    await userEvent.click(rename() as HTMLElement);
    await userEvent.click(await screen.findByRole('button', { name: 'Rename file' }));
    await vi.waitFor(() => expect(renamed()).toEqual([{ id: 'kho' }]));
    await vi.waitFor(() => expect(rename()).not.toBeInTheDocument());
  });
});
