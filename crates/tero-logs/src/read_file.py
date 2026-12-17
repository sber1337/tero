"""Read the next bounded batch without writing a cursor to the monitored host."""
import codecs
import hashlib
import json
import os
import stat
import sys

LIMIT = 131072
MAX_ROTATIONS = 16


def regular(path):
    fd = os.open(path, os.O_RDONLY | getattr(os, "O_NONBLOCK", 0) |
                 getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_BINARY", 0))
    stream = os.fdopen(fd, "rb")
    if not stat.S_ISREG(os.fstat(fd).st_mode):
        stream.close()
        raise ValueError("Not a regular log")
    return stream


def identity(stream):
    info = os.fstat(stream.fileno())
    return f"{info.st_dev}:{info.st_ino}"


def marker(stream, offset):
    stream.seek(max(0, offset - 128))
    return hashlib.sha256(stream.read(min(128, offset))).hexdigest()


def resume(stream, cursor):
    offset = cursor.get("offset", 0)
    return (identity(stream) == cursor.get("file") and
            0 <= offset <= os.fstat(stream.fileno()).st_size and
            marker(stream, offset) == cursor.get("marker"))


def batch(path, cursor):
    remaining = LIMIT
    with regular(path) as current:
        if resume(current, cursor):
            current.seek(cursor["offset"])
        elif not cursor:
            size = os.fstat(current.fileno()).st_size
            if size > LIMIT:
                current.seek(size - LIMIT - 1)
                current.readline(LIMIT + 1)
        else:
            # Resume by identity, not by suffix. Only walk newer generations
            # after finding the saved marker. Gaps may indicate lost history.
            if identity(current) != cursor.get("file"):
                matched = False
                for n in range(MAX_ROTATIONS, 0, -1):
                    try:
                        with regular(f"{path}.{n}") as previous:
                            if not matched:
                                if not resume(previous, cursor):
                                    continue
                                previous.seek(cursor["offset"])
                                matched = True
                            rest = previous.read(remaining)
                            if rest:
                                return pack(previous, rest)
                    except FileNotFoundError:
                        continue
            current.seek(0)
        start = current.tell()
        data = current.read(remaining)
        if data and not data.endswith(b"\n") and len(data) < remaining:
            data = data[:data.rfind(b"\n") + 1]
            current.seek(start + len(data))
        return pack(current, data)


def pack(stream, data):
    start = stream.tell() - len(data)
    if len(data) == LIMIT and not data.endswith(b"\n"):
        # Defer the partial record even when the file has rotated. An oversized
        # single record must still advance, but never split a UTF-8 character.
        end = data.rfind(b"\n") + 1
        if not end:
            _, end = codecs.utf_8_decode(data, "replace", False)
        data = data[:end]
    lines = data.split(b"\n", 500)
    if len(lines) > 500:
        data = data[:len(data) - len(lines[-1])]
    offset = start + len(data)
    return {"cursor": {"file": identity(stream), "offset": offset, "marker": marker(stream, offset)},
            "text": data.decode("utf-8", errors="replace")}


if __name__ == "__main__":
    print(json.dumps(batch(sys.argv[1], json.loads(sys.argv[2]))))
