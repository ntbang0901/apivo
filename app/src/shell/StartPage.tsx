import { Button } from '@/ui/Button';
import { Kbd } from '@/ui/Kbd';
import { contributions, findCommand } from './registry';
import styles from './StartPage.module.css';
import { shortcutOf } from './shortcuts';

const USEFUL = [
  'app.search',
  'request.send',
  'file.save',
  'tab.reopen',
  'view.sidebar',
  'view.drawer',
];

/** Hiện khi không có tab nào mở. */
export function StartPage() {
  return (
    <div className={styles.page}>
      <div className={styles.creators}>
        {contributions('creators').map(({ id, title, icon, run }) => (
          <Button key={id} icon={icon} onClick={() => void run()}>
            {title()}
          </Button>
        ))}
      </div>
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
    </div>
  );
}
