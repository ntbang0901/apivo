import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { allowHost, barredWords } from '../parts/allowHost';

/** Request do script gửi bị giữ lại vì két. Chính request này bị giữ thì khung lỗi đã nói rồi. */
export function BarredNotice({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const own = report?.error?.barred;
  const others = report?.barred.filter(({ name, host }) => name !== own?.name || host !== own.host);
  return others?.map((barred) => {
    const { name, host } = barred;
    const allow = async () => {
      if (await allowHost(barred)) {
        toast(t('“{name}” can now be sent to {host}', { name, host }), {
          kind: 'ok',
          description: t('Send the request again to rerun the script.'),
        });
      }
    };
    return (
      <Banner
        key={`${host} ${name}`}
        kind="warn"
        actions={
          <Button size="sm" onClick={() => void allow()}>
            {t('Allow {host}', { host })}
          </Button>
        }
      >
        {barredWords(barred)}
      </Banner>
    );
  });
}
