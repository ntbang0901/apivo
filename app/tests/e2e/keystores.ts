import { createHash, createHmac } from 'node:crypto';
import { chmod, mkdir, writeFile } from 'node:fs/promises';
import { createServer, type IncomingHttpHeaders, type ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';

export interface Received {
  method: string;
  path: string;
  headers: IncomingHttpHeaders;
  body: string;
}

interface Fake {
  url: string;
  received: Received[];
  stop(): Promise<void>;
}

type Answer = (request: Received, url: URL, response: ServerResponse) => void;

async function serve(answer: Answer): Promise<Fake> {
  const received: Received[] = [];
  const server = createServer(async (request, response) => {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk as Buffer);
    const { method = '', url = '/', headers } = request;
    const got = { method, path: url, headers, body: Buffer.concat(chunks).toString() };
    received.push(got);
    answer(got, new URL(url, 'http://localhost'), response);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  return {
    url: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    received,
    stop: () =>
      new Promise((done) => {
        server.close(() => done());
        server.closeAllConnections();
      }),
  };
}

const reply = (response: ServerResponse, status: number, value: unknown) =>
  response
    .writeHead(status, { 'content-type': 'application/json' })
    .end(typeof value === 'string' ? value : JSON.stringify(value));

export const TOKEN = 'hvs-token-gia-cua-thu';

export interface FakeVault extends Fake {
  /** KV 2 secrets by path, editable midway. */
  secrets: Map<string, Record<string, string>>;
  /** The number of secret content reads. */
  reads(): number;
  /** Returns 503 for every read. */
  seal(): void;
  /**
   * The sign-in page stands still, as if the user had typed nothing. Calling the returned function and
   * reloading the page completes the sign-in.
   */
  holdLogin(): () => void;
}

/**
 * A fake Vault: KV 2 at `secret/`, a fixed token, and an OIDC sign-in redirecting to the callback by itself.
 */
export async function startVault(): Promise<FakeVault> {
  const secrets = new Map<string, Record<string, string>>();
  let isSealed = false;
  let isHeld = false;
  let callback = '';
  const vault = await serve((request, url, response) => {
    const { pathname, searchParams } = url;
    const path = decodeURIComponent(pathname).replace(/^\/v1\//, '');
    if (pathname === '/idp') {
      if (isHeld) return reply(response, 200, {});
      return void response.writeHead(302, { location: `${callback}?state=st-1&code=ma-1` }).end();
    }
    if (path === 'auth/oidc/oidc/auth_url') {
      callback = JSON.parse(request.body).redirect_uri;
      return reply(response, 200, {
        data: { auth_url: `${vault.url}/idp?state=st-1&nonce=no-1` },
      });
    }
    if (path === 'auth/oidc/oidc/callback') {
      return reply(response, 200, {
        auth: { client_token: TOKEN, lease_duration: 3600, renewable: true },
      });
    }
    if (path === 'sys/health') return reply(response, isSealed ? 503 : 200, {});
    if (request.headers['x-vault-token'] !== TOKEN) {
      return reply(response, 403, { errors: ['permission denied'] });
    }
    if (path === 'auth/token/lookup-self') {
      return reply(response, 200, { data: { display_name: 'thu' } });
    }
    if (path === 'sys/internal/ui/mounts') {
      return reply(response, 200, {
        data: { secret: { 'secret/': { type: 'kv', options: { version: '2' } } } },
      });
    }
    if (path.startsWith('sys/internal/ui/mounts/')) {
      return reply(response, 200, {
        data: { path: 'secret/', type: 'kv', options: { version: '2' } },
      });
    }
    if (isSealed) return reply(response, 503, { errors: ['Vault is sealed'] });
    if (path.startsWith('secret/metadata') && searchParams.get('list') === 'true') {
      const folder = path.slice('secret/metadata'.length).replace(/^\/|\/$/g, '');
      const prefix = folder ? `${folder}/` : '';
      const keys = new Set<string>();
      for (const name of secrets.keys()) {
        if (!name.startsWith(prefix)) continue;
        const [first = '', ...more] = name.slice(prefix.length).split('/');
        keys.add(more.length ? `${first}/` : first);
      }
      return reply(response, 200, { data: { keys: [...keys] } });
    }
    const secret = secrets.get(path.replace(/^secret\/data\//, ''));
    if (!secret) return reply(response, 404, { errors: [] });
    reply(response, 200, { data: { data: secret, metadata: { version: 1 } } });
  });
  return Object.assign(vault, {
    secrets,
    reads: () => vault.received.filter((one) => one.path.startsWith('/v1/secret/data/')).length,
    seal: () => {
      isSealed = true;
    },
    holdLogin: () => {
      isHeld = true;
      return () => {
        isHeld = false;
      };
    },
  });
}

/** The target server only accepts the password in use, as right after a password change. */
export async function startTarget(wanted: () => string): Promise<Fake> {
  return serve((request, _, response) => {
    const isRight = request.headers['x-khoa'] === wanted();
    reply(response, isRight ? 200 : 401, { message: isRight ? 'Chào' : 'Sai mật khẩu' });
  });
}

export const AWS_SECRET = 'khoa-bi-mat-cua-thu';

const sha = (text: string) => createHash('sha256').update(text).digest('hex');
const mac = (key: Buffer | string, text: string) => createHmac('sha256', key).update(text).digest();

/** Recomputes the SigV4 signature with `node:crypto`, independent of the app's signing. */
function isSigned(request: Received, secretKey: string): boolean {
  const found =
    /^AWS4-HMAC-SHA256 Credential=[^/]+\/(\d+)\/([^/]+)\/([^/]+)\/aws4_request, SignedHeaders=([^,]+), Signature=([0-9a-f]+)$/.exec(
      String(request.headers.authorization),
    );
  if (!found) return false;
  const [, day = '', region = '', service = '', names = '', signature] = found;
  const [path = '/', query = ''] = request.path.split('?');
  const headers = names
    .split(';')
    .map((name) => `${name}:${String(request.headers[name]).trim()}\n`)
    .join('');
  const canonical = [request.method, path, query, headers, names, sha(request.body)].join('\n');
  const scope = `${day}/${region}/${service}/aws4_request`;
  const date = String(request.headers['x-amz-date']);
  const toSign = ['AWS4-HMAC-SHA256', date, scope, sha(canonical)].join('\n');
  const key = [day, region, service, 'aws4_request'].reduce<Buffer | string>(
    (key, part) => mac(key, part),
    `AWS4${secretKey}`,
  );
  return mac(key, toSign).toString('hex') === signature;
}

export interface FakeAws extends Fake {
  /** Names of the actions called, in order. */
  actions(): string[];
}

/** A fake AWS: STS answers XML, Secrets Manager JSON, a wrong signature is refused. */
export async function startAws(secret: Record<string, string>): Promise<FakeAws> {
  const keys = new Map([['AKTHU', AWS_SECRET]]);
  const actions: string[] = [];
  const aws = await serve((request, _, response) => {
    const id = /Credential=([^/]+)\//.exec(String(request.headers.authorization))?.[1] ?? '';
    const key = keys.get(id);
    if (!key || !isSigned(request, key)) {
      return reply(response, 403, { __type: 'InvalidSignatureException', message: 'sai chữ ký' });
    }
    const form = new URLSearchParams(request.body);
    const target = String(request.headers['x-amz-target'] ?? '');
    const action = target.split('.')[1] ?? form.get('Action') ?? '';
    actions.push(action);
    if (action === 'GetSessionToken' || action === 'AssumeRole') {
      if (action === 'GetSessionToken' && form.get('TokenCode') !== '123456') {
        return void response
          .writeHead(403, { 'content-type': 'text/xml' })
          .end(
            '<ErrorResponse><Error><Code>AccessDenied</Code><Message>MultiFactorAuthentication failed</Message></Error></ErrorResponse>',
          );
      }
      const next = `ASIA${action.toUpperCase()}`;
      keys.set(next, `tam-${action}`);
      return void response
        .writeHead(200, { 'content-type': 'text/xml' })
        .end(
          `<R><Credentials><AccessKeyId>${next}</AccessKeyId><SecretAccessKey>tam-${action}</SecretAccessKey><SessionToken>phien-${action}</SessionToken><Expiration>2099-01-01T00:00:00Z</Expiration></Credentials></R>`,
        );
    }
    reply(response, 200, { Name: 'app/prod', SecretString: JSON.stringify(secret) });
  });
  return Object.assign(aws, { actions: () => [...actions] });
}

/** A fake `op` command in the fake home, with a `.profile` putting that folder on `PATH`. */
export async function writeOp(bridgeFolder: string, script: string): Promise<void> {
  const home = join(bridgeFolder, 'nha');
  const bin = join(home, '.local/bin');
  await mkdir(bin, { recursive: true });
  await writeFile(join(home, '.profile'), 'PATH="$HOME/.local/bin:$PATH"\nexport PATH\n');
  await writeFile(join(bin, 'op'), `#!/bin/sh\n${script}\n`);
  await chmod(join(bin, 'op'), 0o755);
}
