import { forceParsing, language } from '@codemirror/language';
import { ViewPlugin, type ViewUpdate } from '@codemirror/view';

/** Cây cú pháp của chữ dài hơn thế này tốn bộ nhớ hơn là đáng. */
const MOST = 5_000_000;
/** Mỗi lượt đọc ngắn hơn một khung hình, rồi nhường cho việc cuộn và gõ. */
const SLICE = 10;
const REST = 30;

/**
 * Đọc cú pháp của cả body lúc rảnh. CodeMirror chỉ đọc quanh phần đang hiện, nên nhảy xa tới một kết quả
 * tìm thì chữ hiện ra trắng rồi mới có màu.
 */
export const parseAhead = ViewPlugin.define((view) => {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const plan = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const { doc } = view.state;
      if (!view.state.facet(language) || doc.length > MOST) return;
      if (!forceParsing(view, doc.length, SLICE)) plan();
    }, REST);
  };
  plan();
  return {
    update({ docChanged, startState, state }: ViewUpdate) {
      if (docChanged || startState.facet(language) !== state.facet(language)) plan();
    },
    destroy: () => clearTimeout(timer),
  };
});
