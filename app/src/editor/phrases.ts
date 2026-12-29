import { EditorState, type Extension } from '@codemirror/state';
import { t } from '@/i18n';

/** Text of CodeMirror's built-in parts: search announcements, folding, completion, problems. */
export function phrases(): Extension {
  return EditorState.phrases.of({
    close: t('Close'),
    'current match': t('current match'),
    'replaced $ matches': t('replaced $ matches'),
    'replaced match on line $': t('replaced match on line $'),
    'on line': t('on line'),
    '$ unchanged lines': t('$ unchanged lines'),
    'Folded lines': t('Folded lines'),
    'Unfolded lines': t('Unfolded lines'),
    'folded code': t('folded code'),
    unfold: t('unfold'),
    'Fold line': t('Fold line'),
    'Unfold line': t('Unfold line'),
    Completions: t('Suggestions'),
    Diagnostics: t('Problems'),
    'No diagnostics': t('No problems'),
  });
}
