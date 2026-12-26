import { type Completion, CompletionContext } from '@codemirror/autocomplete';
import { json } from '@codemirror/lang-json';
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { describe, expect, it } from 'vitest';
import { fieldShape, orderShape } from '../../../../tests/grpc';
import { protoCompletion } from './complete';
import { protoFlaws } from './lint';
import { slotAt, typeText } from './shape';

const stateOf = (doc: string) => EditorState.create({ doc, extensions: json() });

const flawsOf = (doc: string) =>
  protoFlaws(stateOf(doc), orderShape).map((flaw) => [doc.slice(flaw.from, flaw.to), flaw.message]);

/** `|` là chỗ con trỏ. */
function offered(marked: string): string[] {
  const pos = marked.indexOf('|');
  const state = stateOf(marked.replace('|', ''));
  const found = protoCompletion(orderShape)(new CompletionContext(state, pos, true));
  return (found?.options ?? []).map((option: Completion) => option.displayLabel ?? option.label);
}

describe('soát message theo kiểu của method', () => {
  it('message đúng thì không gạch chỗ nào, kể cả tên viết kiểu camelCase', () => {
    const doc = '{"orderId": "a", "state": 1, "items": [{"quantity": "3"}], "labels": {"k": "v"}}';
    expect(flawsOf(doc)).toEqual([]);
  });

  it('chỉ ra trường lạ, kiểu sai và giá trị enum không có', () => {
    const doc = '{"ma": 1, "state": "MOI", "items": {}, "paid": "true"}';
    expect(flawsOf(doc)).toEqual([
      ['"ma"', 'shop.v1.Order không có trường “ma”'],
      ['"MOI"', 'shop.v1.State không có giá trị này. Có: STATE_UNKNOWN, STATE_NEW'],
      ['{}', 'Trường này là danh sách, cần [ ]'],
      ['"true"', 'Cần true hoặc false (bool)'],
    ]);
  });

  it('chỉ ra hai trường cùng một oneof, trường để null thì không tính', () => {
    const order = { name: 'shop.v1.Order', comment: '' };
    const pay = ['card', 'cash'].map((name) =>
      fieldShape(name, { kind: 'scalar', type: 'string' }, { oneof: 'pay' }),
    );
    const shape = { ...orderShape, messages: [{ ...order, fields: pay }] };
    const marked = (doc: string) => protoFlaws(stateOf(doc), shape).map((flaw) => flaw.message);
    expect(marked('{"card": "a", "cash": "b"}')).toEqual([
      '“cash” và “card” cùng thuộc pay, chỉ được đặt một',
    ]);
    expect(marked('{"card": null, "cash": "b"}')).toEqual([]);
  });

  it('chỗ có biến thì chưa biết được nên không gạch', () => {
    const doc = '{"order_id": "{{id}}", "state": "{{s}}", "paid": {{paid}}}';
    expect(flawsOf(doc)).toEqual([]);
  });
});

describe('gợi ý trong message', () => {
  it('gợi ý những trường chưa viết', () => {
    expect(offered('{"order_id": "a", |}')).toEqual(['state', 'items', 'labels', 'paid']);
  });

  it('gợi ý trường của message lồng trong danh sách', () => {
    expect(offered('{"items": [{|}]}')).toEqual(['sku', 'quantity']);
  });

  it('giữa cặp nháy tự đóng thì chỉ lọc theo phần đã gõ, và chọn xong không thừa dấu nháy', () => {
    const state = stateOf('{""}');
    const found = protoCompletion(orderShape)(new CompletionContext(state, 2, false));
    const chosen = found?.options[0];
    // CodeMirror lọc gợi ý theo đoạn từ `from` tới `to`, nên đoạn đó không được gồm dấu đóng.
    expect([found?.from, found?.to ?? 2]).toEqual([1, 2]);
    const view = new EditorView({ state });
    if (typeof chosen?.apply !== 'function') throw new Error('gợi ý không tự chèn');
    chosen.apply(view, chosen, 1, 2);
    expect(view.state.doc.toString()).toBe('{"order_id": ""}');
    view.destroy();
  });

  it('gợi ý giá trị enum và true/false', () => {
    expect(offered('{"state": |}')).toEqual(['"STATE_UNKNOWN"', '"STATE_NEW"']);
    expect(offered('{"paid": |}')).toEqual(['true', 'false']);
  });
});

it('kiểu của một chỗ viết như trong .proto', () => {
  const at = (path: (string | null)[]) => {
    const slot = slotAt(orderShape, path);
    return slot && typeText(slot);
  };
  expect(at(['items'])).toBe('repeated shop.v1.Item');
  expect(at(['items', null, 'quantity'])).toBe('int32');
  expect(at(['labels'])).toBe('map<string, string>');
  expect(at(['khong_co'])).toBeNull();
});
