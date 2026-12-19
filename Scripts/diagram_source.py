"""Read the installed 32.7.4 assets as data. Never import or execute desktop scripts."""
import json
import struct
from pathlib import Path

APP = Path('/Applications/draw.io.app/Contents/Resources/app.asar')
WEB = 'drawio/src/main/webapp/'


class Archive:
    def __init__(self, path=APP):
        self.data = path.read_bytes()
        _, offset, _, length = struct.unpack_from('<4I', self.data)
        self.index = {}

        def scan(entries, stem=''):
            for key, row in entries.items():
                if 'files' in row:
                    scan(row['files'], stem + key + '/')
                elif 'offset' in row:
                    self.index[stem + key] = (offset + 8 + int(row['offset']), row['size'])

        scan(json.loads(self.data[16:16+length])['files'])

    def read(self, name):
        start, size = self.index[name]
        return self.data[start:start+size]

    def images(self):
        for path in sorted(self.index):
            if path.startswith(WEB+'img/lib/'):
                yield path[len(WEB+'img/lib/'):], self.read(path)
