import { House } from 'lucide-react';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { useSession } from '@/state/session';
import type { TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Kbd } from '@/ui/Kbd';
import { FirstSteps } from './FirstSteps';
import { contributions, findCommand } from './registry';
import { ScratchStrip } from './Scratch';
import { Continue, OtherWorkspaces } from './StartLists';
import styles from './StartPage.module.css';
import { shortcutOf } from './shortcuts';

const USEFUL = ['app.search', 'request.send', 'file.save', 'workspace.switch', 'tab.reopen'];

export const HOME: TabData = { type: 'home', id: 'home' };

/** Trang chủ, cũng là thứ hiện ra khi không có tab nào mở. */
export function StartPage() {
  const isScratch = useSession((state) => state.workspace?.scratch);
  const isEmpty = useTree(
    ({ collections, environments }) => collections.length + environments.length === 0,
  );
  const hasDrafts = useDocs(({ docs }) => Object.keys(docs).length > 0);
  return (
    <div className={styles.page}>
      {isScratch && <ScratchStrip />}
      {isEmpty && !hasDrafts ? (
        <FirstSteps />
      ) : (
        <div className={styles.columns}>
          <Continue />
          <div className={styles.side}>
            <Creators />
            <OtherWorkspaces />
            <Shortcuts />
          </div>
        </div>
      )}
    </div>
  );
}

export function HomeLabel() {
  return (
    <>
      <House size={14} aria-hidden />
      <span>{t('Trang chủ')}</span>
    </>
  );
}

function Creators() {
  return (
    <section>
      <h2 className={styles.heading}>{t('Tạo mới')}</h2>
      <div className={styles.creators}>
        {contributions('creators').map(({ id, title, icon, run }) => (
          <Button key={id} icon={icon} onClick={() => void run()}>
            {title()}
          </Button>
        ))}
      </div>
    </section>
  );
}

function Shortcuts() {
  return (
    <section>
      <h2 className={styles.heading}>{t('Phím tắt hay dùng')}</h2>
      <dl className={styles.keys}>
        {USEFUL.map((id) => {
          const command = findCommand(id);
          const keys = command && shortcutOf(command);
          return (
            keys && (
              <div key={id} className={styles.key}>
                <dt>{command.title()}</dt>
                <dd>
                  <Kbd keys={keys} />
                </dd>
              </div>
            )
          );
        })}
      </dl>
    </section>
  );
}
