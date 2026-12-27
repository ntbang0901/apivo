import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { describe, expect, it } from 'vitest';
import { setZone, zone, zoneMark } from './zone';

describe('phần đang giới hạn việc tìm', () => {
  it('đoạn chọn dừng ở đầu dòng thì dòng đó không bị tô', () => {
    const parent = document.body.appendChild(document.createElement('div'));
    const view = new EditorView({
      parent,
      state: EditorState.create({ doc: 'một\nhai\nba\nbốn', extensions: [zone, zoneMark] }),
    });
    const { from } = view.state.doc.line(2);
    view.dispatch({ effects: setZone.of({ from, to: view.state.doc.line(4).from }) });
    const marked = [...parent.querySelectorAll('.cm-findZone')].map((line) => line.textContent);
    expect(marked).toEqual(['hai', 'ba']);
    view.destroy();
  });
});
