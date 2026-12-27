import { type Completion, CompletionContext } from '@codemirror/autocomplete';
import { json } from '@codemirror/lang-json';
import { ensureSyntaxTree } from '@codemirror/language';
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { describe, expect, it } from 'vitest';
import { fieldShape, orderShape } from '../../../../tests/grpc';
import { protoCompletion } from './complete';
import { hovered } from './hover';
import { protoFlaws } from './lint';
import { slotAt, typeText } from './shape';

/** CodeMirror chỉ phân tích trong một khoảng giờ ngắn, máy bận thì cây còn dở. */
function stateOf(doc: string): EditorState {
  const state = EditorState.create({ doc, extensions: json() });
  ensureSyntaxTree(state, doc.length, 5000);
  return state.update({}).state;
}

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

  it('soát tới cuối message dài, kể cả phần trình soạn chưa kịp phân tích', () => {
    const items = Array.from({ length: 3000 }, (_, i) => `{"quantity": "${i}"}`).join(',\n');
    const doc = `{"items": [${items}],\n"paid": "true"}`;
    const state = EditorState.create({ doc, extensions: json() });
    expect(protoFlaws(state, orderShape).map((flaw) => flaw.message)).toEqual([
      'Cần true hoặc false (bool)',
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

  it('chỉ ra số vượt tầm, số lẻ, khóa map, byte và null mà lúc gọi sẽ bị từ chối', () => {
    const order = { name: 'shop.v1.Order', comment: '' };
    const scalar = (type: string) => ({ kind: 'scalar' as const, type });
    const fields = [
      fieldShape('count', scalar('int32')),
      fieldShape('big', scalar('uint64')),
      fieldShape('notes', scalar('string'), { mapKey: 'int32' }),
      fieldShape('flags', scalar('string'), { mapKey: 'bool' }),
      fieldShape('tags', scalar('string'), { repeated: true }),
      fieldShape('stamp', scalar('bytes')),
    ];
    const shape = { ...orderShape, messages: [{ ...order, fields }] };
    const marked = (doc: string) =>
      protoFlaws(stateOf(doc), shape).map((flaw) => [doc.slice(flaw.from, flaw.to), flaw.message]);
    expect(
      marked(
        '{"count": 3000000000, "big": "-1", "notes": {"a": "x"}, "tags": [null], "stamp": [1, 300]}',
      ),
    ).toEqual([
      ['3000000000', '3000000000 vượt quá tầm của int32'],
      ['"-1"', '-1 vượt quá tầm của uint64'],
      ['"a"', 'Khóa “a” không phải int32'],
      ['null', 'Trong danh sách và map không để null được'],
      ['300', 'Mỗi byte là một số từ 0 tới 255'],
    ]);
    expect(marked('{"count": 1.5, "flags": {"co": "x"}}')).toEqual([
      ['1.5', 'Cần số nguyên (int32)'],
      ['"co"', 'Khóa “co” không phải bool'],
    ]);
    const fine =
      '{"count": "2.0", "big": "18446744073709551615", "notes": {"-3": "x", "{{k}}": "y"}, "flags": {"true": "a"}, "stamp": [0, 255, {{b}}]}';
    expect(marked(fine)).toEqual([]);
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

describe('rê chuột', () => {
  const doc = '{"order_id": "a", "state": 1, "items": [{"quantity": 3}], "labels": {"k": "v"}}';
  const at = (word: string) => {
    const pos = doc.indexOf(word) + (word.startsWith('"') ? 1 : 0);
    const found = hovered(orderShape, stateOf(doc), pos, 1);
    return found && [doc.slice(found.from, found.to), `${typeText(found.slot)} ${found.name}`];
  };

  it('tên trường và giá trị cùng cho thấy khai báo trong .proto', () => {
    expect(at('"order_id"')).toEqual(['"order_id"', 'string order_id']);
    expect(at('"a"')).toEqual(['"a"', 'string order_id']);
    expect(at('1,')?.[1]).toBe('shop.v1.State state');
    expect(at('3}')).toEqual(['3', 'int32 quantity']);
  });

  it('khóa và giá trị của map cho thấy kiểu của cả map', () => {
    expect(at('"k"')).toEqual(['"k"', 'map<string, string> labels']);
    expect(at('"v"')).toEqual(['"v"', 'map<string, string> labels']);
  });

  it('chỗ không thuộc trường nào thì không hiện gì', () => {
    const unknown = '{"ma": "x"}';
    expect(hovered(orderShape, stateOf(unknown), unknown.indexOf('x'), 1)).toBeNull();
    expect(hovered(orderShape, stateOf(doc), 0, 1)).toBeNull();
  });
});
