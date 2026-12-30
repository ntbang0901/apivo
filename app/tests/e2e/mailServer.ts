import { createServer } from 'node:net';
import { createInterface } from 'node:readline';

/** A mail server that keeps what it is given, unfolded from quoted-printable. */
export async function startMailServer() {
  const mails: string[] = [];
  const server = createServer((socket) => {
    let body: string[] | null = null;
    socket.write('220 test\r\n');
    createInterface(socket).on('line', (line) => {
      if (body && line !== '.') {
        body.push(line);
        return;
      }
      let answer = '250 ok';
      if (body) {
        mails.push(body.join('\n').replaceAll('=\n', '').replaceAll('=3D', '='));
        body = null;
      } else if (line === 'DATA') {
        body = [];
        answer = '354 go on';
      } else if (line === 'QUIT') answer = '221 bye';
      socket.write(`${answer}\r\n`);
    });
    socket.on('error', () => {});
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const address = server.address();
  return {
    port: typeof address === 'object' && address ? address.port : 0,
    mails,
    stop: () => server.close(),
  };
}
