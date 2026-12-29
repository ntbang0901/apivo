import { File, FolderOpen } from 'lucide-react';
import type { ReactNode } from 'react';
import type { OtherApp } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { FindHere } from './FindHere';
import { pickFiles, pickFolder } from './InputStep';
import styles from './MigratePage.module.css';
import { Problem } from './Problem';
import { Reading } from './Reading';
import { useImport } from './state';

interface App {
  name: string;
  /** How to get the data out of that app. */
  steps: () => ReactNode[];
  /** That app saves straight into folders. `both` means files or folders. */
  folder?: 'only' | 'both';
  /** The format name, when the app name does not contain it. */
  format?: string;
  /** The app keeps data somewhere the engine knows. */
  here?: OtherApp;
}

const APPS: App[] = [
  {
    name: 'Postman',
    steps: () => [
      t(
        'Everything: go to Settings, Account settings, Account, press Export Data, then Request Data Export. Postman emails a link to a ZIP file. The link works for 2 days.',
      ),
      t(
        'One collection: open its three-dot menu, choose More, Export collection. Environments also have Export in their three-dot menu.',
      ),
      t('On a team account only admins can export all data.'),
    ],
  },
  {
    name: 'Insomnia',
    steps: () => [
      t('Open Preferences, Data, press Export all data and choose the Insomnia v5 format.'),
      t('For a single collection, use Export in its menu.'),
    ],
    here: 'insomnia',
  },
  {
    name: 'Hoppscotch',
    steps: () => [
      t('In the Collections panel, press Import / Export and choose Export as JSON.'),
      t('Environments are exported separately, with Import / Export in the Environments panel.'),
    ],
  },
  {
    name: 'Thunder Client',
    steps: () => [
      t(
        'Open the menu of each collection and choose Export. The file name starts with thunder-collection.',
      ),
      t('Do the same for each environment in the Env section.'),
      t('For collections saved in a project, drag its thunder-tests folder onto this window.'),
    ],
    here: 'thunderClient',
  },
  {
    name: 'Bruno',
    steps: () => [
      t('Bruno already keeps each collection in a folder. Choose that folder, no export needed.'),
      t('Values of secret variables are not in the folder, so enter them again later.'),
    ],
    folder: 'only',
    here: 'bruno',
  },
  {
    name: 'JetBrains HTTP Client, REST Client',
    format: '.http',
    steps: () => [
      t(
        'Choose the project folder with your .http or .rest files, including http-client.env.json. No export needed.',
      ),
    ],
    folder: 'only',
  },
  {
    name: 'SoapUI',
    steps: () => [
      t('SoapUI and ReadyAPI save each project as one .xml file. Choose that file.'),
      t('For a project saved as a folder (composite), choose the whole folder.'),
    ],
    folder: 'both',
  },
  {
    name: 'JMeter',
    steps: () => [
      t('Choose the .jmx file of the test plan.'),
      t('Keep the files read by CSV Data Set next to the .jmx file so the app brings them in.'),
    ],
  },
];

/** Guides for bringing data over from another app. Only lists apps whose files s1post can read. */
export function MigratePage() {
  const { formats, reading, problem } = useImport();
  const apps = APPS.filter((app) =>
    formats.some((format) => format.name.includes(app.format ?? app.name)),
  );
  if (!apps.length) return <EmptyState title={t('Could not load the list of apps')} />;
  return (
    <>
      <p className={styles.about}>
        {t(
          'Export your data to a file in the old app, then choose that file. You get a preview first, nothing is written yet.',
        )}
      </p>
      {reading && <Reading />}
      {problem && <Problem problem={problem} />}
      {apps.map(({ name, steps, folder, here }) => (
        <section key={name} aria-label={name} className={styles.app}>
          <h3 className={styles.name}>{name}</h3>
          <ul className={styles.steps}>
            {steps().map((step, index) => (
              <li key={index}>{step}</li>
            ))}
          </ul>
          <div className={styles.buttons}>
            {folder !== 'only' && (
              <Button
                size="sm"
                icon={File}
                aria-label={t('Choose the {name} files', { name })}
                onClick={() => void pickFiles()}
              >
                {t('Choose files')}
              </Button>
            )}
            {folder && (
              <Button
                size="sm"
                icon={FolderOpen}
                aria-label={t('Choose the {name} folder', { name })}
                onClick={() => void pickFolder()}
              >
                {t('Choose a folder')}
              </Button>
            )}
          </div>
          {here && <FindHere app={here} name={name} />}
        </section>
      ))}
    </>
  );
}
