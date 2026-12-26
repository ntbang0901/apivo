import { Braces, ClipboardPaste, Copy, Scissors } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { copyText } from '@/ui/copy';
import { openDialog } from '@/ui/dialogs';
import type { MenuEntry } from '@/ui/Menu';
import { toastError } from '@/ui/toast';
import type { FocusedText } from './focused';
import { JwtDialog, TextDialog } from './TextDialog';
import { variableTools } from './tools';
import { decodeBase64, decodeUrl, encodeBase64, encodeUrl, readJwt } from './transform';

/** Những cách đổi chữ đang chọn. Chỗ chỉ để đọc thì hiện kết quả ra để chép. */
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
    item(t('Mã hóa URL'), encodeUrl),
    item(t('Giải mã URL'), decodeUrl),
    item(t('Mã hóa Base64'), encodeBase64),
    item(t('Giải mã Base64'), decodeBase64),
    jwt && {
      label: t('Xem JWT'),
      onSelect: () => void openDialog((close) => <JwtDialog jwt={jwt} onClose={() => close()} />),
    },
  ];
}

/** Menu của chữ đang chọn trong ô nhập, thay cho menu của hệ điều hành nên có đủ cắt, chép, dán. */
export function selectionMenu(field: FocusedText): MenuEntry[] {
  const { replace } = field;
  const text = field.selected();
  const { extract } = variableTools();
  return [
    replace && {
      label: t('Cắt'),
      icon: Scissors,
      onSelect: () => {
        platform.copy(text).then(
          () => replace(''),
          (error) => toastError(t('Không sao chép được'), error),
        );
      },
    },
    { label: t('Sao chép'), icon: Copy, onSelect: () => void copyText(text) },
    replace && {
      label: t('Dán'),
      icon: ClipboardPaste,
      onSelect: () => {
        platform.paste().then(replace, (error) => toastError(t('Không dán được'), error));
      },
    },
    '-',
    extract && {
      label: t('Tạo biến từ chỗ này…'),
      icon: Braces,
      onSelect: () => void extract(field),
    },
    ...transformItems(text, replace),
  ];
}
