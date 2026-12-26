import { mkdir, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';

/** Cổng đăng nhập AWS SSO giả, kèm luôn một dịch vụ để gửi request đã ký tới. */
export interface AwsPortal {
  url: string;
  received: { path: string; headers: Record<string, string | string[] | undefined> }[];
  /** Mọi bí mật đã phát, để tìm xem có lọt ra đâu không. */
  issued: string[];
  /** Bấm "Cho phép" trên trang đăng nhập. */
  approve(): void;
  stop(): Promise<void>;
}

export async function startAwsPortal(): Promise<AwsPortal> {
  let isApproved = false;
  const secret = (name: string) => {
    const value = `${name}-${crypto.randomUUID()}`;
    portal.issued.push(value);
    return value;
  };
  const server = createServer(async (request, response) => {
    for await (const _ of request);
    const { pathname: path } = new URL(request.url ?? '/', portal.url);
    portal.received.push({ path, headers: request.headers });
    const answer = (status: number, value: unknown) =>
      response
        .writeHead(status, { 'content-type': 'application/json; charset=utf-8' })
        .end(JSON.stringify(value));
    const later = Date.now() + 3_600_000;
    switch (path) {
      case '/client/register':
        return answer(200, {
          clientId: 'may-nay',
          clientSecret: secret('may'),
          clientSecretExpiresAt: Math.floor(later / 1000),
        });
      case '/device_authorization':
        return answer(200, {
          deviceCode: secret('ma'),
          userCode: 'QKPL-ZXRT',
          verificationUri: `${portal.url}/nhap-ma`,
          verificationUriComplete: `${portal.url}/nhap-ma?user_code=QKPL-ZXRT`,
          expiresIn: 600,
          interval: 1,
        });
      case '/token':
        if (!isApproved) return answer(400, { error: 'authorization_pending' });
        return answer(200, {
          accessToken: secret('phien'),
          refreshToken: secret('lam-moi'),
          expiresIn: 3600,
          tokenType: 'Bearer',
        });
      case '/federation/credentials':
        return answer(200, {
          roleCredentials: {
            accessKeyId: 'ASIACUATHU',
            secretAccessKey: secret('khoa'),
            sessionToken: secret('tam'),
            expiration: later,
          },
        });
    }
    const isSigned = String(request.headers.authorization).startsWith('AWS4-HMAC-SHA256');
    answer(isSigned ? 200 : 403, { message: isSigned ? 'Chào' : 'Thiếu chữ ký' });
  });
  const portal: AwsPortal = {
    url: '',
    received: [],
    issued: [],
    approve: () => {
      isApproved = true;
    },
    stop: () =>
      new Promise((done) => {
        server.close(() => done());
        server.closeAllConnections();
      }),
  };
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  portal.url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return portal;
}

/** Ghi `~/.aws/config` vào thư mục nhà giả của phần ruột. */
export async function writeProfiles(bridgeFolder: string, { url }: AwsPortal): Promise<void> {
  const folder = join(bridgeFolder, 'nha', '.aws');
  await mkdir(folder, { recursive: true });
  const lines = [
    '[default]',
    'aws_access_key_id = AKMACDINH',
    'aws_secret_access_key = khoa-mac-dinh',
    'region = eu-west-1',
    '[sso-session công ty]',
    'sso_start_url = https://cong-ty.awsapps.com/start',
    'sso_region = us-east-1',
    '[profile kho hàng]',
    'sso_session = công ty',
    'sso_account_id = 123456789012',
    'sso_role_name = DocKho',
    'region = ap-southeast-1',
    `endpoint_url = ${url}`,
    '[profile vai trò khác]',
    'role_arn = arn:aws:iam::123456789012:role/khac',
    'source_profile = default',
  ];
  await writeFile(join(folder, 'config'), `${lines.join('\n')}\n`);
}
