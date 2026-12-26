import { EditorState, type Extension } from '@codemirror/state';
import { t } from '@/i18n';

/** Chữ của ô tìm kiếm và các phần dựng sẵn khác trong khung soạn. */
export function phrases(): Extension {
  return EditorState.phrases.of({
    Find: t('Tìm'),
    Replace: t('Thay bằng'),
    next: t('Tiếp'),
    previous: t('Trước'),
    all: t('Tất cả'),
    'match case': t('Phân biệt hoa thường'),
    'by word': t('Cả từ'),
    regexp: t('Biểu thức chính quy'),
    replace: t('Thay'),
    'replace all': t('Thay hết'),
    close: t('Đóng'),
    'current match': t('chỗ khớp hiện tại'),
    'replaced $ matches': t('đã thay $ chỗ'),
    'replaced match on line $': t('đã thay ở dòng $'),
    'on line': t('ở dòng'),
    'Go to line': t('Tới dòng'),
    go: t('Đi'),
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
