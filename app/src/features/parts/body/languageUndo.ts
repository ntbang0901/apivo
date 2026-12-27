import { invertedEffects, isolateHistory } from '@codemirror/commands';
import { StateEffect } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { type RefObject, useEffect, useMemo, useRef } from 'react';
import type { BodyKind } from '@/engine/api';

interface Turn {
  from: BodyKind;
  to: BodyKind;
}

const turned = StateEffect.define<Turn>();

/**
 * Ngôn ngữ của raw nằm trong tài liệu chứ không nằm trong chữ, nên lịch sử của khung soạn không tự
 * biết. Ghi mỗi lần đổi vào đó để hoàn tác đi ngược đúng thứ tự người dùng đã làm.
 */
export function useLanguageUndo(
  view: RefObject<EditorView | null>,
  kind: BodyKind,
  onBack: (kind: BodyKind) => void,
) {
  const last = useRef(kind);
  const back = useRef(onBack);
  back.current = onBack;
  useEffect(() => {
    const from = last.current;
    last.current = kind;
    if (from === kind) return;
    view.current?.dispatch({
      effects: turned.of({ from, to: kind }),
      annotations: isolateHistory.of('full'),
    });
  }, [view, kind]);
  return useMemo(
    () => [
      invertedEffects.of(({ effects }) =>
        effects.flatMap((effect) =>
          effect.is(turned) ? [turned.of({ from: effect.value.to, to: effect.value.from })] : [],
        ),
      ),
      EditorView.updateListener.of(({ transactions }) => {
        for (const one of transactions) {
          if (!one.isUserEvent('undo') && !one.isUserEvent('redo')) continue;
          for (const effect of one.effects) {
            if (!effect.is(turned)) continue;
            last.current = effect.value.to;
            back.current(effect.value.to);
          }
        }
      }),
    ],
    [],
  );
}
