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

/** Workspace còn trống thì chỉ có ba việc để bắt đầu. */
export function FirstSteps() {
  return (
    <section className={styles.first} aria-label={t('Bắt đầu')}>
      <Lockup size={52} />
      <h2 className={styles.welcome}>{t('Bắt đầu từ đâu?')}</h2>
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
      <span id="start-others">{t('Hoặc bắt đầu với')}</span>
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
      title: t('Gửi một request'),
      about: t('Dán địa chỉ rồi gửi. Lưu lại sau cũng được.'),
      run: run('request'),
    },
    {
      id: 'collection',
      icon: Library,
      title: t('Gom request theo nhóm'),
      about: t('Collection giữ các request của một API, dùng chung địa chỉ và cách xác thực.'),
      run: run('collection'),
    },
    importer
      ? {
          id: 'import',
          icon: importer.icon,
          title: t('Đưa dữ liệu cũ vào'),
          about: t('Đọc file từ Postman, Insomnia, SoapUI, OpenAPI, WSDL và lệnh curl.'),
          run: importer.run,
        }
      : {
          id: 'playground',
          icon: GraduationCap,
          title: t('Học qua ví dụ'),
          about: t('Tạo một workspace có sẵn bảy bài ngắn, gửi được ngay.'),
          run: () => startCreating('playground'),
        },
  ];
}
