import { House } from 'lucide-react';
import { Lockup } from '@/brand/Lockup';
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

/** The home page, also what shows with no tab open. */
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
        <div className={styles.inner}>
          <Hero />
          <div className={styles.columns}>
            <Continue />
            <div className={styles.side}>
              <Creators />
              <OtherWorkspaces />
              <Shortcuts />
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

/** Where you are: the app name, then the open workspace and what is in it. */
function Hero() {
  const name = useSession((state) => state.workspace?.name);
  const collections = useTree((state) => state.collections.length);
  const environments = useTree((state) => state.environments.length);
  return (
    <header className={styles.hero}>
      <Lockup size={52} />
      <div className={styles.here}>
        <h1 className={styles.workspace}>{name}</h1>
        <p>
          {t(
            '{collections} {collections:collection|collections}, {environments} {environments:environment|environments}',
            {
              collections,
              environments,
            },
          )}
        </p>
      </div>
    </header>
  );
}

export function HomeLabel() {
  return (
    <>
      <House size={14} aria-hidden />
      <span>{t('Home')}</span>
    </>
  );
}

function Creators() {
  return (
    <section>
      <h2 className={styles.heading}>{t('Create')}</h2>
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
      <h2 className={styles.heading}>{t('Handy shortcuts')}</h2>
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
