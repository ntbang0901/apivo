import { spawn } from 'node:child_process';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import type { Api, Language } from '../../src/engine/api';

const root = join(import.meta.dirname, '../..');
const program = process.env.S1POST_BRIDGE_BIN ?? join(root, '../target/debug/s1post-bridge');

/** The command line built in the same round as the engine. */
export const commandLine = join(dirname(program), 's1post');

/** The real engine, running with its own data folder per test. */
export interface Bridge {
  /** The address opening the app, access token included. */
  url: string;
  folder: string;
  call<M extends keyof Api>(
    method: M,
    params?: Api[M]['params'],
    workspace?: string,
  ): Promise<Api[M]['result']>;
  stop(): Promise<void>;
  /** Kills it outright, like a power cut or crash: nothing more gets written. */
  kill(): Promise<void>;
}

/**
 * With `kept` use that folder and leave it after stopping. `firstRun` keeps a brand new machine; by default
 * the introduction counts as seen, to not block other tests.
 */
export async function startBridge(
  kept?: string,
  {
    firstRun = false,
    language = 'en',
    flags = [],
  }: { firstRun?: boolean; language?: Language | ''; flags?: string[] } = {},
): Promise<Bridge> {
  const folder = kept ?? (await mkdtemp(join(tmpdir(), 's1post-e2e-')));
  const child = spawn(
    program,
    [
      '--data',
      join(folder, 'data'),
      '--port',
      '0',
      '--dist',
      join(root, 'dist'),
      '--shell',
      '/bin/sh',
      '--bin',
      join(folder, 'nha/.local/bin'),
      '--stop-with-stdin',
      ...flags,
    ],
    {
      stdio: ['pipe', 'pipe', 'inherit'],
      // Tests must never touch the machine's real home folder or trash.
      env: {
        ...process.env,
        HOME: join(folder, 'nha'),
        // Linux and Windows point at where the app keeps config with their own variables.
        XDG_CONFIG_HOME: join(folder, 'nha/.config'),
        APPDATA: join(folder, 'nha/AppData/Roaming'),
        S1POST_TRASH: join(folder, 'thung-rac'),
        // Background runs must not install into the real `launchctl`, `systemctl` or `crontab`.
        S1POST_BACKGROUND: join(folder, 'nen'),
      },
    },
  );
  // Listen from the start: interrupted midway, the engine receives Ctrl C and stops before `stop` is called.
  const ended = new Promise((done) => child.once('exit', done));
  const url = await new Promise<string>((done, fail) => {
    child.once('error', fail);
    ended.then(() => fail(new Error('the bridge exited before opening its port')));
    createInterface(child.stdout).once('line', done);
  });
  const { origin, hash } = new URL(url);
  const token = new URLSearchParams(hash.slice(1)).get('token');
  const bridge: Bridge = {
    url,
    folder,
    async call(method, params, workspace) {
      const reply = await fetch(`${origin}/rpc`, {
        method: 'POST',
        headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' },
        body: JSON.stringify({ workspace: workspace ?? null, method, params: params ?? {} }),
      });
      const answer = await reply.json();
      if (answer.error) throw new Error(`${method}: ${answer.error.message}`);
      return answer.ok;
    },
    async kill() {
      child.kill('SIGKILL');
      await ended;
    },
    async stop() {
      child.stdin.end();
      await ended;
      if (!kept) await rm(folder, { recursive: true, force: true });
    },
  };
  // The app defaults to English, and tests find elements by English text.
  await bridge.call('settings.change', {
    change: {
      ...(language && { language }),
      ...(!firstRun && { intro: { step: 0, done: true, tourDue: false } }),
    },
  });
  return bridge;
}
