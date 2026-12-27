import { call } from '@/engine/client';
import { addGate } from '@/state/gates';
import { recall, remember } from '@/state/memory';

/** Cổng của server cho request đầu tiên, nhớ qua các lần mở app. */
const PORT = 'introSample';

const portOfLastTime = () => recall<number | null>(PORT, null, 'app');

/** Địa chỉ của server nhỏ trên máy, ở cổng cũ nếu cổng đó còn trống. */
export async function openSample(): Promise<string> {
  const port = portOfLastTime();
  const { url } = await call('intro.sample', port ? { port } : {});
  remember(PORT, Number(new URL(url).port), 'app');
  return url;
}

// Request đầu tiên còn nằm trong bản nháp và lịch sử sau khi app tắt, mà server thì tắt cùng app. Gửi lại
// thì dựng nó trước, không thì người mới chỉ thấy "không nối được".
addGate('introSample', async (departure) => {
  const port = portOfLastTime();
  if (!port || !('send' in departure) || !('url' in departure.send.doc)) return null;
  // Người dùng hay xóa bớt đường dẫn, nên sau cổng có thể không còn gì.
  const [, asked] = /^http:\/\/127\.0\.0\.1:(\d+)(?:[/?#]|$)/.exec(departure.send.doc.url) ?? [];
  if (Number(asked) === port) await openSample();
  return null;
});
