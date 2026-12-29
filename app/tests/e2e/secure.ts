import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import type { RequestListener } from 'node:http';
import { createServer } from 'node:https';
import { type AddressInfo, connect } from 'node:net';
import { join } from 'node:path';

const greet: RequestListener = (_, response) =>
  response.writeHead(200, { 'content-type': 'application/json' }).end('{"an_toan":true}');

/** Created anew each time so no key sits in the source. */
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
 * An HTTPS server with a self-signed certificate. `asksClient` asks for a client certificate without
 * requiring it. WebSocket upgrades are passed intact to port `sockets`.
 */
export async function startSelfSigned(
  folder: string,
  {
    answer = greet,
    asksClient = false,
    sockets = 0,
  }: { answer?: RequestListener; asksClient?: boolean; sockets?: number } = {},
) {
  const { key, cert } = selfSigned(folder, 'may-thu', 'May thu', 10);
  const pair = { key: readFileSync(key), cert: readFileSync(cert) };
  const server = createServer(
    { ...pair, requestCert: asksClient, rejectUnauthorized: false },
    answer,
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
    /** The PEM file for the tester to declare as an additional trusted CA. */
    cert,
    stop: () => {
      server.close();
      server.closeAllConnections();
    },
  };
}
