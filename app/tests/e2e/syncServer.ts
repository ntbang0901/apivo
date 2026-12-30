import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync, writeFileSync } from 'node:fs';
import { appendFile, cp, mkdtemp, readdir, rm } from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import { commandLine } from './bridge';

const program = join(dirname(commandLine), 'apivo-server');

/** A certificate for 127.0.0.1 from an authority made on the spot. */
function makeCertificate(folder: string) {
  const file = (name: string) => join(folder, name);
  const openssl = (...args: string[]) => execFileSync('openssl', args, { stdio: 'ignore' });
  const newKey = ['-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes'];
  openssl(
    ...['req', '-x509', ...newKey, '-days', '2', '-subj', '/CN=test authority'],
    ...['-keyout', file('ca.key'), '-out', file('ca.pem')],
  );
  openssl(
    ...['req', ...newKey, '-subj', '/CN=test server'],
    ...['-keyout', file('server.key'), '-out', file('server.csr')],
  );
  writeFileSync(file('names'), 'subjectAltName=IP:127.0.0.1\n');
  openssl(
    ...['x509', '-req', '-in', file('server.csr'), '-days', '2', '-extfile', file('names')],
    ...['-CA', file('ca.pem'), '-CAkey', file('ca.key'), '-CAcreateserial'],
    ...['-out', file('server.pem')],
  );
  return { authority: file('ca.pem'), certificate: file('server.pem'), key: file('server.key') };
}

/** The real `apivo-server` on a temporary folder. */
export interface SyncServer {
  /** Where its data is, to change behind its back while it is stopped. */
  data: string;
  invite: string;
  address: string;
  /** The authority file of a server started with `trusted`. */
  authority: string | null;
  login: string;
  password: string;
  start(): Promise<void>;
  stop(): Promise<void>;
  /** Copies the repository to copy it back later. The server must be off. */
  keepCopy(): Promise<() => Promise<void>>;
  /** Switches to another certificate, as when the server is rebuilt or someone stands in between. */
  changeCertificate(): Promise<void>;
  /** `apivo-server member …`, run next to the running server. Returns what it printed. */
  member(...args: string[]): string;
  remove(): Promise<void>;
}

const freePort = () =>
  new Promise<number>((done) => {
    const probe = createServer().listen(0, '127.0.0.1', () => {
      const { port } = probe.address() as { port: number };
      probe.close(() => done(port));
    });
  });

function setUp(folder: string, port: number, password: string, more: string[] = []): string {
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
      ...more,
    ],
    { input: password, encoding: 'utf8' },
  );
  const invite = /apivo:\/\/server\S+/.exec(made)?.[0];
  if (!invite) throw new Error(`setup printed no invite link: ${made}`);
  return invite;
}

/**
 * With `trusted` the certificate comes from an authority, instead of being the server's own.
 * `mailPort` is a mail server on this machine for the server to send through.
 */
export async function startSyncServer({ trusted = false, mailPort = 0 } = {}): Promise<SyncServer> {
  if (!existsSync(program)) {
    execFileSync('cargo', ['build', '-q', '-p', 'apivo-server'], {
      cwd: join(import.meta.dirname, '../..'),
      stdio: 'inherit',
    });
  }
  const folder = await mkdtemp(join(tmpdir(), 'apivo-server-'));
  const data = join(folder, 'data');
  const password = randomBytes(12).toString('base64url');
  const port = await freePort();
  const tls = trusted ? makeCertificate(folder) : null;
  const files = tls ? ['--tls', 'files', '--certificate', tls.certificate, '--key', tls.key] : [];
  const invite = setUp(data, port, password, files);
  if (mailPort) {
    const mail = `mail: { host: "127.0.0.1", port: ${mailPort}, security: none, from: "apivo <no-reply@example.test>" }\n`;
    await appendFile(join(data, 'server.yaml'), mail);
  }
  let child: ChildProcess | null = null;
  let ended: Promise<unknown> = Promise.resolve();

  const start = async () => {
    const serving = spawn(program, ['serve', '--data', data], {
      stdio: ['ignore', 'pipe', 'inherit'],
    });
    child = serving;
    ended = new Promise((done) => serving.once('exit', done));
    await new Promise<void>((done, fail) => {
      ended.then(() => fail(new Error('the server exited before opening its port')));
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
    data,
    invite,
    address: `https://127.0.0.1:${port}`,
    authority: tls?.authority ?? null,
    login: 'an',
    password,
    start,
    stop,
    member: (...args) =>
      execFileSync(program, ['member', ...args, '--data', data], { encoding: 'utf8' }),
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
