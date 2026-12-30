import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { AppInfo, Overview as Found } from '@/engine/api';
import { useSession } from '@/state/session';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { Overview } from './Overview';

const found: Found = {
  version: '0.2.9',
  runningFor: 60_000,
  people: 1,
  invited: 0,
  turnedOff: 0,
  online: [],
  workspaces: [],
  keysExpiring: 0,
};

async function open(app: string) {
  fakeEngine({ 'remote.overview': () => found });
  fillWorld([]);
  useSession.setState({ app: { version: app, platform: 'linux' } as AppInfo });
  render(<Overview server="s" go={() => {}} />);
  await screen.findByText('Running for');
}

const behind = () => screen.queryByText(/This server runs/);

describe('the overview of a server', () => {
  it('says when the server is behind the app, comparing numbers rather than text', async () => {
    await open('0.2.10');
    expect(behind()).toHaveTextContent('This server runs 0.2.9 and this app is 0.2.10.');
  });

  it('leaves out the keys the tab already warns about', async () => {
    fakeEngine({ 'remote.overview': () => ({ ...found, keysExpiring: 2 }) });
    fillWorld([]);
    const { rerender } = render(<Overview server="s" own={2} go={() => {}} />);
    await screen.findByText('Running for');
    expect(screen.queryByText(/within 7 days/)).not.toBeInTheDocument();
    rerender(<Overview server="s" own={1} go={() => {}} />);
    expect(screen.getByText('2 API keys expire within 7 days.')).toBeVisible();
  });

  it.each(['0.2.9', '0.2.8', '0.1.20'])('says nothing to an app at %s', async (app) => {
    await open(app);
    expect(behind()).not.toBeInTheDocument();
  });
});
