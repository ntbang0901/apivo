import { Link, SquareTerminal } from 'lucide-react';
import { t } from '@/i18n';
import { findCommand, itemEntries, runCommand } from '@/shell/registry';
import { useDocs } from '@/state/docs';
import { useTree } from '@/state/tree';
import { Menu, type MenuAction, type MenuEntry } from '@/ui/Menu';
import { Tooltip } from '@/ui/Tooltip';
import styles from './ItemHeader.module.css';

/** Nút đôi "Chia sẻ" và chép link. Request chưa có chỗ trong cây thì chỉ chia sẻ được bằng cURL. */
export function ShareButtons({ id }: { id: string }) {
  const node = useTree((state) => state.nodes[id]);
  const isRequest = useDocs(({ docs }) => docs[id]?.doc.kind === 'request');
  const link = node && (itemEntries('share', [node])[0] as MenuAction | undefined);
  const entries = (): MenuEntry[] => {
    if (node) {
      return ['share', 'copyCurl', 'export'].flatMap((menu) => itemEntries(menu, [node]));
    }
    const curl = findCommand('snippets.copyCurl');
    return [
      curl && {
        label: curl.title(),
        icon: SquareTerminal,
        onSelect: () => runCommand(curl.id),
      },
    ];
  };
  if (!node && !isRequest) return null;
  const copy = node ? t('Sao chép link') : t('Lưu trước thì mới có link');
  return (
    <span className={styles.share}>
      <Menu align="end" items={entries}>
        <button type="button" className={styles.shareMenu}>
          {t('Chia sẻ')}
        </button>
      </Menu>
      <Tooltip content={copy}>
        <button
          type="button"
          className={styles.shareLink}
          aria-label={copy}
          aria-disabled={!link}
          onClick={() => link?.onSelect()}
        >
          <Link size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
        </button>
      </Tooltip>
    </span>
  );
}
