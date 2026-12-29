import { beforeEach, describe, expect, it } from 'vitest';
import type { PartChange } from '@/engine/api';
import { useTree } from '@/state/tree';
import { describePart } from './describe';

const part = (extra: Partial<PartChange>): PartChange => ({
  part: 'headers',
  kind: 'changed',
  name: null,
  lines: null,
  ...extra,
});
const told = (extra: Partial<PartChange>) => describePart(part(extra));

describe('describing a changed part', () => {
  beforeEach(() => useTree.setState(useTree.getInitialState(), true));

  it('speaks in names the user sees', () => {
    expect(told({ kind: 'added', name: 'X-Trace' })).toBe('Headers: added X-Trace');
    expect(told({ part: 'pathParams', kind: 'removed', name: 'ma' })).toBe(
      'Path variables: removed ma',
    );
    expect(told({ part: 'body', name: 'text', lines: 3 })).toBe('Body: 3 lines changed');
    expect(told({ part: 'body', name: 'text' })).toBe('Body: content changed');
    expect(told({ part: 'message', name: 'text' })).toBe('Current message: content changed');
    expect(told({ part: 'auth', kind: 'removed' })).toBe('Authorization: removed');
    expect(told({ part: 'x-la' })).toBe('x-la: changed');
  });

  it('settings and scripts go by their names in the editor, not by file keys', () => {
    expect(told({ part: 'settings', name: 'timeoutMs' })).toBe('Settings: changed Wait at most');
    expect(told({ part: 'settings', name: 'disabledTls' })).toBe(
      'Settings: changed Allowed TLS versions',
    );
    expect(told({ part: 'settings', name: 'httpVersion' })).toBe('Settings: changed HTTP version');
    expect(told({ part: 'settings', name: 'hiddenHeaders' })).toBe(
      'Settings: changed Auto headers turned off',
    );
    expect(told({ part: 'settings', name: 'proxy' })).toBe('Settings: changed Proxy');
    expect(told({ part: 'settings', name: 'khoaLa' })).toBe('Settings: changed khoaLa');
    expect(told({ part: 'scripts', kind: 'added', name: 'afterResponse' })).toBe(
      'Scripts: added Post-response',
    );
  });

  it('WebSocket connections go by their names in the editor', () => {
    expect(told({ part: 'connection', kind: 'added', name: 'protocols' })).toBe(
      'Connection: added Subprotocol',
    );
    expect(told({ part: 'connection', name: 'reconnectAttempts' })).toBe(
      'Connection: changed Reconnect attempts after a drop',
    );
    expect(told({ part: 'connection', name: 'reconnectIntervalMs' })).toBe(
      'Connection: changed Delay between attempts',
    );
    expect(told({ part: 'connection', name: 'maxMessageMb' })).toBe(
      'Connection: changed Largest message size',
    );
  });

  it('gRPC items go by their names in the editor', () => {
    expect(told({ part: 'metadata', kind: 'added', name: 'x-nguon' })).toBe(
      'Metadata: added x-nguon',
    );
    expect(told({ part: 'definition', name: 'importPaths' })).toBe(
      'gRPC definition: changed Import paths',
    );
    expect(told({ part: 'options', kind: 'added', name: 'deadlineMs' })).toBe(
      'Call settings: added Deadline',
    );
    // The only child key of a collection's `grpc` is `definition`, and saying it only repeats the part name.
    expect(told({ part: 'grpc', kind: 'added', name: 'definition' })).toBe(
      'gRPC definition: added',
    );
  });

  it('mock settings go by their names in the editor', () => {
    expect(told({ part: 'match', kind: 'added', name: 'body' })).toBe(
      'Choose an example: added Compare the whole body',
    );
    expect(told({ part: 'match', name: 'headers' })).toBe(
      'Choose an example: changed Also compare these headers',
    );
    expect(told({ part: 'match', kind: 'removed', name: 'loose' })).toBe(
      'Choose an example: removed Accept slightly mistyped paths',
    );
    expect(told({ part: 'scenarios', name: 'hết hàng' })).toBe('Scenarios: changed hết hàng');
    expect(told({ part: 'address', name: 'environment' })).toBe(
      'Environment pointing at the mock: changed',
    );
  });

  it('no IDs on screen', () => {
    const node = { id: 'e-1', name: 'Chạy thật' } as never;
    useTree.setState({ nodes: { 'e-1': node } });
    expect(told({ part: 'environments', kind: 'added', name: 'e-1' })).toBe(
      'Environments: added Chạy thật',
    );
    expect(told({ part: 'environments', kind: 'removed', name: 'da-xoa' })).toBe(
      'Environments: removed',
    );
    expect(told({ part: 'link', name: 'to' })).toBe('Linked request: changed');
  });
});
