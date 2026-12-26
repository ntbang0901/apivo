import { createHash } from 'node:crypto';
import { createServer, type ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';

export const CLIENT = { id: 'cua-hang-sach', secret: 'mat-khau-cua-app' };

/** Nhà cung cấp OAuth 2.0 chạy ngay trong test, làm đúng các bước của chuẩn. */
export interface Provider {
  url: string;
  /** Các request đã nhận, theo thứ tự. */
  received: {
    path: string;
    query: URLSearchParams;
    form: URLSearchParams;
    authorization: string;
  }[];
  /** Những lần xin token, theo `grant_type`. */
  grants(): string[];
  /** Trang đăng nhập đứng yên chờ người dùng, thay vì chuyển về ngay như khi đã có phiên. */
  asksPerson: boolean;
  /** Token mới sống bao nhiêu giây. */
  expiresIn: number;
  /** Bấm "Cho phép" ở trang nhập mã thiết bị. */
  approveDevice(): void;
  /** Mọi token đã phát, để tìm xem có lọt ra đâu không. */
  issued: string[];
  /** Cấp mã như khi người dùng bấm đăng nhập, cho test tự làm trình duyệt. */
  codeFor(query: URLSearchParams): string;
  stop(): Promise<void>;
}

const encode = (value: unknown) => Buffer.from(JSON.stringify(value)).toString('base64url');

export async function startProvider(): Promise<Provider> {
  const codes = new Map<string, URLSearchParams>();
  const refreshes = new Set<string>();
  const alive = new Map<string, number>();
  let round = 0;
  let isApproved = false;

  const issue = (hasUser: boolean, scope: string | null) => {
    round += 1;
    const now = Math.floor(Date.now() / 1000);
    // Dựng lúc chạy vì máy quét khóa chặn mọi JWT viết sẵn trong mã nguồn.
    const access = [
      encode({ alg: 'none', typ: 'JWT' }),
      encode({
        ...(hasUser ? { sub: 'u-42', email: 'bưởi@example.com', name: 'Trần Thị Bưởi 🍊' } : {}),
        scope,
        iat: now,
        exp: now + provider.expiresIn,
        round,
      }),
      'chu-ky',
    ].join('.');
    alive.set(access, Date.now() + provider.expiresIn * 1000);
    provider.issued.push(access);
    const answer: Record<string, unknown> = {
      access_token: access,
      token_type: 'Bearer',
      expires_in: provider.expiresIn,
      ...(scope ? { scope } : {}),
    };
    if (!hasUser) return answer;
    const refresh = `lam-moi-${round}-${crypto.randomUUID()}`;
    refreshes.add(refresh);
    provider.issued.push(refresh);
    return { ...answer, refresh_token: refresh };
  };

  const provider: Provider = {
    url: '',
    received: [],
    issued: [],
    asksPerson: false,
    expiresIn: 3600,
    grants: () =>
      provider.received
        .filter(({ path }) => path === '/token')
        .map(({ form }) => form.get('grant_type') ?? ''),
    approveDevice: () => {
      isApproved = true;
    },
    codeFor(query) {
      const code = `ma-${crypto.randomUUID()}`;
      codes.set(code, query);
      return code;
    },
    stop: () =>
      new Promise((done) => {
        server.close(() => done());
        server.closeAllConnections();
      }),
  };

  const isKnown = (form: URLSearchParams, authorization: string) => {
    const basic = Buffer.from(authorization.replace(/^Basic /, ''), 'base64').toString();
    const [id = '', secret = ''] = basic.includes(':')
      ? basic.split(':').map(decodeURIComponent)
      : [form.get('client_id') ?? '', form.get('client_secret') ?? ''];
    // Ứng dụng trên máy người dùng không giữ được bí mật nên không gửi, lúc đó PKCE thay cho nó.
    return id === CLIENT.id && (secret === CLIENT.secret || secret === '');
  };

  const token = (form: URLSearchParams, response: ServerResponse) => {
    const refuse = (error: string, error_description?: string) =>
      json(response, 400, { error, error_description });
    switch (form.get('grant_type')) {
      case 'client_credentials':
        return json(response, 200, issue(false, form.get('scope')));
      case 'password':
        if (form.get('password') !== 'mật khẩu 🔑') return refuse('invalid_grant', 'Sai mật khẩu');
        return json(response, 200, issue(true, form.get('scope')));
      case 'authorization_code': {
        const asked = codes.get(form.get('code') ?? '');
        codes.delete(form.get('code') ?? '');
        if (!asked) return refuse('invalid_grant', 'Mã đã dùng hoặc không có');
        const challenge = createHash('sha256').update(form.get('code_verifier') ?? '');
        const wanted = asked.get('code_challenge');
        if (wanted && challenge.digest('base64url') !== wanted) {
          return refuse('invalid_grant', 'Sai code_verifier');
        }
        if (asked.get('redirect_uri') !== form.get('redirect_uri')) {
          return refuse('invalid_grant', 'Sai redirect_uri');
        }
        return json(response, 200, issue(true, asked.get('scope')));
      }
      case 'refresh_token':
        // Refresh token chỉ dùng được một lần, như nhiều nhà cung cấp đang làm.
        if (!refreshes.delete(form.get('refresh_token') ?? '')) {
          return refuse('invalid_grant', 'Refresh token đã dùng');
        }
        return json(response, 200, issue(true, null));
      case 'urn:ietf:params:oauth:grant-type:device_code':
        return isApproved
          ? json(response, 200, issue(true, null))
          : refuse('authorization_pending');
    }
    return refuse('unsupported_grant_type');
  };

  const server = createServer(async (request, response) => {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk as Buffer);
    const { pathname: path, searchParams: query } = new URL(request.url ?? '/', provider.url);
    const form = new URLSearchParams(Buffer.concat(chunks).toString());
    const authorization = request.headers.authorization ?? '';
    provider.received.push({ path, query, form, authorization });
    switch (path) {
      case '/.well-known/openid-configuration':
        return json(response, 200, {
          issuer: provider.url,
          authorization_endpoint: `${provider.url}/authorize`,
          token_endpoint: `${provider.url}/token`,
          device_authorization_endpoint: `${provider.url}/device`,
          scopes_supported: ['openid', 'profile', 'sach.doc'],
        });
      case '/authorize': {
        if (provider.asksPerson) return page(response, 'Trang đăng nhập');
        const back = new URL(query.get('redirect_uri') ?? '');
        back.searchParams.set('code', provider.codeFor(query));
        back.searchParams.set('state', query.get('state') ?? '');
        return response.writeHead(302, { location: back.href }).end();
      }
      case '/token':
        if (!isKnown(form, authorization)) {
          return json(response, 401, {
            error: 'invalid_client',
            error_description: 'Client secret không đúng',
          });
        }
        return token(form, response);
      case '/device':
        return json(response, 200, {
          device_code: `thiet-bi-${crypto.randomUUID()}`,
          user_code: 'WDJB-MJHT',
          verification_uri: `${provider.url}/nhap-ma`,
          expires_in: 600,
          interval: 1,
        });
      case '/nhap-ma':
        return page(response, 'Nhập mã');
      case '/me': {
        const until = alive.get(authorization.replace(/^Bearer /, '')) ?? 0;
        if (until <= Date.now()) return json(response, 401, { message: 'Token không dùng được' });
        return json(response, 200, { name: 'Trần Thị Bưởi 🍊' });
      }
      case '/dang-nhap':
        return json(
          response,
          200,
          { data: { user: 'bưởi', token: issue(false, null).access_token, ttl: 60 } },
          { 'set-cookie': 'phien=1; Path=/' },
        );
    }
    json(response, 404, { message: 'Không có đường dẫn này' });
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  provider.url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return provider;
}

function json(response: ServerResponse, status: number, value: unknown, headers = {}): void {
  response
    .writeHead(status, { 'content-type': 'application/json; charset=utf-8', ...headers })
    .end(JSON.stringify(value));
}

function page(response: ServerResponse, title: string): void {
  response
    .writeHead(200, { 'content-type': 'text/html; charset=utf-8' })
    .end(`<title>${title}</title><h1>${title}</h1>`);
}
