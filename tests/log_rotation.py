"""Exercise file identity, copytruncate, partial writes and replay in a temporary directory."""
import pathlib
import random
import runpy
import tempfile

batch = runpy.run_path(str(pathlib.Path(__file__).parents[1] / "crates/tero-logs/src/read_file.py"))["batch"]
with tempfile.TemporaryDirectory() as root:
    path = pathlib.Path(root) / "app.log"
    path.write_bytes(b"first\npartial")
    initial = batch(str(path), {})
    assert initial["text"] == "first\n"
    with path.open("ab") as f:
        f.write(b" message\n")
    path.rename(path.with_suffix(".log.1"))
    path.write_bytes(b"after\n")
    old = batch(str(path), initial["cursor"])
    assert old["text"] == "partial message\n"
    assert batch(str(path), initial["cursor"]) == old
    current = batch(str(path), old["cursor"])
    assert current["text"] == "after\n"
    assert not batch(str(path), current["cursor"])["text"]
    path.write_bytes(b"truncated\n" + b"same\n" * 800)
    part = batch(str(path), current["cursor"])
    rest = batch(str(path), part["cursor"])
    assert part["text"] + rest["text"] == path.read_text()
    assert not batch(str(path), rest["cursor"])["text"]
    # A 128 KiB read ends in the middle of a UTF-8 character in the second record.
    for rotate in (False, True):
        cursor = rest["cursor"]
        first = "a" * 100000 + "\n"
        second = "я" * 20000 + "\n"
        with path.open("ab") as f:
            f.write((first + second).encode())
        if rotate:
            path.replace(path.with_suffix(".log.1"))
            path.write_bytes(b"fresh\n")
        part = batch(str(path), cursor)
        assert part["text"] == first
        rest = batch(str(path), part["cursor"])
        assert rest["text"] == second
    fresh = batch(str(path), rest["cursor"])
    assert fresh["text"] == "fresh\n"
    oversized = "!" + "я" * 70000 + "\n"
    with path.open("ab") as f:
        f.write(oversized.encode())
    part = batch(str(path), fresh["cursor"])
    assert part["cursor"]["offset"] > fresh["cursor"]["offset"]
    rest = batch(str(path), part["cursor"])
    assert part["text"] + rest["text"] == oversized

    # Several rotations between polls. The oldest suffix is unrelated.
    many = pathlib.Path(root) / "many.log"
    many.write_bytes(b"already read\n")
    pos = batch(str(many), {})["cursor"]
    with many.open("ab") as file:
        file.write(b"finish\n")
    many.replace(str(many) + ".4")
    for n, data in [(5, b"stale\n"), (3, b"one\n" * 625), (2, b""), (1, b"two\n")]:
        pathlib.Path(f"{many}.{n}").write_bytes(data)
    many.write_bytes(b"new\n")
    joined = ""
    for _ in range(10):
        got = batch(str(many), pos)
        assert got == batch(str(many), pos)
        joined += got["text"]
        pos = got["cursor"]
        if not got["text"]:
            break
    assert joined == "finish\n" + "one\n" * 625 + "two\nnew\n"
    print("Multiple rotations between polls and retry OK")

    # Repeat reads at uneven boundaries as a client might after losing its connection.
    rng = random.Random(16)
    path = pathlib.Path(root) / "mixed.log"
    path.touch()
    cursor = batch(str(path), {})["cursor"]
    expected = actual = ""
    for i in range(160):
        symbol = rng.choice(["данные", "⚡", "⛵️", "日本語", "όνομα", "🪐", "a"])
        line = f"{i}|" + symbol * rng.randint(1, 3700) + "\n"
        encoded = line.encode()
        pivot = rng.randrange(1, len(encoded))
        with path.open("ab") as f:
            f.write(encoded[:pivot])
            if i % 12 == 0:
                f.flush()
                got = batch(str(path), cursor)
                assert got == batch(str(path), cursor)
                actual += got["text"]
                cursor = got["cursor"]
                assert expected.startswith(actual)
            f.write(encoded[pivot:])
        expected += line
        if (i + 1) % 40 == 0:
            path.replace(path.with_suffix(".log.1"))
            path.touch()
            for _ in range(20):
                got = batch(str(path), cursor)
                actual += got["text"]
                cursor = got["cursor"]
                if not got["text"]:
                    break
            assert actual == expected
    print(f"{len(actual.encode())} bytes, 160 split writes, 4 rotations OK")
print("Log rotation and replay OK")
