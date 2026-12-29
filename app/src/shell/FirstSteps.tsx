import { ArrowUpFromLine, GraduationCap, Library, type LucideIcon } from 'lucide-react';
import { Lockup } from '@/brand/Lockup';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { contributions } from './registry';
import styles from './StartPage.module.css';
import { startCreating } from './workspaces';

interface Step {
  id: string;
  icon: LucideIcon;
  title: string;
  about: string;
  run: () => unknown;
}

/** An empty workspace has just three things to start with. */
export function FirstSteps() {
  return (
    <section className={styles.first} aria-label={t('Start')}>
      <Lockup size={52} />
      <h2 className={styles.welcome}>{t('Where to start?')}</h2>
      <div className={styles.steps}>
        {firstSteps().map(({ id, icon: Icon, title, about, run }) => (
          <button key={id} type="button" className={styles.step} onClick={() => void run()}>
            <Icon size={22} strokeWidth={1.6} aria-hidden />
            <span className={styles.stepTitle}>{title}</span>
            <span className={styles.stepAbout}>{about}</span>
          </button>
        ))}
      </div>
      <OtherItems />
    </section>
  );
}

/** The kinds of item a tree holds that the three actions above do not cover. */
function OtherItems() {
  const kinds = new Set<string>(contributions('itemKinds').map(({ kind }) => kind));
  const others = contributions('creators').filter(({ id }) => id !== 'request' && kinds.has(id));
  if (!others.length) return null;
  return (
    <fieldset className={styles.others} aria-labelledby="start-others">
      {/* A `legend` cannot sit in one row with the buttons. */}
      <span id="start-others">{t('Or start with')}</span>
      {others.map(({ id, title, icon, run }) => (
        <Button key={id} icon={icon} onClick={() => void run()}>
          {title()}
        </Button>
      ))}
    </fieldset>
  );
}

function firstSteps(): Step[] {
  const creators = contributions('creators');
  const run = (id: string) => () => creators.find((creator) => creator.id === id)?.run();
  const importer = creators.find(({ id }) => id === 'import');
  return [
    {
      id: 'request',
      icon: ArrowUpFromLine,
      title: t('Send a request'),
      about: t('Paste a URL and send it. You can save it later.'),
      run: run('request'),
    },
    {
      id: 'collection',
      icon: Library,
      title: t('Group your requests'),
      about: t('A collection holds the requests of one API, sharing an address and authorization.'),
      run: run('collection'),
    },
    importer
      ? {
          id: 'import',
          icon: importer.icon,
          title: t('Bring in what you have'),
          about: t(
            'Reads files from Postman, Insomnia, SoapUI, OpenAPI and WSDL, and curl commands.',
          ),
          run: importer.run,
        }
      : {
          id: 'playground',
          icon: GraduationCap,
          title: t('Learn from examples'),
          about: t('Creates a workspace with seven short lessons, ready to send.'),
          run: () => startCreating('playground'),
        },
  ];
}
