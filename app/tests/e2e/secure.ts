import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:https';
import { type AddressInfo, connect } from 'node:net';
import { join } from 'node:path';

/** Tạo mới mỗi lần để không khóa nào nằm trong mã nguồn. */
export function selfSigned(folder: string, file: string, name: string, days: number) {
  const key = join(folder, `${file}.key`);
  const cert = join(folder, `${file}.crt`);
  const options = [
    ['-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes'],
    ['-keyout', key, '-out', cert, '-days', String(days)],
    ['-subj', `/CN=${name}`, '-addext', 'subjectAltName=IP:127.0.0.1'],
  ];
  execFileSync('openssl', ['req', '-x509', ...options.flat()], { stdio: 'ignore' });
  return { key, cert };
}

/**
 * Server HTTPS dùng chứng chỉ tự ký. `asksClient` thì hỏi chứng chỉ client mà không đòi. Lời xin mở
 * WebSocket được chuyển nguyên vẹn tới cổng `sockets`.
 */
export async function startSelfSigned(folder: string, { asksClient = false, sockets = 0 } = {}) {
  const { key, cert } = selfSigned(folder, 'may-thu', 'May thu', 10);
  const pair = { key: readFileSync(key), cert: readFileSync(cert) };
  const server = createServer(
    { ...pair, requestCert: asksClient, rejectUnauthorized: false },
    (_, response) =>
      response.writeHead(200, { 'content-type': 'application/json' }).end('{"an_toan":true}'),
  );
  server.on('upgrade', ({ url, rawHeaders }, client) => {
    const lines = rawHeaders.map((text, index) => text + (index % 2 ? '\r\n' : ': '));
    const behind = connect(sockets, '127.0.0.1');
    behind.write(`GET ${url} HTTP/1.1\r\n${lines.join('')}\r\n`);
    behind.pipe(client).pipe(behind);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  return {
    url: `https://127.0.0.1:${(server.address() as AddressInfo).port}`,
    stop: () => {
      server.close();
      server.closeAllConnections();
    },
  };
}
