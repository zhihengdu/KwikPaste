"""只对 macos-memory.sh 生成的合成数据做只读 SQLite 对照，不改变应用连接设置。"""
import sqlite3
import statistics
import sys
import time
from pathlib import Path

root = Path(sys.argv[1]).resolve()
if not root.parent.name.startswith('kwikpaste-perf.') or not root.name.isdigit():
    sys.exit('需要 macOS 探针的轮次目录')
db = root / 'Library/Application Support/com.fastthree.kwikpaste.native-dev.selftest-platform/dev/db/clipboard.db'
if not db.resolve().is_relative_to(root) or not (root / 'events').is_file():
    sys.exit('无效探针目录')
queries = {
    'home': "SELECT id,summary FROM clipboard_items WHERE kind!='files' ORDER BY updated_at DESC LIMIT 30",
    'deep': "SELECT id,summary FROM clipboard_items WHERE rowid IN (SELECT rowid FROM clipboard_items WHERE rowid NOT IN (SELECT rowid FROM clipboard_items WHERE kind='files') ORDER BY updated_at DESC LIMIT 30 OFFSET 9000) ORDER BY updated_at DESC",
    'fts': "SELECT count(*) FROM clipboard_items WHERE kind!='files' AND rowid IN (SELECT rowid FROM clipboard_items_fts WHERE clipboard_items_fts MATCH 'synthetic')",
}
print('sqlite', sqlite3.sqlite_version)
for budget in [None, 1024, 512]:
    results = {key: [] for key in queries}
    for _ in range(3):
        conn = sqlite3.connect(db.as_uri() + '?mode=ro', uri=True)
        if budget:
            conn.execute(f'PRAGMA cache_size=-{budget}')
        for key, query in queries.items():
            conn.execute(query).fetchall()
            start = time.perf_counter_ns()
            for _ in range(30):
                conn.execute(query).fetchall()
            results[key].append(round((time.perf_counter_ns()-start)/30000, 1))
        conn.close()
    print(budget or 'default', 'us', {key: statistics.median(v) for key, v in results.items()})
