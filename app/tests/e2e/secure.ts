import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import type { RequestListener } from 'node:http';
import { createServer } from 'node:https';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';

/** Server HTTPS dùng chứng chỉ tự ký, tạo mới mỗi lần để không khóa nào nằm trong mã nguồn. */
export async function startSelfSigned(
  folder: string,
  answer: RequestListener = (_, response) =>
    response.writeHead(200, { 'content-type': 'application/json' }).end('{"an_toan":true}'),
) {
  const key = join(folder, 'may-thu.key');
  const cert = join(folder, 'may-thu.crt');
  const options = [
    ['-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes'],
    ['-keyout', key, '-out', cert, '-days', '10'],
    ['-subj', '/CN=May thu', '-addext', 'subjectAltName=IP:127.0.0.1'],
  ];
  execFileSync('openssl', ['req', '-x509', ...options.flat()], { stdio: 'ignore' });
  const server = createServer({ key: readFileSync(key), cert: readFileSync(cert) }, answer);
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  return {
    url: `https://127.0.0.1:${(server.address() as AddressInfo).port}`,
    /** File PEM để người thử khai là CA tin thêm. */
    cert,
    stop: () => {
      server.close();
      server.closeAllConnections();
    },
  };
}
