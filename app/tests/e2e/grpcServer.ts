import { readFileSync } from 'node:fs';
import {
  createSecureServer,
  createServer,
  constants as h2,
  type ServerHttp2Stream,
} from 'node:http2';
import type { AddressInfo } from 'node:net';
import fixtures from './grpc/fixtures.json' with { type: 'json' };
import { selfSigned } from './secure';

/** One call the server received. */
export interface GrpcCall {
  path: string;
  headers: Record<string, unknown>;
  messages: Buffer[];
  finished: boolean;
  cancelled: boolean;
}

interface Setup {
  reflection?: boolean;
  /** The folder for self-signed certificates, new each time so no key sits in the source. */
  tlsIn?: string;
}

const REFLECTION = /^\/grpc\.reflection\.v1(alpha)?\./;

/** The gRPC server of `crates/testkit/grpc/api/shop.proto`, understanding just enough protobuf for tests. */
export async function startGrpc({ reflection = true, tlsIn }: Setup = {}) {
  const calls: GrpcCall[] = [];
  const server = tlsIn ? createSecureServer(certified(tlsIn)) : createServer();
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

function certified(folder: string) {
  const { key, cert } = selfSigned(folder, 'grpc', 'May thu', 10);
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
        // Field 7 is `list_services`; any other question returns every file at once.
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
    // Really the orders should be combined; returning the last is enough to see the server waited for sending
    // to finish.
    const last = call.messages.at(-1);
    if (method === 'Collect' && last) send(stream, last);
    stream.end();
  });
}

/** Refuses at once: the status is in the headers, with no body. */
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

/**
 * Sends the order `cash` times, each with another code. A later field overrides an earlier one, so appending
 * suffices.
 */
function spread(stream: ServerHttp2Stream, order: Buffer): void {
  for (let id = 1; id <= cash(order); id++) {
    send(stream, Buffer.concat([order, Buffer.from([0x08, ...varint(id)])]));
  }
}

function varint(value: number): number[] {
  return value < 128 ? [value] : [(value % 128) | 128, ...varint(Math.floor(value / 128))];
}

/** Field number 12 of `Order`. */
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
