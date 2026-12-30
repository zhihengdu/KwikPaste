"""用独立进程比较缩略图耗时与峰值 RSS；目录中只应包含探针生成的合成夹具。"""
import csv
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys

exe, root, output = map(lambda value: Path(value).resolve(), sys.argv[1:4])
environment = dict(os.environ, KWIKPASTE_SELFTEST='1')
rows = []
for path in sorted(root.iterdir()):
    for mode in ('rust', 'native'):
        samples = []
        for _ in range(3):
            run = subprocess.run(
                ['/usr/bin/time', '-l', str(exe), '--selftest-image-decode', mode, str(path)],
                env=environment, text=True, capture_output=True, check=False, timeout=120,
            )
            if path.name == 'damaged.png':
                if run.returncode != 1:
                    raise RuntimeError(f'damaged image must return a decoding error, got {run.returncode}')
                break
            if run.returncode:
                raise RuntimeError(run.stderr)
            data = json.loads(run.stdout)
            memory = re.search(r'(\d+)\s+maximum resident set size', run.stderr)
            if not memory:
                raise RuntimeError('missing peak RSS from time -l')
            samples.append((data, int(memory.group(1)) / 1024**2))
        if samples:
            rows.append({
                'file': path.name, 'requested': mode, 'backend': samples[0][0]['backend'],
                'milliseconds': round(statistics.median(data['milliseconds'] for data, _ in samples), 3),
                'peak_rss_mib': round(statistics.median(memory for _, memory in samples), 3),
                'samples': len(samples),
            })
            print(rows[-1], flush=True)
with output.open('w', newline='') as handle:
    writer = csv.DictWriter(handle, fieldnames=rows[0].keys())
    writer.writeheader()
    writer.writerows(rows)
