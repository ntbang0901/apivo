import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { beforeEach, expect, test } from 'vitest';
import type { AuthDoc, AwsProfileView, TokenStatus } from '@/engine/api';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { AwsPanel } from './AwsPanel';

const PROFILES: AwsProfileView[] = [
  { name: 'default', region: 'eu-west-1', needsLogin: false, problem: null },
  { name: 'công ty', region: 'ap-southeast-1', needsLogin: true, problem: null },
  { name: 'vai', region: null, needsLogin: false, problem: 'profile này dùng role_arn' },
];
const EMPTY: TokenStatus = {
  tokens: [],
  problem: null,
  missing: [],
  listens: false,
  profile: null,
};

let status: TokenStatus;
let latest: AuthDoc;
let profiles: () => AwsProfileView[];
let engine: FakeEngine;

function Panel({ start }: { start: AuthDoc }) {
  const [auth, setAuth] = useState(start);
  latest = auth;
  return <AwsPanel auth={auth} onChange={setAuth} variables={[]} place={null} />;
}
const draw = (more: Record<string, unknown> = {}) =>
  render(<Panel start={{ type: 'awsv4', ...more } as AuthDoc} />);

const button = (name: string) => screen.findByRole('button', { name });
const field = (name: string) => screen.queryByRole('combobox', { name });
async function from(option: RegExp) {
  await userEvent.click(screen.getByRole('combobox', { name: 'Keys from' }));
  await userEvent.click(await screen.findByRole('option', { name: option }));
}

beforeEach(() => {
  status = EMPTY;
  profiles = () => PROFILES;
  engine = fakeEngine({ 'token.status': () => status, 'login.profiles': () => profiles() });
  fillWorld();
});

test('only reads ~/.aws when the user chooses to take keys from a profile', async () => {
  draw({ accessKey: 'AK', secretKey: '{{khóa}}', region: 'us-east-1' });
  expect(engine.paramsOf('login.profiles')).toEqual([]);

  await from(/A profile on this machine/);
  await userEvent.click(await button('Choose a profile'));
  await userEvent.click(await screen.findByRole('menuitem', { name: /công ty/ }));
  expect(latest).toEqual({ type: 'awsv4', profile: 'công ty', region: 'us-east-1' });
  expect(field('Access key')).toBeNull();
});

test('switching back and forth keeps the typed keys and profile name', async () => {
  draw({ accessKey: 'AK', secretKey: '{{khóa}}' });
  await from(/A profile on this machine/);
  expect(latest).toEqual({ type: 'awsv4', profile: '' });
  await userEvent.type(screen.getByRole('combobox', { name: 'Profile' }), 'thử');
  await from(/Keys entered here/);
  expect(latest).toEqual({ type: 'awsv4', accessKey: 'AK', secretKey: '{{khóa}}' });
  await from(/A profile on this machine/);
  expect(latest).toEqual({ type: 'awsv4', profile: 'thử' });
});

test('each profile type states its situation', async () => {
  status = { ...EMPTY, profile: { needsLogin: false, region: 'eu-west-1', cliUntil: null } };
  const { unmount } = draw({ profile: 'default' });
  expect(await screen.findByText(/This profile has its own keys/)).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Sign in to AWS' })).toBeNull();
  unmount();

  const until = Date.now() + 3 * 3_600_000 + 60_000;
  status = { ...EMPTY, profile: { needsLogin: true, region: null, cliUntil: until } };
  const second = draw({ profile: 'công ty' });
  expect(await screen.findByText('AWS CLI session')).toBeVisible();
  expect(screen.getByText('3 hours left')).toBeVisible();
  second.unmount();

  status = { ...EMPTY, problem: 'profile này dùng role_arn' };
  draw({ profile: 'vai' });
  expect(await screen.findByText('Profile này dùng role_arn')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Sign in to AWS' })).toBeNull();
});

test('a ~/.aws that cannot be read says why and offers to read again', async () => {
  profiles = () => {
    throw new Error('không có file credentials hay config');
  };
  draw({ profile: '' });
  expect(await screen.findByText('Không có file credentials hay config')).toBeVisible();
  profiles = () => PROFILES;
  await userEvent.click(await button('Reload'));
  expect(await button('Choose a profile')).toBeEnabled();
});
