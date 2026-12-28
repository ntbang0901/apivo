import { beforeEach, describe, expect, it } from 'vitest';
import { hasPlace } from '@/shell/openPlace';
import { findCommand, isUsable, register, runCommand } from '@/shell/registry';
import { docOf, newRequest } from '@/state/docs';
import { isUntouched } from '@/state/drafts';
import { newDraft, useTabs } from '@/state/tabs';
import { fakeEngine } from '../../../tests/engine';
import { fakeSocketKind, socket } from '../../../tests/kinds';
import { fillWorld } from '../../../tests/world';
import { FEATURES } from '..';
import { otherKinds } from './otherKinds';

const calls: string[] = [];
// Thử việc chung của một loại mục bằng loại giả, nên để tính năng WebSocket thật ra ngoài.
register(...FEATURES.filter(({ id }) => id !== 'sockets'));

beforeEach(() => {
  calls.length = 0;
  fakeEngine();
  fillWorld();
});

const openSocket = () => {
  const id = newDraft(socket({ url: 'wss://a.test' }));
  useTabs.setState({ active: { type: 'item', id } });
  return id;
};
const usable = (name: string) => {
  const command = findCommand(name);
  return command !== undefined && isUsable(command);
};

describe('lệnh theo loại mục đang mở', () => {
  it('loại chưa soạn được thì không gửi được và kết quả tìm chỉ để xem', () => {
    openSocket();
    expect(usable('request.send')).toBe(false);
    expect(usable('request.address')).toBe(false);
    expect(hasPlace('websocket', '/url')).toBe(true);
    expect(hasPlace('websocket', '/headers/0/value')).toBe(false);
  });

  it('loại đã khai thì phím gửi gọi đúng việc của nó', () => {
    register({ id: 'fakeSocket', itemKinds: [fakeSocketKind(calls)] });
    const id = openSocket();
    expect(findCommand('request.send')?.title()).toBe('Send or connect');
    expect(findCommand('request.cancel')?.title()).toBe('Cancel or disconnect');
    expect(usable('request.cancel')).toBe(false);
    expect(usable('request.sendAndSave')).toBe(false);
    runCommand('request.send');
    expect(calls).toEqual([`go ${id}`]);
    expect(hasPlace('websocket', '/headers/0/value')).toBe(true);
  });
});

it('request trống đổi sang loại khác vẫn là nháp trống', () => {
  register({ id: 'fakeSocket', itemKinds: [fakeSocketKind(calls)] });
  const id = newRequest();
  const change = otherKinds(id).find(
    (one) => one && one !== '-' && 'onSelect' in one && one.label === 'WebSocket',
  );
  (change as { onSelect: () => void }).onSelect();
  const open = docOf(id);
  expect(open?.doc.kind).toBe('websocket');
  expect(open && isUntouched(open)).toBe(true);
});
