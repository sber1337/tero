# Read the manifest on stdin so file names never become shell syntax.
import json
import os
import pathlib
import sys
import zipfile

root, entries = json.load(sys.stdin)
root = pathlib.Path(root).resolve(strict=True)
# A Windows pipe may report a seek position without supporting random writes.
# Give zipfile a strictly sequential sink so it tracks offsets itself.
class Stream:
    def write(self, data):
        return sys.stdout.buffer.write(data)

    def flush(self):
        sys.stdout.buffer.flush()


with zipfile.ZipFile(Stream(), "w", zipfile.ZIP_DEFLATED, allowZip64=True) as archive:
    for entry in entries:
        source = (root / entry).resolve(strict=True)
        if source.relative_to(root).as_posix() != entry:
            raise ValueError("Invalid archive entry")
        archive.write(source, entry)
