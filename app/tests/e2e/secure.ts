import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:https';
import { type AddressInfo, connect } from 'node:net';
import { join } from 'node:path';

/**
 * Server HTTPS dùng chứng chỉ tự ký, tạo mới mỗi lần để không khóa nào nằm trong mã nguồn. Lời xin mở
 * WebSocket được chuyển nguyên vẹn tới cổng `sockets`.
 */
export async function startSelfSigned(folder: string, sockets = 0) {
  const key = join(folder, 'may-thu.key');
  const cert = join(folder, 'may-thu.crt');
  const options = [
    ['-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes'],
    ['-keyout', key, '-out', cert, '-days', '10'],
    ['-subj', '/CN=May thu', '-addext', 'subjectAltName=IP:127.0.0.1'],
  ];
  execFileSync('openssl', ['req', '-x509', ...options.flat()], { stdio: 'ignore' });
  const server = createServer({ key: readFileSync(key), cert: readFileSync(cert) }, (_, response) =>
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
