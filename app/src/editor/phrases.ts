import { EditorState, type Extension } from '@codemirror/state';
import { t } from '@/i18n';

/** Chữ của các phần CodeMirror dựng sẵn: lời đọc khi tìm, gập dòng, gợi ý, vấn đề. */
export function phrases(): Extension {
  return EditorState.phrases.of({
    close: t('Đóng'),
    'current match': t('chỗ khớp hiện tại'),
    'replaced $ matches': t('đã thay $ chỗ'),
    'replaced match on line $': t('đã thay ở dòng $'),
    'on line': t('ở dòng'),
    '$ unchanged lines': t('$ dòng giống nhau'),
    'Folded lines': t('Các dòng đã gập'),
    'Unfolded lines': t('Các dòng đã mở'),
    'folded code': t('đoạn đã gập'),
    unfold: t('mở ra'),
    'Fold line': t('Gập dòng'),
    'Unfold line': t('Mở dòng'),
    Completions: t('Gợi ý'),
    Diagnostics: t('Vấn đề'),
    'No diagnostics': t('Không có vấn đề nào'),
  });
}
