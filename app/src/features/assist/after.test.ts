import { describe, expect, it } from 'vitest';
import type { ChatMessage } from '@/engine/api';
import { endOf } from './after';

const asked = (seq: number, text: string): ChatMessage => ({
  seq,
  rev: seq,
  entry: { type: 'user', text, items: [], plan: [] },
});
const ended = (seq: number): ChatMessage => ({
  seq,
  rev: seq,
  entry: { type: 'end', stop: 'done', turn: null, changed: 0 },
});

describe('where the turn of a button ends', () => {
  it('does not take an earlier turn that said the same', () => {
    const before = [asked(1, 'fix'), ended(2)];
    expect(endOf(before, 'fix', 2)).toBeNull();
    expect(endOf([...before, asked(3, 'fix')], 'fix', 2)).toBeNull();
    expect(endOf([...before, asked(3, 'fix'), ended(4)], 'fix', 2)).toBe(4);
  });

  it('waits past the turn that was running when it was queued', () => {
    const messages = [asked(1, 'first'), ended(2), asked(3, 'fix')];
    expect(endOf(messages, 'fix', 1)).toBeNull();
  });
});
