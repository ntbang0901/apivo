import { ClipboardPaste, Copy, Scissors } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { copyText } from '@/ui/copy';
import { openDialog } from '@/ui/dialogs';
import type { MenuEntry } from '@/ui/Menu';
import { toastError } from '@/ui/toast';
import type { FocusedText } from './focused';
import { JwtDialog, TextDialog } from './TextDialog';
import { textActions } from './textActions';
import { decodeBase64, decodeUrl, encodeBase64, encodeUrl, readJwt } from './transform';

/** Ways to transform the selected text. Read-only places show the result for copying. */
export function transformItems(text: string, replace?: (text: string) => void): MenuEntry[] {
  const show = (title: string, result: string) =>
    void openDialog((close) => <TextDialog title={title} text={result} onClose={() => close()} />);
  const item = (label: string, work: (text: string) => string | null): MenuEntry => {
    const result = work(text);
    return {
      label,
      disabled: result === null,
      onSelect: () => {
        if (result !== null) (replace ?? ((found) => show(label, found)))(result);
      },
    };
  };
  const jwt = readJwt(text);
  return [
    item(t('URL-encode'), encodeUrl),
    item(t('URL-decode'), decodeUrl),
    item(t('Base64-encode'), encodeBase64),
    item(t('Base64-decode'), decodeBase64),
    jwt && {
      label: t('View JWT'),
      onSelect: () => void openDialog((close) => <JwtDialog jwt={jwt} onClose={() => close()} />),
    },
  ];
}

/**
 * The menu of the selected text in an input, replacing the system menu, so it includes cut, copy and paste.
 */
export function selectionMenu(field: FocusedText): MenuEntry[] {
  const { replace } = field;
  const text = field.selected();
  return [
    replace && {
      label: t('Cut'),
      icon: Scissors,
      onSelect: () => {
        platform.copy(text).then(
          () => replace(''),
          (error) => toastError(t("Couldn't copy"), error),
        );
      },
    },
    { label: t('Copy'), icon: Copy, onSelect: () => void copyText(text) },
    replace && {
      label: t('Paste'),
      icon: ClipboardPaste,
      onSelect: () => {
        platform.paste().then(replace, (error) => toastError(t('Could not paste'), error));
      },
    },
    '-',
    ...textActions().map(({ title, icon, run }) => ({
      label: title(),
      icon,
      onSelect: () => void run(field),
    })),
    ...transformItems(text, replace),
  ];
}
