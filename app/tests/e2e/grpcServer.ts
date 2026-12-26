import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import {
  createSecureServer,
  createServer,
  constants as h2,
  type ServerHttp2Stream,
} from 'node:http2';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';
import fixtures from './grpc/fixtures.json' with { type: 'json' };

/** Một lời gọi server đã nhận. */
export interface GrpcCall {
  path: string;
  headers: Record<string, unknown>;
  messages: Buffer[];
  finished: boolean;
  cancelled: boolean;
}

interface Setup {
  reflection?: boolean;
  /** Thư mục để tạo chứng chỉ tự ký, mới mỗi lần để không khóa nào nằm trong mã nguồn. */
  tlsIn?: string;
}

const REFLECTION = /^\/grpc\.reflection\.v1(alpha)?\./;

/** Server gRPC của `crates/testkit/grpc/api/shop.proto`, chỉ hiểu protobuf đủ cho test. */
export async function startGrpc({ reflection = true, tlsIn }: Setup = {}) {
  const calls: GrpcCall[] = [];
  const server = tlsIn ? createSecureServer(selfSigned(tlsIn)) : createServer();
  const sessions = new Set<{ destroy(): void }>();
  server.on('session', (session) => sessions.add(session));
  server.on('stream', (stream, headers) => {
    const call = {
      path: String(headers[':path']),
      headers: { ...headers },
      messages: [] as Buffer[],
      finished: false,
      cancelled: false,
    };
    calls.push(call);
    serve(stream as ServerHttp2Stream, call, reflection);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const host = `127.0.0.1:${(server.address() as AddressInfo).port}`;
  return {
    host,
    calls,
    of: (method: string) => calls.filter((call) => call.path === `/shop.v1.Orders/${method}`),
    stop: () => {
      server.close();
      for (const session of sessions) session.destroy();
    },
  };
}

function selfSigned(folder: string) {
  const key = join(folder, 'grpc.key');
  const cert = join(folder, 'grpc.crt');
  const options = [
    ['-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes'],
    ['-keyout', key, '-out', cert, '-days', '10'],
    ['-subj', '/CN=May thu', '-addext', 'subjectAltName=IP:127.0.0.1'],
  ];
  execFileSync('openssl', ['req', '-x509', ...options.flat()], { stdio: 'ignore' });
  return { key: readFileSync(key), cert: readFileSync(cert) };
}

function serve(stream: ServerHttp2Stream, call: GrpcCall, reflection: boolean): void {
  const method = call.path.replace('/shop.v1.Orders/', '');
  const isReflection = REFLECTION.test(call.path);
  stream.on('error', () => {});
  stream.on('aborted', () => {
    call.cancelled = true;
  });
  stream.on('close', () => {
    if (stream.rstCode === h2.NGHTTP2_CANCEL) call.cancelled = true;
  });
  if (
    isReflection
      ? !reflection
      : !['Echo', 'Collect', 'Chat', 'Spread', 'Wait', 'Refuse'].includes(method)
  ) {
    refuse(stream, { 'grpc-status': '12' });
    return;
  }
  if (method === 'Refuse') {
    refuse(stream, fixtures.refusal);
    return;
  }
  const answer = () => {
    if (stream.headersSent) return;
    stream.respond(
      { ':status': 200, 'content-type': 'application/grpc', 'x-server': 'shop' },
      { waitForTrailers: true },
    );
  };
  stream.on('wantTrailers', () => stream.sendTrailers({ 'grpc-status': '0', 'x-cost': '1' }));
  let pending = Buffer.alloc(0);
  stream.on('data', (data: Buffer) => {
    pending = Buffer.concat([pending, data]);
    while (pending.length >= 5 && pending.length >= 5 + pending.readUInt32BE(1)) {
      const message = pending.subarray(5, 5 + pending.readUInt32BE(1));
      pending = pending.subarray(5 + message.length);
      call.messages.push(message);
      if (method === 'Wait' || method === 'Collect') continue;
      answer();
      if (isReflection) {
        // Trường 7 là `list_services`; câu hỏi nào khác cũng trả mọi file một lượt.
        const listed = message[0] === 0x3a;
        send(stream, Buffer.from(listed ? fixtures.services : fixtures.files, 'base64'));
      } else if (method === 'Spread') {
        spread(stream, message);
      } else {
        send(stream, message);
      }
    }
  });
  stream.on('end', () => {
    call.finished = true;
    if (method === 'Wait' || stream.destroyed) return;
    answer();
    // Thật ra phải gộp các đơn; trả đơn cuối là đủ để thấy server đã đợi gửi xong mới trả lời.
    const last = call.messages.at(-1);
    if (method === 'Collect' && last) send(stream, last);
    stream.end();
  });
}

/** Từ chối ngay: trạng thái nằm trong header, không có body. */
function refuse(stream: ServerHttp2Stream, status: Record<string, string>): void {
  stream.respond(
    { ':status': 200, 'content-type': 'application/grpc', ...status },
    { endStream: true },
  );
}

function send(stream: ServerHttp2Stream, message: Buffer): void {
  const head = Buffer.alloc(5);
  head.writeUInt32BE(message.length, 1);
  stream.write(Buffer.concat([head, message]));
}

/** Gửi lại đơn `cash` lần, mỗi lần một mã. Trường ghi sau đè trường trước, nên chỉ cần nối thêm. */
function spread(stream: ServerHttp2Stream, order: Buffer): void {
  for (let id = 1; id <= cash(order); id++) {
    send(stream, Buffer.concat([order, Buffer.from([0x08, ...varint(id)])]));
  }
}

function varint(value: number): number[] {
  return value < 128 ? [value] : [(value % 128) | 128, ...varint(Math.floor(value / 128))];
}

/** Trường số 12 của `Order`. */
function cash(order: Buffer): number {
  let at = 0;
  const read = () => {
    let value = 0;
    for (let shift = 1; at < order.length; shift *= 128) {
      const byte = order[at++] as number;
      value += (byte % 128) * shift;
      if (byte < 128) break;
    }
    return value;
  };
  while (at < order.length) {
    const tag = read();
    const wire = tag % 8;
    if (wire === 0) {
      const value = read();
      if (tag >> 3 === 12) return value;
    } else if (wire === 2) {
      const length = read();
      at += length;
    } else at += wire === 1 ? 8 : 4;
  }
  return 0;
}
