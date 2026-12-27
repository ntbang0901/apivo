import { useEffect, useRef, useState } from 'react';
import type { KeystoreEntry, KeystoreView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { readVault, useVault } from '@/state/vault';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { domainsIn } from '../rows';
import { withStore } from './actions';
import { type NewLink, named, type Reading, readPicked } from './bulk';
import { type Level, StoreBrowser } from './StoreBrowser';
import styles from './stores.module.css';

/** Bằng `MOST` trong phần ruột. */
const MOST = 500;

/** Chọn nhiều secret trong kho rồi tạo mục cho chúng một lượt. */
export async function addMany(store: KeystoreView): Promise<void> {
  if (!useVault.getState().items) await readVault();
  await openDialog((close) => <Bulk store={store} close={close} />);
}

function Bulk({ store, close }: { store: KeystoreView; close: () => void }) {
  const [path, setPath] = useState<Level[]>([]);
  const [picked, setPicked] = useState<ReadonlyMap<string, string>>(new Map());
  const [reading, setReading] = useState<Reading | null>(null);
  const [done, setDone] = useState(0);
  const isGone = useRef(false);
  useEffect(() => {
    isGone.current = false;
    return () => {
      isGone.current = true;
    };
  }, []);
  const [prefix, setPrefix] = useState('');
  const [typed, setTyped] = useState<Record<string, string>>({});
  const [domains, setDomains] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const items = useVault((vault) => vault.items) ?? [];

  const pick = (entries: KeystoreEntry[], on: boolean) => {
    const next = new Map(picked);
    // Trường của 1Password thì tên trường một mình không nói được gì, nên kèm tên mục.
    const item = store.config.kind === 'onePassword' ? `${path.at(-1)?.name}.` : '';
    for (const { place, name } of entries) {
      if (on) next.set(place, `${item}${name}`);
      else next.delete(place);
    }
    setPicked(next);
    setProblem(null);
  };

  const links = reading?.links;
  const shown = links ? named(links, prefix, items) : [];
  const fresh = shown.filter((link) => link.linked === null);
  const nameOf = (link: NewLink) => typed[link.place] ?? link.name;

  const work = async (run: () => Promise<void>) => {
    setBusy(true);
    setProblem(null);
    try {
      await run();
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };
  // Giá trị bỏ ở phần ruột, chỉ tên các trường tới đây. Hộp đã đóng thì thôi đọc.
  const readFields = async (at: string) => {
    if (isGone.current) return undefined;
    return (await withStore(() => call('keystore.browse', { id: store.id, at })))?.entries;
  };
  const next = () =>
    work(async () => {
      setDone(0);
      const found =
        store.config.kind === 'hashiCorp'
          ? await readPicked(picked, readFields, setDone)
          : {
              links: [...picked].map(([place, name]) => ({ place, name, linked: null })),
              failed: [],
            };
      if (found && found.links.length > MOST) {
        setProblem(t('Mỗi lượt thêm nhiều nhất {count} mục. Hãy chọn ít hơn.', { count: MOST }));
      } else if (found) {
        setReading(found);
      }
    });
  const save = () =>
    work(async () => {
      const done = await withStore(async () => {
        await call('vault.linkMany', {
          store: store.id,
          domains: domainsIn(domains),
          items: fresh.map((link) => ({ name: nameOf(link), place: link.place })),
        });
        return true;
      });
      if (!done) return;
      close();
      toast(t('Đã thêm {count} mục vào két', { count: fresh.length }), { kind: 'ok' });
    });

  return (
    <Dialog
      title={t('Thêm mục từ “{name}”', { name: store.name })}
      description={
        links
          ? t('Sửa tên nếu cần. Giá trị không được chép về, mỗi lần gửi lấy từ kho.')
          : t('Đánh dấu những thứ cần dùng. Đi qua thư mục khác vẫn giữ dấu đã chọn.')
      }
      submitLabel={
        links ? t('Thêm {count} mục', { count: fresh.length }) : t('Tiếp: xem tên sẽ tạo')
      }
      submitDisabled={links ? fresh.length === 0 : picked.size === 0 || picked.size > MOST}
      busy={busy}
      steady
      size="md"
      onClose={close}
      onSubmit={() => void (links ? save() : next())}
      extra={
        links ? (
          <Button variant="ghost" onClick={() => setReading(null)}>
            {t('Chọn lại')}
          </Button>
        ) : (
          <span className={styles.about} role="status">
            {busy
              ? t('Đã đọc {done} trên {count}', { done, count: picked.size })
              : picked.size > MOST
                ? t('Đang chọn {count}, mỗi lượt nhiều nhất {most}', {
                    count: picked.size,
                    most: MOST,
                  })
                : t('Đang chọn {count}', { count: picked.size })}
          </span>
        )
      }
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {links ? (
        <>
          {reading.failed[0] && (
            <Banner kind="warn">
              {t('Không đọc được nên bỏ qua: {names}.', {
                names: reading.failed.map(({ name }) => name).join(', '),
              })}{' '}
              {reading.failed[0].reason}
            </Banner>
          )}
          <TextField
            label={t('Tiền tố của tên')}
            value={prefix}
            onChange={setPrefix}
            placeholder={t('ví dụ prod-')}
            autoFocus
          />
          <ul className={styles.preview} aria-label={t('Các mục sẽ thêm')}>
            {shown.map((link) => (
              <li key={link.place}>
                {link.linked === null ? (
                  <input
                    className={styles.input}
                    aria-label={t('Tên cho {place}', { place: link.place })}
                    value={nameOf(link)}
                    onChange={(event) => setTyped({ ...typed, [link.place]: event.target.value })}
                  />
                ) : (
                  <span className={styles.taken}>{t('Đã có: {name}', { name: link.linked })}</span>
                )}
                <span className={styles.place} title={link.place}>
                  {link.place}
                </span>
              </li>
            ))}
          </ul>
          <TextField
            label={t('Chỉ gửi tới')}
            value={domains}
            onChange={setDomains}
            mono
            placeholder="api.example.com, *.example.com"
            hint={t('Chung cho mọi mục thêm lần này. Nên điền để giá trị chỉ tới được máy cần.')}
          />
        </>
      ) : (
        <StoreBrowser store={store} path={path} onPath={setPath} picked={picked} onPick={pick} />
      )}
    </Dialog>
  );
}
