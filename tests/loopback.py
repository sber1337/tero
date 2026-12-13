"""Ephemeral OpenSSH-compatible fixture. All listeners and forwards stay on loopback."""
import asyncio, asyncssh, tempfile, pathlib, os, sys, subprocess

# OpenSSH may increase the channel window before acknowledging shell startup.
from asyncssh.channel import SSHServerChannel
from asyncssh.constants import MSG_CHANNEL_WINDOW_ADJUST
from asyncssh.packet import UInt32
original_shell = SSHServerChannel._process_shell_request

def adjusted_shell(self, packet):
    self.send_packet(MSG_CHANNEL_WINDOW_ADJUST, UInt32(1024))
    return original_shell(self, packet)

SSHServerChannel._process_shell_request = adjusted_shell

# Exercise SSH X11 forwarding without an installed X server or user Xauthority.
async def fake_display_request(channel, protocol, data, screen):
    channel.test_display = (protocol, data)
    channel._report_response(protocol == b'MIT-MAGIC-COOKIE-1' and screen == 0)

SSHServerChannel._finish_x11_req_request = fake_display_request

class XClient(asyncssh.SSHTCPSession):
    def __init__(self, process, cookie):
        self.process, self.cookie = process, cookie

    def connection_made(self, channel):
        self.channel = channel
        channel.write(b'l\0\x0b\0\0\0\x12\0\x10\0\0\0MIT-MAGIC-COOKIE-1\0\0' + self.cookie)

    def data_received(self, data, datatype):
        if data == b'\x01':
            self.process.stdout.write('X11-OK\n')
            self.channel.close()

async def framebuffer(reader, writer):
    import struct
    try:
        # Fixed RGB test pattern. No host framebuffer or real credentials are used.
        version = b'RFB 003.008\n'
        writer.write(version)
        assert await reader.readexactly(12) == version
        writer.write(b'\1\1')
        assert await reader.readexactly(1) == b'\1'
        writer.write(bytes(4))
        assert await reader.readexactly(1) == b'\1'
        w, h = 480, 300
        writer.write(struct.pack('>HH16xI',w,h,0))
        settings = await reader.readexactly(42)
        assert settings[0] == 0 and settings[20] == 2 and settings[32] == 3
        row = b''.join(bytes([x//3, 60+x//4, 179, 0]) for x in range(w))
        writer.write(struct.pack('>BBHHHHHi',0,0,1,0,0,w,h,0)+row*h)
        await writer.drain()
        while True:
            kind = (await reader.readexactly(1))[0]
            if kind == 3:
                await reader.readexactly(9)
                continue
            if kind == 5:
                await reader.readexactly(5)
                continue
            assert kind == 4
            down, code = struct.unpack('>B2xI', await reader.readexactly(7))
            if down and code == ord('a'):
                writer.write(struct.pack('>BBHHHHHi',0,0,1,0,0,1,1,0)+bytes([222,111,12,0]))
                await writer.drain()
    except (asyncio.IncompleteReadError, ConnectionError):
        pass
    finally:
        writer.close()

class Host(asyncssh.SSHServer):
    def begin_auth(self, username):
        return True
    def public_key_auth_supported(self):
        return True
    def validate_public_key(self,username,key):
        return username=="test" and pathlib.Path(test_key+".pub").exists() and key==asyncssh.read_public_key(test_key+".pub")
    def password_auth_supported(self):
        return True
    def validate_password(self, username, password):
        return username == "test" and password == "local-fixture"
    def connection_requested(self, dest_host, dest_port, *_):
        return dest_host == "127.0.0.1" and (dest_port in ports or dest_port == vnc_port)
    def server_requested(self, listen_host, listen_port):
        return listen_host=="127.0.0.1" and listen_port>1024

async def run(proc):
    # Exercise only the checked-in ZIP helper, with a fixed disposable source.
    helper = pathlib.Path(__file__).parents[1] / "crates/tero-ssh/src/download_zip.py"
    if proc.command and proc.command.replace("\r\n", "\n") == "python3 -I -c '" + helper.read_text(encoding="utf-8") + "'":
        import json
        root, names = json.loads(await proc.stdin.read())
        expected = [f"file{i}.txt" for i in range(10)]
        if root != "/" or sorted(names) != expected:
            proc.exit(2)
            return
        data = json.dumps([str(pathlib.Path(test_key).parent), names]).encode()
        result = await asyncio.to_thread(subprocess.run, [sys.executable, "-I", str(helper)],
                                         input=data, capture_output=True, timeout=15)
        proc.channel.set_encoding(None)
        proc.stdout.write(result.stdout)
        proc.exit(result.returncode)
        return
    if proc.command:
        proc.stdout.write("ok\n")
        proc.exit(0)
    else:
        # Keep the readiness line visible even after the optional history burst.
        if os.environ.get("TERO_TEST_VOLUME"):
            for n in range(500):
                proc.stdout.write(f"line {n}   local test   status 200   application worker connected\r\n")
        proc.stdout.write("ready\r\n")
        if hasattr(proc.channel, 'test_display'):
            _, cookie = proc.channel.test_display
            await proc.channel.get_connection().create_x11_connection(
                lambda: XClient(proc,cookie), '127.0.0.1', 12345)
        while True:
            try:
                line=await proc.stdin.readline()
                if not line:
                    break
                proc.stdout.write(line)
            except asyncssh.TerminalSizeChanged:
                continue

async def proxy(r,w):
    try:
        version = await r.readexactly(1)
        if version == b'\x05':
            await r.readexactly((await r.readexactly(1))[0])
            w.write(b'\x05\x00')
            head=await r.readexactly(4)
            assert head[:3]==b'\x05\x01\x00'
            if head[-1]==1:
                assert await r.readexactly(4)==b'\x7f\0\0\1'
            else:
                assert await r.readexactly((await r.readexactly(1))[0])==b'127.0.0.1'
            port=int.from_bytes(await r.readexactly(2),'big')
            response=b'\x05\x00\x00\x01\x7f\0\0\1\0\0'
        else:
            request=version+await r.readuntil(b'\r\n\r\n')
            assert request.startswith(b'CONNECT 127.0.0.1:')
            port=int(request.split(b' ')[1].split(b':')[-1])
            response=b'HTTP/1.1 200 OK\r\n\r\n'
        assert port in ports
        upstream,out=await asyncio.open_connection("127.0.0.1",port)
        w.write(response)
        async def copy(a,b):
            try:
                while data:=await a.read(8192):
                    b.write(data)
                    await b.drain()
            finally:
                b.close()
        await asyncio.gather(copy(r,out),copy(upstream,w))
    finally:
        w.close()

if os.environ.get("TEST_LOG"):
    import logging
    logging.basicConfig(level=logging.INFO)
ports=[]
async def main():
    key=asyncssh.generate_private_key('ssh-ed25519')
    # Keep PID-based readiness markers isolated from previous runs and the SFTP root.
    with tempfile.TemporaryDirectory() as d, tempfile.TemporaryDirectory() as scratch:
        global test_key, vnc_port
        vnc = await asyncio.start_server(framebuffer,'127.0.0.1',0)
        vnc_port = vnc.sockets[0].getsockname()[1]
        test_key=str(pathlib.Path(d)/"tero")
        servers=[]
        for _ in range(2):
            # Keep the local fixture independent of the workstation's DNS lookup.
            s=await asyncssh.create_server(Host,"127.0.0.1",0,server_host_keys=[key],gss_host="localhost",
                process_factory=run,sftp_factory=lambda ch:asyncssh.SFTPServer(ch,chroot=d))
            servers.append(s)
            ports.append(s.get_port())
        p=await asyncio.start_server(proxy,"127.0.0.1",0)
        env=dict(os.environ,TMP=scratch,TEMP=scratch,TMPDIR=scratch,
            TERO_TEST_VNC=str(vnc_port),TERO_TEST_PORTS=','.join(map(str,ports+[p.sockets[0].getsockname()[1]])),
            TERO_TEST_KEY=key.get_fingerprint(),TERO_TEST_FILE=test_key)
        args=sys.argv[1:] or ['cargo','test','--release','-p','tero-ssh','--test','live','--','--ignored','--nocapture']
        result=await asyncio.to_thread(subprocess.run,args,env=env)
        return result.returncode
if __name__=="__main__":
    sys.exit(asyncio.run(main()))
