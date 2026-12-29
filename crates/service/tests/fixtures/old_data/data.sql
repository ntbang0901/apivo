PRAGMA foreign_keys=OFF;
BEGIN TRANSACTION;
CREATE TABLE workspace (
    id TEXT PRIMARY KEY,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    opened_at INTEGER NOT NULL
, manifest TEXT NOT NULL DEFAULT '', starred INTEGER NOT NULL DEFAULT 0, archived_at INTEGER, listed INTEGER NOT NULL DEFAULT 1, look TEXT) STRICT;
INSERT INTO workspace VALUES('79008196-e00f-47c9-836f-85e4b6804793','@DATA@/scratch/c9286d4d-1501-4985-a70d-fcfcac74a292','Scratch space',1798540581649,'79008196-e00f-47c9-836f-85e4b6804793',0,NULL,1,NULL);
INSERT INTO workspace VALUES('725045c0-c1ca-4370-881a-68d64f410eec','@REPO@','Cửa hàng 🚀',1798540581661,'725045c0-c1ca-4370-881a-68d64f410eec',0,NULL,1,NULL);
CREATE TABLE state (
    workspace TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (workspace, key)
) STRICT, WITHOUT ROWID;
INSERT INTO state VALUES('','scanSalt','"3aa5ca83232c7543b3bbe38ac2c95100"');
INSERT INTO state VALUES('','settings','{"theme":"system","fixedTheme":"","dayTheme":"ember-light","nightTheme":"ember-dark","language":"en","zoom":100,"requestLayout":"rows","variableColumns":"one","tabIcons":true,"wrapTabs":false,"previewTabs":true,"confirmClose":true,"autoSave":false,"editor":{"fontFamily":"","fontSize":12,"indent":4,"useTabs":false,"wordWrap":true,"lineNumbers":true,"closeBrackets":true,"closeQuotes":true,"variableSuggestions":true,"vim":false},"send":{"httpVersion":"1.1","verifyTls":true,"followRedirects":true,"maxRedirects":10,"keepMethod":false,"keepAuthorization":false,"sendReferer":true,"urlRules":"new","encodeUrl":true,"useCookies":true,"alwaysSendBody":false,"lenientParsing":false,"serverCipherOrder":false,"timeoutMs":0,"disabledTls":[],"ciphers":[],"hiddenHeaders":[]},"scriptTimeoutMs":0,"maxResponseMb":200,"sendNoCache":true,"response":{"jsonFirst":false,"keepLinkHeaders":false},"requestIdHeader":"","files":{"allowOutside":false},"proxy":{"mode":"system","kind":"http","host":"","port":8080,"username":"","bypass":[],"tunnel":false},"certificates":[],"caFiles":[],"tlsKeyLog":"","grpcReflection":true,"history":{"enabled":true,"saveResponses":true,"maxResponseMb":5,"keep":1000},"runs":{"keep":50},"monitors":{"keepRuns":50,"keepBad":200,"keepDays":90},"datasets":{"cacheGb":10},"changes":{"keep":100,"days":90},"mocks":{"keep":20},"vault":{"lockAfterMin":15,"lockOnSleep":true,"scripts":"ask","storeCacheMin":60},"trashDays":30,"shortcuts":{},"shortcutsOn":true,"syncListen":"auto","checkUpdates":true,"intro":{"step":0,"done":true,"tourDue":false}}');
INSERT INTO state VALUES('725045c0-c1ca-4370-881a-68d64f410eec','openedTabs','["bbdeedcc-a4c6-4f79-9301-941d7eb7f28f"]');
CREATE TABLE local_value (
    workspace TEXT NOT NULL,
    scope TEXT NOT NULL,
    name TEXT NOT NULL,
    value TEXT, sealed BLOB,
    PRIMARY KEY (workspace, scope, name)
) STRICT, WITHOUT ROWID;
CREATE TABLE secret (
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    sealed BLOB NOT NULL,
    info TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (owner, name)
) STRICT, WITHOUT ROWID;
INSERT INTO secret VALUES('settings','proxyPassword',x'5efe1c2e54d88fdb98d613c2f261da9ef0ec4c43b9a780b4cd7f417420561df73a3688a8bc855494','{"note":"","domains":[]}',1798540581640);
INSERT INTO secret VALUES('values/725045c0-c1ca-4370-881a-68d64f410eec/beaeabb8-e873-4b3f-97a7-0d249ce0955e','apiToken',x'0308a703516c5990fd75e11d44126671c20d311af8e07783d11631dff0de3a5a2d19247660742f9704c789','{"note":"","domains":[]}',1798540581665);
CREATE TABLE cookie_jar (
    workspace TEXT PRIMARY KEY,
    cookies TEXT NOT NULL
) STRICT, WITHOUT ROWID;
INSERT INTO cookie_jar VALUES('725045c0-c1ca-4370-881a-68d64f410eec','{"version":"tough-cookie@4.1.3","storeType":"MemoryCookieStore","rejectPublicSuffixes":true,"enableLooseMode":true,"allowSpecialUseDomain":true,"prefixSecurity":"silent","cookies":[]}');
CREATE TABLE history (
    id INTEGER PRIMARY KEY,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- ID of the saved request, empty for a send from an unsaved tab.
    item TEXT,
    name TEXT NOT NULL,
    method TEXT NOT NULL,
    url TEXT NOT NULL,
    status INTEGER,
    elapsed REAL,
    size INTEGER,
    error TEXT,
    source TEXT NOT NULL,
    kept INTEGER NOT NULL DEFAULT 0,
    request TEXT NOT NULL,
    report TEXT NOT NULL
, folded TEXT NOT NULL DEFAULT '', parent TEXT, sealed BLOB, removed_at INTEGER) STRICT;
INSERT INTO history VALUES(1,'725045c0-c1ca-4370-881a-68d64f410eec',1798540581676,'bbdeedcc-a4c6-4f79-9301-941d7eb7f28f','List orders 📦','GET','http://127.0.0.1:65302/orders',200,2.671333,200,NULL,'send',0,'{"name":"List orders 📦","link":null,"description":"","tags":[],"method":"GET","url":"http://127.0.0.1:65302/orders","params":[],"pathParams":[],"headers":[],"auth":null,"body":{"type":"none","text":"","form":[],"parts":[],"file":"","query":"","variables":"","operationName":""},"savedBodies":[],"scripts":{"beforeRequest":"","afterResponse":""},"checks":[],"settings":{"httpVersion":null,"verifyTls":null,"followRedirects":null,"maxRedirects":null,"keepMethod":null,"keepAuthorization":null,"sendReferer":null,"urlRules":null,"encodeUrl":null,"useCookies":null,"alwaysSendBody":null,"lenientParsing":null,"serverCipherOrder":null,"timeoutMs":null,"disabledTls":[],"ciphers":[],"hiddenHeaders":[]},"examples":[],"kind":"request"}','{"id":"7f63427b-f298-4ec9-804e-5a779c147420","history":null,"at":1798540581676,"state":"answered","error":null,"response":{"status":200,"reason":"OK","version":"HTTP/1.1","headers":[{"name":"content-type","value":"application/json","secret":false},{"name":"Date","value":"Tue, 29 Dec 2026 10:36:21 GMT","secret":false},{"name":"Connection","value":"keep-alive","secret":false},{"name":"Keep-Alive","value":"timeout=5","secret":false},{"name":"Transfer-Encoding","value":"chunked","secret":false}],"trailers":[],"mime":"application/json","language":"json","size":37,"headerBytes":163,"bodyBytes":37,"decodeError":null,"cut":null},"hops":[{"method":"GET","url":"http://127.0.0.1:65302/orders","maskedUrl":null,"version":"HTTP/1.1","headers":[{"name":"User-Agent","value":"s1post/0.2.3","secret":false},{"name":"Accept","value":"*/*","secret":false},{"name":"Cache-Control","value":"no-cache","secret":false},{"name":"Host","value":"127.0.0.1:65302","secret":false},{"name":"Accept-Encoding","value":"gzip, deflate, br","secret":false},{"name":"Connection","value":"keep-alive","secret":false}],"headerBytes":171,"bodyBytes":0,"body":{"text":"","masked":null,"bytes":0,"truncated":false},"response":{"status":200,"reason":"OK","version":"HTTP/1.1","headers":[{"name":"content-type","value":"application/json","secret":false},{"name":"Date","value":"Tue, 29 Dec 2026 10:36:21 GMT","secret":false},{"name":"Connection","value":"keep-alive","secret":false},{"name":"Keep-Alive","value":"timeout=5","secret":false},{"name":"Transfer-Encoding","value":"chunked","secret":false}],"headerBytes":163,"bodyBytes":37,"body":{"text":null,"masked":null,"bytes":37,"truncated":false}},"timings":{"startedAt":1798540581678,"dns":null,"tcp":0.183792,"tls":null,"send":0.023125,"wait":2.118333,"download":0.24945799999999999,"total":2.671333},"connection":{"local":"127.0.0.1:65317","remote":"127.0.0.1:65302","reused":false,"proxy":null,"tls":null,"mock":null},"refusedCookies":[]}],"tests":[],"scriptErrors":[],"warnings":[],"missingVariables":[],"visualizer":null,"barred":[],"lockedScript":false,"stale":[],"elapsed":2.671333,"environment":"beaeabb8-e873-4b3f-97a7-0d249ce0955e"}',unistr('list orders 📦\u000ahttp://127.0.0.1:65302/orders'),'47da4cc5-08ed-4d6c-8cf3-609c2df2ebce',NULL,NULL);
CREATE TABLE history_body (
    history INTEGER PRIMARY KEY REFERENCES history (id) ON DELETE CASCADE,
    body BLOB NOT NULL
) STRICT;
INSERT INTO history_body VALUES(1,x'7b226f6b223a747275652c226e616d65223a22c490c6a16e2068c3a06e6720f09f93a6227d');
CREATE TABLE trash (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    removed_at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    -- Where to put it back, as JSON.
    origin TEXT NOT NULL
) STRICT;
INSERT INTO trash VALUES('9be6bbf9-9799-48d0-9906-fbf95b616741','79008196-e00f-47c9-836f-85e4b6804793',1798540581659,'collection','Đã xóa 🗑','{"item":"ca5499b3-03a6-40ed-bf60-0ca9a288ca48","kind":"collection","parent":null,"index":1,"path":"@DATA@/trash/79008196-e00f-47c9-836f-85e4b6804793/059d013f-f3ba-4ee3-ae1b-8d20c86548d6/da-xoa-wastebasket","method":null,"trail":[],"inside":0,"workspaceName":"Scratch space","workspacePath":"@DATA@/scratch/c9286d4d-1501-4985-a70d-fcfcac74a292","reason":null}');
CREATE TABLE draft (
    workspace TEXT NOT NULL,
    id TEXT NOT NULL,
    draft TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (workspace, id)
) STRICT, WITHOUT ROWID;
CREATE TABLE env_file (
    workspace TEXT NOT NULL,
    environment TEXT NOT NULL,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    PRIMARY KEY (workspace, environment)
) STRICT, WITHOUT ROWID;
CREATE TABLE token (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    -- Fingerprint of how it was obtained. Tokens sharing one are several accounts; one is in use.
    config TEXT NOT NULL,
    active INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    info TEXT NOT NULL
) STRICT;
CREATE TABLE vault_key (
    kind TEXT PRIMARY KEY,
    sealed BLOB NOT NULL,
    lock TEXT
) STRICT, WITHOUT ROWID;
INSERT INTO vault_key VALUES('app',x'dbcb53277c515476a162593dc4ea225d87f8ed148b9248a44c82406a6a508e93b329b032f3951bed11dd48aa3b8d53eb168d51f252725a1163ed656c444089c4f1ed1928e5417608',NULL);
CREATE TABLE vault_item (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    sealed BLOB,
    note TEXT NOT NULL,
    domains TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    used_at INTEGER,
    updated_at INTEGER NOT NULL,
    removed_at INTEGER
, store TEXT, place TEXT) STRICT, WITHOUT ROWID;
INSERT INTO vault_item VALUES('6ea7cc7539c7bfa31226169d','kho-chung',x'f5376d70dbf2c81330390e94b286995595d344a2ba863b4643205edf8ff774d2cb3469a7002033a7','Ghi chú','[]',1,NULL,1798540581671,NULL,NULL,NULL);
CREATE TABLE vault_grant (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, owner)
) STRICT, WITHOUT ROWID;
CREATE TABLE vault_grant_script (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    script TEXT NOT NULL,
    PRIMARY KEY (workspace, owner, script)
) STRICT, WITHOUT ROWID;
CREATE TABLE run (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    name TEXT NOT NULL,
    -- IDs of what was run, as JSON.
    targets TEXT NOT NULL,
    environment TEXT,
    environment_name TEXT NOT NULL,
    -- 'app', or the producer of an imported results file.
    source TEXT NOT NULL,
    state TEXT NOT NULL,
    elapsed REAL NOT NULL DEFAULT 0,
    config TEXT NOT NULL,
    -- Requests in the run, as JSON.
    items TEXT NOT NULL,
    counts TEXT NOT NULL,
    -- Empty while the run is unfinished or was interrupted.
    summary TEXT,
    removed_at INTEGER
, monitor TEXT, "trigger" TEXT, slot INTEGER) STRICT;
CREATE TABLE run_item (
    run INTEGER NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    row TEXT NOT NULL,
    PRIMARY KEY (run, seq)
) STRICT, WITHOUT ROWID;
CREATE TABLE run_detail (
    run INTEGER NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    detail BLOB NOT NULL,
    body BLOB,
    PRIMARY KEY (run, seq)
) STRICT;
CREATE TABLE change (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    parent TEXT,
    action TEXT NOT NULL,
    -- First and last save of a merged series.
    started_at INTEGER NOT NULL,
    at INTEGER NOT NULL,
    hash BLOB NOT NULL,
    -- The file's text, zlib compressed.
    body BLOB NOT NULL
);
INSERT INTO change VALUES(1,'79008196-e00f-47c9-836f-85e4b6804793','2c59c031-595f-4c35-9339-6b71d3a73220','collection','Nháp',NULL,'created',1798540581653,1798540581653,x'f107456ed512e2824ba891f8024691e7df9021b0fbdb93775e10812755290447',x'789c05c1c10d80200c00c07fa760019242ad048670076d3112110c7121677131efced23419e9b566794a6f5034192f1c05c9598ebcdb49886d248a76de82535a03798fd0d62b27b31cdf7b431f9a47320e11e107fa5517bc');
INSERT INTO change VALUES(2,'79008196-e00f-47c9-836f-85e4b6804793','ca5499b3-03a6-40ed-bf60-0ca9a288ca48','collection','Đã xóa 🗑',NULL,'created',1798540581656,1798540581656,x'59440ef2f4bfa3a9d8fb6b47480c03ba40b00e3ff64aede20f3570a1e6b39234',x'789ccbcecc4bb15248cecfc9494d2ec9cccfe3ca0471134d4d2c2d938c750d8c13cd744d0c52537493d2cc0c740d92132d138d2c2c92134d2cb8f2127353ad148e4c38bc58a1e2f0e644850ff3a74fe4ca2f4a492db25230323030e002004ea51e4c');
INSERT INTO change VALUES(3,'79008196-e00f-47c9-836f-85e4b6804793','ca5499b3-03a6-40ed-bf60-0ca9a288ca48','collection','Đã xóa 🗑',NULL,'removed',1798540581658,1798540581658,x'59440ef2f4bfa3a9d8fb6b47480c03ba40b00e3ff64aede20f3570a1e6b39234',x'789ccbcecc4bb15248cecfc9494d2ec9cccfe3ca0471134d4d2c2d938c750d8c13cd744d0c52537493d2cc0c740d92132d138d2c2c92134d2cb8f2127353ad148e4c38bc58a1e2f0e644850ff3a74fe4ca2f4a492db25230323030e002004ea51e4c');
INSERT INTO change VALUES(4,'725045c0-c1ca-4370-881a-68d64f410eec','beaeabb8-e873-4b3f-97a7-0d249ce0955e','environment','Production',NULL,'created',1798540581664,1798540581664,x'af06fd9604dec4427e28b70aafcd61027d4dd0353c9c2acb296c5e18b8162d92',x'789c3dcacb0d83301005c0bbabd8060ccb2fc05691431a58e317c5026c640cf5e71029739e35442f8478879ce28e584cf0420e0a756eb298c6cef6ae7bdb79d4d1b26ffb7901cfc300137587d033277f2d25a46852f6c8420d339b5b7350b7e11463e9379d9e3044b76e17843ea51c52d74d3b565c71d5c863e8b8fd673dc22bad8886e8c49251844abe60be0d6d35d6');
INSERT INTO change VALUES(5,'725045c0-c1ca-4370-881a-68d64f410eec','47da4cc5-08ed-4d6c-8cf3-609c2df2ebce','collection','Orders',NULL,'created',1798540581667,1798540581667,x'147c91b2df5bbd950f49d41ec785bed9a5aacd928b753813217099586f6ae78c',x'789c25cac10dc2300c00c0bfa7f002914c09a578089821b55d8808094aa07330024bf0e10b8bb00942bcee73c79895514a4a269758324465f46b0d5e64e56830755e7b71834c4bd7d3463a9d3a1bc520879331eeaa5a6d507e302e8808e650631893350687ffd50ee50c88734857637cdf5e77dc7e9e8fbc872f42f12a99');
INSERT INTO change VALUES(6,'725045c0-c1ca-4370-881a-68d64f410eec','bbdeedcc-a4c6-4f79-9301-941d7eb7f28f','request','List orders 📦','47da4cc5-08ed-4d6c-8cf3-609c2df2ebce','created',1798540581669,1798540581669,x'feaeaa75e6f1279225cc3dbd567362c6041f4b9fbb373e5c086214f5dd6a82ff',x'789c2d8c3d0ac2401046fb39c560bfb8d160cc741662a1602362279bdd49b2981fcdee8a229ec203d8793e8f2046bbf7e07bdfc13686b0e35360e7c11ac22c33cc466ba1623d11719ea4221dcb48a4716412ce927c34cda1513513aeacf3d876863b87efe7e3053d1346524aa8d997ad215ccc3710ba8a7070bb65caf1fd3efc250328597d8140e0ef702766472b967c05c4b3aa0213ae9b426c5553ecd3e802ba647de8f73d113aaf7c7080681d219f82aabef24f4752c207f9a247b5');
CREATE TABLE mock_run (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    -- 'mock', or another kind of fake server.
    kind TEXT NOT NULL,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    -- 'app', 'cli', or 'run' when the mock lives only for one collection run.
    source TEXT NOT NULL,
    at INTEGER NOT NULL,
    ended_at INTEGER,
    state TEXT NOT NULL,
    port INTEGER NOT NULL,
    counts TEXT NOT NULL,
    removed_at INTEGER
, kept_state BLOB) STRICT;
CREATE TABLE mock_call (
    run INTEGER NOT NULL REFERENCES mock_run (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    -- Member of a multi-service simulation.
    member TEXT,
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    status INTEGER NOT NULL,
    row TEXT NOT NULL,
    -- The heavy part, compressed.
    detail BLOB
) STRICT;
CREATE TABLE scan_value (
    -- Hash of the value. Short values can be guessed from a hash, so their location is used instead.
    key TEXT PRIMARY KEY,
    -- new, stored, revoked, accepted, ignored
    status TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    rule TEXT NOT NULL,
    label TEXT NOT NULL,
    confidence TEXT NOT NULL,
    masked TEXT NOT NULL,
    -- Seen in Git history, so removing it from files is not enough.
    committed INTEGER NOT NULL DEFAULT 0,
    first_seen INTEGER NOT NULL,
    last_seen INTEGER NOT NULL
);
CREATE TABLE scan_place (
    workspace TEXT NOT NULL,
    value TEXT NOT NULL,
    item TEXT NOT NULL,
    pointer TEXT NOT NULL,
    start INTEGER NOT NULL,
    stop INTEGER NOT NULL,
    -- Item name, with anything that looks secret masked.
    name TEXT NOT NULL,
    field TEXT NOT NULL,
    -- Listed in the workspace's ignore list.
    ignored INTEGER NOT NULL,
    PRIMARY KEY (workspace, item, pointer, start)
);
CREATE TABLE scan_run (
    workspace TEXT PRIMARY KEY,
    at INTEGER NOT NULL,
    items INTEGER NOT NULL,
    places INTEGER NOT NULL
);
CREATE TABLE grpc_schema (
    workspace TEXT NOT NULL,
    -- SHA-256 of the server address or link, so no token is stored here.
    key TEXT NOT NULL,
    -- Gzipped `FileDescriptorSet`.
    descriptor BLOB NOT NULL,
    fetched_at INTEGER NOT NULL,
    opened_at INTEGER NOT NULL,
    PRIMARY KEY (workspace, key)
) STRICT, WITHOUT ROWID;
CREATE TABLE cookie_grant (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    host TEXT NOT NULL,
    name TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (workspace, owner, host)
);
CREATE TABLE cookie_grant_script (
    workspace TEXT NOT NULL,
    owner TEXT NOT NULL,
    host TEXT NOT NULL,
    script TEXT NOT NULL,
    PRIMARY KEY (workspace, owner, host, script)
);
CREATE TABLE monitor (
    workspace TEXT NOT NULL,
    monitor TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    -- Times before this do not count: the monitor was off or had another schedule.
    since INTEGER NOT NULL DEFAULT 0,
    -- Last time slot claimed. Only one of two processes can raise it, so a run happens once.
    handled INTEGER NOT NULL DEFAULT 0,
    -- Schedule being followed, to notice when the file changes it.
    schedule TEXT NOT NULL DEFAULT '',
    failures INTEGER NOT NULL DEFAULT 0,
    health TEXT NOT NULL DEFAULT 'unknown',
    removed_at INTEGER,
    -- Text and workspace path of the deleted file, to put it back.
    removed TEXT,
    removed_path TEXT,
    PRIMARY KEY (workspace, monitor)
) STRICT, WITHOUT ROWID;
CREATE TABLE monitor_point (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    monitor TEXT NOT NULL,
    run INTEGER,
    at INTEGER NOT NULL,
    slot INTEGER,
    "trigger" TEXT NOT NULL,
    outcome TEXT NOT NULL,
    note TEXT NOT NULL,
    elapsed INTEGER NOT NULL,
    requests INTEGER NOT NULL,
    bad INTEGER NOT NULL,
    tests INTEGER NOT NULL,
    tests_failed INTEGER NOT NULL,
    average INTEGER,
    -- JSON `[[id, status, milliseconds, outcome], …]`.
    items TEXT NOT NULL
) STRICT;
CREATE TABLE mock_state (
    workspace TEXT NOT NULL,
    mock TEXT NOT NULL,
    session TEXT NOT NULL,
    key TEXT NOT NULL,
    -- JSON with secret values masked.
    value TEXT NOT NULL,
    PRIMARY KEY (workspace, mock, session, key)
) STRICT, WITHOUT ROWID;
CREATE TABLE vault_store (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    config TEXT NOT NULL,
    sealed BLOB,
    session BLOB,
    updated_at INTEGER NOT NULL,
    removed_at INTEGER
) STRICT;
CREATE TABLE remote (                       -- a server this machine knows
    id TEXT PRIMARY KEY,                    -- the server's own identifier
    address TEXT NOT NULL,
    pin BLOB,                               -- NULL means the operating system trusts the certificate
    name TEXT NOT NULL,
    added_at INTEGER NOT NULL
) STRICT;
CREATE TABLE remote_session (
    remote TEXT NOT NULL REFERENCES remote (id) ON DELETE CASCADE,
    account TEXT NOT NULL,
    client TEXT NOT NULL,                   -- app | cli
    login TEXT NOT NULL,
    name TEXT NOT NULL,
    sealed BLOB NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (remote, account, client)
) STRICT, WITHOUT ROWID;
CREATE TABLE sync_link (
    workspace TEXT PRIMARY KEY,             -- ID in s1post.db, not the ID in s1post.yaml
    remote TEXT NOT NULL,
    account TEXT NOT NULL,
    remote_workspace TEXT NOT NULL,
    mode TEXT NOT NULL,                     -- auto | manual
    branch TEXT,
    cursor INTEGER NOT NULL,
    seen INTEGER NOT NULL,
    view TEXT NOT NULL,
    chain TEXT NOT NULL,
    paused TEXT,
    synced_at INTEGER
) STRICT;
CREATE TABLE sync_base (
    workspace TEXT NOT NULL REFERENCES sync_link (workspace) ON DELETE CASCADE,
    item TEXT NOT NULL,
    kind TEXT NOT NULL,
    parent TEXT,
    position INTEGER NOT NULL,
    digest BLOB NOT NULL,
    content TEXT NOT NULL,
    content_rev INTEGER NOT NULL,
    place_rev INTEGER NOT NULL,
    deleted INTEGER NOT NULL,
    path TEXT,                              -- finds the ID again while the file is broken
    PRIMARY KEY (workspace, item)
) STRICT, WITHOUT ROWID;
CREATE TABLE sync_applying (
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    before TEXT,                            -- JSON; NULL means the item did not exist
    result TEXT,
    base TEXT,
    PRIMARY KEY (workspace, item)
) STRICT, WITHOUT ROWID;
CREATE TABLE sync_held (
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    reason TEXT NOT NULL,                   -- broken | newer | notTaken
    remote TEXT NOT NULL,
    PRIMARY KEY (workspace, item)
) STRICT, WITHOUT ROWID;
CREATE TABLE sync_outbox (
    workspace TEXT PRIMARY KEY,
    id TEXT NOT NULL,
    body TEXT NOT NULL
) STRICT;
CREATE TABLE sync_question (
    workspace TEXT NOT NULL,
    id TEXT NOT NULL,
    item TEXT NOT NULL,
    body TEXT NOT NULL,
    seq INTEGER NOT NULL,
    settled INTEGER NOT NULL,
    settled_on INTEGER,
    unsent INTEGER NOT NULL,
    own INTEGER NOT NULL,
    PRIMARY KEY (workspace, id)
) STRICT, WITHOUT ROWID;
CREATE TABLE sync_refused (
    workspace TEXT NOT NULL,
    item TEXT NOT NULL,
    why TEXT NOT NULL,                      -- denied | invalid | undo | taken
    content TEXT,
    parent TEXT,
    PRIMARY KEY (workspace, item, why)
) STRICT, WITHOUT ROWID;
CREATE TABLE sync_log (                     -- what syncing did, for the user to review
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace TEXT NOT NULL,
    at INTEGER NOT NULL,
    what TEXT NOT NULL,
    item TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    by TEXT NOT NULL
) STRICT;
PRAGMA writable_schema=ON;
CREATE TABLE IF NOT EXISTS sqlite_sequence(name,seq);
DELETE FROM sqlite_sequence;
INSERT INTO sqlite_sequence VALUES('change',6);
CREATE INDEX history_by_time ON history (workspace, at DESC, id DESC);
CREATE INDEX trash_by_time ON trash (workspace, removed_at DESC);
CREATE INDEX history_by_filter ON history (workspace, id, method, status, kept, item, folded)
    WHERE removed_at IS NULL;
CREATE INDEX history_by_item ON history (item, id) WHERE item IS NOT NULL AND removed_at IS NULL;
CREATE INDEX history_removed ON history (removed_at) WHERE removed_at IS NOT NULL;
CREATE INDEX history_by_address ON history (workspace, method, url, item, at, folded)
    WHERE removed_at IS NULL;
CREATE INDEX token_by_config ON token (workspace, config);
CREATE UNIQUE INDEX vault_item_by_name ON vault_item (name) WHERE removed_at IS NULL;
CREATE INDEX run_by_time ON run (workspace, id DESC);
CREATE INDEX change_by_item ON change (workspace, item, id);
CREATE INDEX change_by_time ON change (workspace, at);
CREATE INDEX mock_run_by_owner ON mock_run (workspace, owner, id DESC);
CREATE UNIQUE INDEX mock_call_by_seq ON mock_call (run, seq);
CREATE INDEX scan_place_by_value ON scan_place (value);
CREATE INDEX run_by_monitor ON run (workspace, monitor, id) WHERE monitor IS NOT NULL;
CREATE INDEX monitor_point_by_time ON monitor_point (workspace, monitor, at);
CREATE INDEX monitor_point_by_id ON monitor_point (workspace, monitor, id);
CREATE UNIQUE INDEX vault_store_by_name ON vault_store (name) WHERE removed_at IS NULL;
CREATE INDEX sync_log_by_workspace ON sync_log (workspace, id DESC);
PRAGMA writable_schema=OFF;
COMMIT;
PRAGMA user_version=17;
