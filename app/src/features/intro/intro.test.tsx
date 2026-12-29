import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Fragment } from 'react';
import { beforeEach, describe, expect, it } from 'vitest';
import { register } from '@/shell/registry';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillKnown, known } from '../../../tests/workspaces';
import { fillWorld } from '../../../tests/world';
import { intro } from '.';
import { IntroHost } from './IntroHost';
import { closeIntro, kept, replayIntro, useReplay } from './state';

register(intro);

const fresh = { step: 0, done: false, tourDue: false };
const remembered = () => useSettings.getState().intro;
const dialog = () => screen.queryByRole('dialog');

function open(change = fresh, list: ReturnType<typeof known>[] = []) {
  fillWorld([], { intro: change });
  fillKnown(list);
  useSession.setState({ phase: 'welcome', workspace: null });
  render(<App />);
}

/** Like `App`: changing the language redraws everything. */
function App() {
  const language = useSettings((settings) => settings.language);
  return (
    <Fragment key={language}>
      <IntroHost />
      <DialogHost />
    </Fragment>
  );
}

beforeEach(() => {
  fakeEngine();
  useReplay.setState({ step: null });
  Object.assign(kept, { greeted: false, choosing: -1 });
});

describe('first-run introduction', () => {
  it('a new machine sees it, moves back and forth and remembers the step', async () => {
    open();
    expect(await screen.findByRole('dialog', { name: /^Welcome/ })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Next' })).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    expect(screen.getByRole('dialog', { name: 'What do you use today?' })).toBeInTheDocument();
    expect(remembered().step).toBe(2);
    await userEvent.click(screen.getByRole('button', { name: 'Back' }));
    expect(remembered().step).toBe(1);
  });

  it('closed midway and reopened, it resumes at the same step', async () => {
    open({ ...fresh, step: 2 });
    expect(
      await screen.findByRole('dialog', { name: 'What do you use today?' }),
    ).toBeInTheDocument();
  });

  it.each([1, 2, 3])('can be skipped at step %i and does not show again', async (step) => {
    open({ ...fresh, step });
    await userEvent.click(await screen.findByRole('button', { name: 'Skip' }));
    await waitFor(() => expect(dialog()).toBeNull());
    expect(remembered()).toMatchObject({ done: true, tourDue: true });
  });

  const name = () => document.querySelector('svg.naming [data-part="landed"]') as SVGElement;

  it('the name turns into the mark once, and changing language does not replay it', async () => {
    open();
    await screen.findByRole('dialog');
    expect(name()).toHaveAttribute('display', 'none');
    await userEvent.click(screen.getByRole('radio', { name: 'Tiếng Việt' }));
    await waitFor(() => expect(name()).not.toHaveAttribute('display', 'none'));
  });

  it('changing language by keyboard keeps focus on the choice', async () => {
    open();
    await screen.findByRole('dialog');
    screen.getAllByRole('radio', { name: 'System' })[0]?.focus();
    await userEvent.keyboard('{ArrowRight}');
    await waitFor(() => expect(screen.getByRole('radio', { name: 'Tiếng Việt' })).toHaveFocus());
    await userEvent.keyboard('{ArrowRight}');
    await waitFor(() => expect(screen.getByRole('radio', { name: 'English' })).toHaveFocus());
  });

  it('Esc skips', async () => {
    open();
    await screen.findByRole('dialog');
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(dialog()).toBeNull());
    expect(remembered().done).toBe(true);
  });

  it('someone with a workspace is not blocked, nor offered a tour', async () => {
    open(fresh, [known('kho')]);
    await waitFor(() => expect(remembered().done).toBe(true));
    expect(dialog()).toBeNull();
    expect(remembered().tourDue).toBe(false);
  });

  it('replaying starts at the first step and leaves what was remembered alone', async () => {
    open({ step: 3, done: true, tourDue: false }, [known('kho')]);
    expect(dialog()).toBeNull();
    replayIntro();
    await userEvent.click(await screen.findByRole('button', { name: 'Next' }));
    expect(screen.getByRole('dialog', { name: 'What do you use today?' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Skip' }));
    await waitFor(() => expect(dialog()).toBeNull());
    expect(remembered()).toEqual({ step: 3, done: true, tourDue: false });
  });

  it('replaying and opening a workspace from it makes the introduction step aside, without offering a tour', async () => {
    open({ step: 0, done: true, tourDue: false }, [known('kho')]);
    replayIntro();
    await userEvent.click(await screen.findByRole('button', { name: 'Next' }));
    act(() => useSession.setState({ phase: 'starting' }));
    act(() => useSession.setState({ phase: 'open' }));
    await waitFor(() => expect(dialog()).toBeNull());
    closeIntro();
    expect(remembered()).toEqual({ step: 0, done: true, tourDue: false });
  });

  it('reopened from the menu before the first run finished, skipping once is enough', async () => {
    open({ ...fresh, step: 2 });
    await screen.findByRole('dialog');
    act(replayIntro);
    await userEvent.click(await screen.findByRole('button', { name: 'Skip' }));
    await waitFor(() => expect(dialog()).toBeNull());
    expect(remembered().done).toBe(true);
  });
});
