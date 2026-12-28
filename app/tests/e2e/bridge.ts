import { spawn } from 'node:child_process';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import type { Api, Language } from '../../src/engine/api';

const root = join(import.meta.dirname, '../..');
const program = process.env.S1POST_BRIDGE_BIN ?? join(root, '../target/debug/s1post-bridge');

/** Dòng lệnh build cùng lượt với phần ruột. */
export const commandLine = join(dirname(program), 's1post');

/** Phần ruột thật, chạy với thư mục dữ liệu riêng của từng test. */
export interface Bridge {
  /** Địa chỉ mở app, đã kèm mã vào cửa. */
  url: string;
  folder: string;
  call<M extends keyof Api>(
    method: M,
    params?: Api[M]['params'],
    workspace?: string,
  ): Promise<Api[M]['result']>;
  stop(): Promise<void>;
  /** Giết ngang, như máy tắt hay app sập: không kịp ghi nốt gì. */
  kill(): Promise<void>;
}

/**
 * Có `kept` thì dùng thư mục đó và để nó lại sau khi tắt. `firstRun` để nguyên máy mới tinh, còn mặc định
 * thì phần giới thiệu được coi như đã xem, để không chắn các test khác.
 */
export async function startBridge(
  kept?: string,
  {
    firstRun = false,
    language = 'en',
    flags = [],
  }: { firstRun?: boolean; language?: Language | ''; flags?: string[] } = {},
): Promise<Bridge> {
  const folder = kept ?? (await mkdtemp(join(tmpdir(), 's1post-e2e-')));
  const child = spawn(
    program,
    [
      '--data',
      join(folder, 'data'),
      '--port',
      '0',
      '--dist',
      join(root, 'dist'),
      '--shell',
      '/bin/sh',
      '--bin',
      join(folder, 'nha/.local/bin'),
      '--stop-with-stdin',
      ...flags,
    ],
    {
      stdio: ['pipe', 'pipe', 'inherit'],
      // Test không bao giờ được đụng tới thư mục nhà hay thùng rác thật của máy.
      env: {
        ...process.env,
        HOME: join(folder, 'nha'),
        // Linux và Windows chỉ chỗ app cất cấu hình bằng biến riêng.
        XDG_CONFIG_HOME: join(folder, 'nha/.config'),
        APPDATA: join(folder, 'nha/AppData/Roaming'),
        S1POST_TRASH: join(folder, 'thung-rac'),
        // Chạy nền không được cài vào `launchctl`, `systemctl` hay `crontab` thật.
        S1POST_BACKGROUND: join(folder, 'nen'),
      },
    },
  );
  // Nghe từ đầu: bị ngắt giữa chừng thì phần ruột nhận Ctrl C và tắt trước khi `stop` được gọi.
  const ended = new Promise((done) => child.once('exit', done));
  const url = await new Promise<string>((done, fail) => {
    child.once('error', fail);
    ended.then(() => fail(new Error('phần ruột tắt trước khi kịp mở cổng')));
    createInterface(child.stdout).once('line', done);
  });
  const { origin, hash } = new URL(url);
  const token = new URLSearchParams(hash.slice(1)).get('token');
  const bridge: Bridge = {
    url,
    folder,
    async call(method, params, workspace) {
      const reply = await fetch(`${origin}/rpc`, {
        method: 'POST',
        headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' },
        body: JSON.stringify({ workspace: workspace ?? null, method, params: params ?? {} }),
      });
      const answer = await reply.json();
      if (answer.error) throw new Error(`${method}: ${answer.error.message}`);
      return answer.ok;
    },
    async kill() {
      child.kill('SIGKILL');
      await ended;
    },
    async stop() {
      child.stdin.end();
      await ended;
      if (!kept) await rm(folder, { recursive: true, force: true });
    },
  };
  // App mặc định tiếng Anh, còn các test tìm phần tử theo chữ tiếng Việt.
  await bridge.call('settings.change', {
    change: {
      ...(language && { language }),
      ...(!firstRun && { intro: { step: 0, done: true, tourDue: false } }),
    },
  });
  return bridge;
}
