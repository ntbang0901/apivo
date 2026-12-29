import { createHash } from 'node:crypto';
import { createServer, type IncomingMessage } from 'node:http';
import type { AddressInfo } from 'node:net';
import type { Duplex } from 'node:stream';

/** One handshake the server received. */
export interface Visit {
  path: string;
  headers: IncomingMessage['headers'];
  /** The close code the client sent, when it sent one. */
  closedWith?: number;
}

export interface SocketServer {
  url: string;
  visits: Visit[];
  stop(): Promise<void>;
}

const TEXT = 1;
const BINARY = 2;
const CLOSE = 8;
const PING = 9;
const PONG = 10;

/** A frame from the server, unmasked. */
function frame(kind: number, payload: Buffer): Buffer {
  const size = payload.length;
  const long = size < 126 ? 0 : size < 65536 ? 2 : 8;
  const head = Buffer.alloc(2 + long);
  head[0] = 0x80 | kind;
  head[1] = long === 0 ? size : long === 2 ? 126 : 127;
  if (long === 2) head.writeUInt16BE(size, 2);
  if (long === 8) head.writeBigUInt64BE(BigInt(size), 2);
  return Buffer.concat([head, payload]);
}

const closing = (code: number, reason = '') => {
  const payload = Buffer.alloc(2 + Buffer.byteLength(reason));
  payload.writeUInt16BE(code, 0);
  payload.write(reason, 2);
  return frame(CLOSE, payload);
};

/** Reads client frames, joining fragmented messages. */
function reader(onMessage: (kind: number, payload: Buffer) => void) {
  let held = Buffer.alloc(0);
  let parts: Buffer[] = [];
  let first = TEXT;
  return (chunk: Buffer) => {
    held = Buffer.concat([held, chunk]);
    while (held.length >= 2) {
      const code = (held[1] as number) & 0x7f;
      const long = code < 126 ? 0 : code === 126 ? 2 : 8;
      const start = 2 + long + 4;
      if (held.length < start) return;
      const size =
        long === 0 ? code : long === 2 ? held.readUInt16BE(2) : Number(held.readBigUInt64BE(2));
      if (held.length < start + size) return;
      const mask = held.subarray(start - 4, start);
      const payload = Buffer.from(held.subarray(start, start + size));
      for (let at = 0; at < payload.length; at++)
        payload[at] = (payload[at] as number) ^ (mask[at % 4] as number);
      const isLast = ((held[0] as number) & 0x80) !== 0;
      const kind = (held[0] as number) & 0x0f;
      held = held.subarray(start + size);
      if (kind >= CLOSE) onMessage(kind, payload);
      else {
        if (kind !== 0) first = kind;
        parts.push(payload);
        if (!isLast) continue;
        onMessage(first, Buffer.concat(parts));
        parts = [];
      }
    }
  };
}

/** The accepting handshake, or with the first subprotocol the client asked for. */
function accept(request: IncomingMessage, socket: Duplex, protocol?: string): void {
  const key = request.headers['sec-websocket-key'] ?? '';
  const proof = createHash('sha1')
    .update(`${key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
    .digest('base64');
  const lines = [
    'HTTP/1.1 101 Switching Protocols',
    'Upgrade: websocket',
    'Connection: Upgrade',
    `Sec-WebSocket-Accept: ${proof}`,
    ...(protocol ? [`Sec-WebSocket-Protocol: ${protocol}`] : []),
  ];
  socket.write(`${lines.join('\r\n')}\r\n\r\n`);
}

function refuse(socket: Duplex, head: string, body = ''): void {
  socket.end(
    `HTTP/1.1 ${head}\r\nContent-Length: ${Buffer.byteLength(body)}\r\nConnection: close\r\n\r\n${body}`,
  );
}

/** Message `at` of the flood, padded to `size` bytes. The `needle` message carries the text to find. */
const flooded = (at: number, size: number, needle: number) => {
  const text = at === needle ? `tin ${at} Đà Lạt mùa thu` : `tin ${at}`;
  return Buffer.from(text.padEnd(size, '.'));
};

/** Sends in batches, waiting for the other side to keep up. */
function flood(socket: Duplex, count: number, size: number, needle: number): void {
  let at = 0;
  const next = () => {
    while (at < count) {
      const batch: Buffer[] = [];
      for (let room = 0; room < 500 && at < count; room++, at++) {
        batch.push(frame(TEXT, flooded(at + 1, size, needle)));
      }
      if (!socket.write(Buffer.concat(batch))) return void socket.once('drain', next);
    }
  };
  next();
}

/** A hand-written WebSocket server, each path behaving its own way. */
export async function startSocketServer(): Promise<SocketServer> {
  const visits: Visit[] = [];
  const open = new Set<Duplex>();
  const server = createServer((_, response) => response.writeHead(404).end('không có gì ở đây'));

  server.on('upgrade', (request: IncomingMessage, socket: Duplex) => {
    open.add(socket);
    socket.on('close', () => open.delete(socket));
    socket.on('error', () => socket.destroy());
    const { pathname, searchParams } = new URL(request.url ?? '/', 'ws://may');
    const visit: Visit = { path: pathname, headers: request.headers };
    visits.push(visit);
    const asked = request.headers['sec-websocket-protocol']?.split(',')[0]?.trim();

    if (pathname === '/403') {
      return refuse(socket, '403 Forbidden', '{"lỗi":"thiếu quyền xem giá"}');
    }
    if (pathname === '/redirect') return refuse(socket, '302 Found\r\nLocation: /echo');
    if (pathname === '/silent') return;
    // An expired session: the first connection succeeds then is cut, later ones are refused.
    if (pathname === '/expired' && visits.filter(({ path }) => path === pathname).length > 1) {
      return refuse(socket, '401 Unauthorized', '{"lỗi":"phiên hết hạn"}');
    }

    accept(request, socket, asked);
    const send = (kind: number, payload: string | Buffer) =>
      socket.write(frame(kind, Buffer.from(payload)));
    socket.on(
      'data',
      reader((kind, payload) => {
        // A stubborn server: answers nothing, not even the close.
        if (pathname === '/stubborn') return;
        if (kind === CLOSE) {
          visit.closedWith = payload.length >= 2 ? payload.readUInt16BE(0) : 1005;
          socket.end(frame(CLOSE, payload));
        } else if (kind === PING) send(PONG, payload);
        else if (pathname === '/cut') socket.destroy();
        else if (pathname === '/echo' && (kind === TEXT || kind === BINARY)) send(kind, payload);
      }),
    );

    if (pathname === '/headers') send(TEXT, JSON.stringify(request.headers));
    if (pathname === '/cut' || pathname === '/expired') setTimeout(() => socket.destroy(), 150);
    if (pathname === '/close') {
      const code = Number(searchParams.get('code') ?? 1000);
      socket.write(closing(code, searchParams.get('reason') ?? ''));
    }
    if (pathname === '/flood') {
      const count = Number(searchParams.get('n') ?? 1000);
      const needle = Number(searchParams.get('needle') ?? 0);
      flood(socket, count, Number(searchParams.get('size') ?? 32), needle);
    }
    if (pathname === '/odd') {
      send(BINARY, Buffer.from([0, 1, 2, 253, 254, 255]));
      send(TEXT, '');
      send(TEXT, JSON.stringify({ dài: 'á'.repeat(2_500_000) }));
      // A text frame that is not UTF-8; a conforming client must disconnect and say so.
      socket.write(frame(TEXT, Buffer.from([0xff, 0xfe])));
    }
  });

  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  return {
    url: `ws://127.0.0.1:${(server.address() as AddressInfo).port}`,
    visits,
    stop: async () => {
      for (const socket of open) socket.destroy();
      server.closeAllConnections();
      await new Promise((done) => server.close(done));
    },
  };
}
