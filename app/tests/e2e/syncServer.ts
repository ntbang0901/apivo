import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync } from 'node:fs';
import { cp, mkdtemp, readdir, rm } from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import { commandLine } from './bridge';

const program = join(dirname(commandLine), 's1post-server');

/** `s1post-server` thật trên một thư mục tạm. */
export interface SyncServer {
  invite: string;
  login: string;
  password: string;
  start(): Promise<void>;
  stop(): Promise<void>;
  /** Chép kho lại, để sau đó chép đè lên. Server phải đang tắt. */
  keepCopy(): Promise<() => Promise<void>>;
  /** Đổi sang một chứng chỉ khác, như server bị dựng lại hoặc có người đứng giữa. */
  changeCertificate(): Promise<void>;
  remove(): Promise<void>;
}

const freePort = () =>
  new Promise<number>((done) => {
    const probe = createServer().listen(0, '127.0.0.1', () => {
      const { port } = probe.address() as { port: number };
      probe.close(() => done(port));
    });
  });

function setUp(folder: string, port: number, password: string): string {
  const made = execFileSync(
    program,
    [
      'setup',
      '--data',
      folder,
      '--login',
      'an',
      '--password-stdin',
      '--name',
      'An',
      '--listen',
      `127.0.0.1:${port}`,
      '--address',
      `https://127.0.0.1:${port}`,
    ],
    { input: password, encoding: 'utf8' },
  );
  const invite = /s1post:\/\/server\S+/.exec(made)?.[0];
  if (!invite) throw new Error(`setup không in link mời: ${made}`);
  return invite;
}

export async function startSyncServer(): Promise<SyncServer> {
  if (!existsSync(program)) {
    execFileSync('cargo', ['build', '-q', '-p', 's1post-server'], {
      cwd: join(import.meta.dirname, '../..'),
      stdio: 'inherit',
    });
  }
  const folder = await mkdtemp(join(tmpdir(), 's1post-server-'));
  const data = join(folder, 'data');
  const password = randomBytes(12).toString('base64url');
  const port = await freePort();
  const invite = setUp(data, port, password);
  let child: ChildProcess | null = null;
  let ended: Promise<unknown> = Promise.resolve();

  const start = async () => {
    const serving = spawn(program, ['serve', '--data', data], {
      stdio: ['ignore', 'pipe', 'inherit'],
    });
    child = serving;
    ended = new Promise((done) => serving.once('exit', done));
    await new Promise<void>((done, fail) => {
      ended.then(() => fail(new Error('server tắt trước khi kịp mở cổng')));
      createInterface(serving.stdout).on('line', (line) => line.includes('listening') && done());
    });
  };
  const stop = async () => {
    child?.kill('SIGTERM');
    await ended;
    child = null;
  };
  await start();
  return {
    invite,
    login: 'an',
    password,
    start,
    stop,
    async keepCopy() {
      const kept = join(folder, 'ban-chep');
      const files = (await readdir(data)).filter((name) => name.startsWith('server.db'));
      for (const name of files) await cp(join(data, name), join(kept, name));
      return async () => {
        const now = (await readdir(data)).filter((name) => name.startsWith('server.db'));
        for (const name of now) await rm(join(data, name));
        for (const name of files) await cp(join(kept, name), join(data, name));
      };
    },
    async changeCertificate() {
      const other = join(folder, 'khac');
      setUp(other, await freePort(), password);
      await rm(join(data, 'tls'), { recursive: true });
      await cp(join(other, 'tls'), join(data, 'tls'), { recursive: true });
    },
    async remove() {
      await stop();
      await rm(folder, { recursive: true, force: true });
    },
  };
}
