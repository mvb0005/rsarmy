#!/usr/bin/env python3
"""Later-cache importer: bring NPCs, locs, objs, map squares, models, anims and music from a later RuneScape
cache (default rev 377, 2006-05-02, OpenRS2 archive id 657) into a rev-274 LostCity content checkout, in our
source format, with our ids.  Docs: docs/factions/CACHE-IMPORT.md.

  cache_import.py fetch [--rev 377]
  cache_import.py list <kind> [--name REGEX] [--ids A-B]
  cache_import.py show <kind> <id>            (map: show map <mx> <mz> [--box x1,z1,x2,z2] [--level N])
  cache_import.py find-loc <id...>            which squares place these locs
  cache_import.py import <kind> <id...> --into <content-dir> [--name NAME] [--force]
  cache_import.py import map <mx> <mz> --into <content-dir> [--force]
  cache_import.py verify --into <content-dir>
  cache_import.py rebase-ids --into <content-dir> --keep <git-ref>

Kinds: obj loc npc seq spotanim model map idk flo varp varbit interface sprite midi animset texture synth.
Stdlib only.  The cache lives in ~/.cache/rsarmy/later-cache/<rev>/ and is never written into git.
"""
import argparse
import bz2
import gzip
import io
import json
import os
import re
import struct
import subprocess
import sys
import urllib.request
import zipfile
import zlib

CACHE_ROOT = os.path.expanduser('~/.cache/rsarmy/later-cache')
ARCHIVE = 'https://archive.openrs2.org'
USER_AGENT = 'cache-import/1.0'
# rev -> OpenRS2 cache id.  377 is the last revision before the JS5 cache (rev 400+), so its files are the
# same container formats as our 274 cache (main_file_cache.dat + idx0-4, jag archives, gzip'd models/anims/maps).
SOURCES = {377: 657, 317: 876}
DEFAULT_REV = 377


# ---------------------------------------------------------------- byte reader
class Buf:
    __slots__ = ('d', 'p')

    def __init__(self, d, p=0):
        self.d = d
        self.p = p

    def g1(self):
        v = self.d[self.p]
        self.p += 1
        return v

    def g1b(self):
        v = self.g1()
        return v - 256 if v > 127 else v

    def g2(self):
        v = (self.d[self.p] << 8) | self.d[self.p + 1]
        self.p += 2
        return v

    def g2b(self):
        v = self.g2()
        return v - 65536 if v > 32767 else v

    def g3(self):
        v = (self.d[self.p] << 16) | (self.d[self.p + 1] << 8) | self.d[self.p + 2]
        self.p += 3
        return v

    def g4(self):
        v = struct.unpack_from('>I', self.d, self.p)[0]
        self.p += 4
        return v

    def g4s(self):
        v = struct.unpack_from('>i', self.d, self.p)[0]
        self.p += 4
        return v

    def gjstr(self):
        e = self.d.index(b'\n', self.p)
        s = self.d[self.p:e].decode('latin-1')
        self.p = e + 1
        return s

    def gsmart(self):
        if self.d[self.p] < 128:
            return self.g1()
        return self.g2() - 32768

    def gsmarts(self):
        if self.d[self.p] < 128:
            return self.g1() - 64
        return self.g2() - 49152

    def left(self):
        return len(self.d) - self.p


def die(msg):
    print(f'error: {msg}', file=sys.stderr)
    sys.exit(1)


def warn(msg):
    print(f'warning: {msg}', file=sys.stderr)


# ---------------------------------------------------------------- the later cache (old-engine disk store)
def jag_hash(name):
    h = 0
    for c in name.upper():
        h = (h * 61 + ord(c) - 32) & 0xFFFFFFFF
    return h


def unbz(data):
    return bz2.decompress(b'BZh1' + data)


class Jag:
    """A .jag archive (title/config/interface/media/versionlist/textures/wordenc/sounds)."""

    def __init__(self, data):
        b = Buf(data)
        unpacked, packed = b.g3(), b.g3()
        whole = unpacked != packed
        if whole:
            data = unbz(data[6:])
            b = Buf(data)
        n = b.g2()
        off = b.p + n * 10
        self.files = {}
        for _ in range(n):
            h, usz, csz = b.g4(), b.g3(), b.g3()
            self.files[h] = (off, usz, csz, whole)
            off += csz
        self.data = data

    def read(self, name):
        e = self.files.get(jag_hash(name))
        if e is None:
            return None
        off, usz, csz, whole = e
        raw = self.data[off:off + csz]
        return raw if whole else unbz(raw)


class Cache:
    def __init__(self, rev, d=None):
        self.rev = rev
        self.dir = d or os.path.join(CACHE_ROOT, str(rev), 'cache')
        dat = os.path.join(self.dir, 'main_file_cache.dat')
        if not os.path.exists(dat):
            die(f'no rev {rev} cache at {self.dir}; run: cache_import.py fetch --rev {rev}')
        with open(dat, 'rb') as f:
            self.dat = f.read()
        self.idx = []
        for i in range(5):
            with open(os.path.join(self.dir, f'main_file_cache.idx{i}'), 'rb') as f:
                self.idx.append(f.read())
        self._jag = {}
        self._cfg = {}
        self._gz = {}

    def count(self, archive):
        return len(self.idx[archive]) // 6

    def raw(self, archive, file):
        ix = self.idx[archive]
        if file < 0 or file * 6 + 6 > len(ix):
            return None
        size = int.from_bytes(ix[file * 6:file * 6 + 3], 'big')
        sector = int.from_bytes(ix[file * 6 + 3:file * 6 + 6], 'big')
        if size == 0 or sector == 0:
            return None
        out = bytearray()
        part = 0
        while len(out) < size:
            o = sector * 520
            if sector == 0 or o + 8 > len(self.dat):
                return None
            hdr = self.dat[o:o + 8]
            if (hdr[0] << 8 | hdr[1]) != file or (hdr[2] << 8 | hdr[3]) != part or hdr[7] != archive + 1:
                return None
            n = min(512, size - len(out))
            out += self.dat[o + 8:o + 8 + n]
            sector = int.from_bytes(hdr[4:7], 'big')
            part += 1
        return bytes(out)

    def gz(self, archive, file):
        """A gzip'd ondemand file (models=1, animsets=2, midi=3, maps=4), unpacked.  None when absent."""
        key = (archive, file)
        if key not in self._gz:
            raw = self.raw(archive, file)
            if raw is None:
                self._gz[key] = None
            else:
                try:
                    # the stored file ends with a 2-byte version after the gzip stream
                    self._gz[key] = zlib.decompressobj(31).decompress(raw)
                except zlib.error:
                    self._gz[key] = None
        return self._gz[key]

    JAGS = {'title': 1, 'config': 2, 'interface': 3, 'media': 4, 'versionlist': 5, 'textures': 6, 'wordenc': 7, 'sounds': 8}

    def jag(self, name):
        if name not in self._jag:
            self._jag[name] = Jag(self.raw(0, self.JAGS[name]))
        return self._jag[name]

    def config(self, kind):
        """(dat bytes, [offset per id], [length per id]) for an idx/dat config."""
        if kind not in self._cfg:
            cfg = self.jag('config')
            dat = cfg.read(f'{kind}.dat')
            idx = Buf(cfg.read(f'{kind}.idx'))
            n = idx.g2()
            offs, lens = [], []
            off = 2
            for _ in range(n):
                ln = idx.g2()
                offs.append(off)
                lens.append(ln)
                off += ln
            self._cfg[kind] = (dat, offs, lens)
        return self._cfg[kind]

    def map_index(self):
        """{(mx, mz): (land file, loc file, members)}"""
        b = Buf(self.jag('versionlist').read('map_index'))
        out = {}
        while b.left() >= 7:
            region, land, loc, mem = b.g2(), b.g2(), b.g2(), b.g1()
            out[(region >> 8, region & 0xFF)] = (land, loc, mem)
        return out


def fetch(rev):
    if rev not in SOURCES:
        die(f'no source configured for rev {rev} (have {sorted(SOURCES)})')
    d = os.path.join(CACHE_ROOT, str(rev))
    os.makedirs(d, exist_ok=True)
    if os.path.exists(os.path.join(d, 'cache', 'main_file_cache.dat')):
        print(f'rev {rev}: already at {d}/cache')
        return
    cid = SOURCES[rev]
    for name in ('disk.zip', 'keys.json'):
        url = f'{ARCHIVE}/caches/runescape/{cid}/{name}'
        print(f'fetching {url}')
        req = urllib.request.Request(url, headers={'User-Agent': USER_AGENT})
        with urllib.request.urlopen(req) as r, open(os.path.join(d, name), 'wb') as f:
            while True:
                chunk = r.read(1 << 20)
                if not chunk:
                    break
                f.write(chunk)
    with zipfile.ZipFile(os.path.join(d, 'disk.zip')) as z:
        for info in z.infolist():
            base = os.path.basename(info.filename)
            if not re.fullmatch(r'main_file_cache\.(dat|idx\d+)', base):
                continue
            os.makedirs(os.path.join(d, 'cache'), exist_ok=True)
            with z.open(info) as src, open(os.path.join(d, 'cache', base), 'wb') as dst:
                dst.write(src.read())
    print(f'rev {rev}: unpacked to {d}/cache')


# ---------------------------------------------------------------- config decoders (later revision)
# Each decoder returns a dict of fields plus '_unknown': [opcodes the decoder did not know].  Field names are
# our source-format keys where one exists.  Fields the 274 client cannot decode are prefixed with '+'.
def dec_loc(b):
    o = {'ops': {}}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c == 1:
            n = b.g1()
            o['models'] = [(b.g2(), b.g1()) for _ in range(n)]
        elif c == 2:
            o['name'] = b.gjstr()
        elif c == 3:
            o['desc'] = b.gjstr()
        elif c == 5:
            n = b.g1()
            o['models'] = [(b.g2(), 10) for _ in range(n)]
            o['_op5'] = True
        elif c == 14:
            o['width'] = b.g1()
        elif c == 15:
            o['length'] = b.g1()
        elif c == 17:
            o['blockwalk'] = False
        elif c == 18:
            o['blockrange'] = False
        elif c == 19:
            o['active'] = b.g1()
        elif c == 21:
            o['hillskew'] = True
        elif c == 22:
            o['sharelight'] = True
        elif c == 23:
            o['occlude'] = True
        elif c == 24:
            v = b.g2()
            if v != 65535:
                o['anim'] = v
        elif c == 28:
            o['wallwidth'] = b.g1()
        elif c == 29:
            o['ambient'] = b.g1b()
        elif c == 39:
            o['contrast'] = b.g1b()
        elif 30 <= c < 39:
            o['ops'][c - 29] = b.gjstr()
        elif c == 40:
            n = b.g1()
            o['recol'] = [(b.g2(), b.g2()) for _ in range(n)]
        elif c == 60:
            o['mapfunction'] = b.g2()
        elif c == 62:
            o['mirror'] = True
        elif c == 64:
            o['shadow'] = False
        elif c == 65:
            o['resizex'] = b.g2()
        elif c == 66:
            o['resizey'] = b.g2()
        elif c == 67:
            o['resizez'] = b.g2()
        elif c == 68:
            o['mapscene'] = b.g2()
        elif c == 69:
            o['forceapproach'] = b.g1()
        elif c == 70:
            o['offsetx'] = b.g2b()
        elif c == 71:
            o['offsety'] = b.g2b()
        elif c == 72:
            o['offsetz'] = b.g2b()
        elif c == 73:
            o['forcedecor'] = True
        elif c == 74:
            o['breakroutefinding'] = True
        elif c == 75:
            o['raiseobject'] = b.g1()
        elif c == 77:
            vb, vp = b.g2(), b.g2()
            n = b.g1()
            kids = [b.g2() for _ in range(n + 1)]
            o['+multi'] = {'varbit': None if vb == 65535 else vb, 'varp': None if vp == 65535 else vp,
                           'children': [None if k == 65535 else k for k in kids]}
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


def dec_npc(b):
    o = {'ops': {}}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c == 1:
            n = b.g1()
            o['models'] = [b.g2() for _ in range(n)]
        elif c == 2:
            o['name'] = b.gjstr()
        elif c == 3:
            o['desc'] = b.gjstr()
        elif c == 12:
            o['size'] = b.g1b()
        elif c == 13:
            o['readyanim'] = b.g2()
        elif c == 14:
            o['walkanim'] = b.g2()
        elif c == 17:
            o['walkanims'] = [b.g2() for _ in range(4)]
        elif 30 <= c < 40:
            o['ops'][c - 29] = b.gjstr()
        elif c == 40:
            n = b.g1()
            o['recol'] = [(b.g2(), b.g2()) for _ in range(n)]
        elif c == 60:
            n = b.g1()
            o['heads'] = [b.g2() for _ in range(n)]
        elif c == 90:
            o['resizex'] = b.g2()
        elif c == 91:
            o['resizey'] = b.g2()
        elif c == 92:
            o['resizez'] = b.g2()
        elif c == 93:
            o['minimap'] = False
        elif c == 95:
            o['vislevel'] = b.g2()
        elif c == 97:
            o['resizeh'] = b.g2()
        elif c == 98:
            o['resizev'] = b.g2()
        elif c == 99:
            o['alwaysontop'] = True
        elif c == 100:
            o['ambient'] = b.g1b()
        elif c == 101:
            o['contrast'] = b.g1b()
        elif c == 102:
            o['headicon'] = b.g2()
        elif c == 103:
            o['turnspeed'] = b.g2()
        elif c == 106:
            vb, vp = b.g2(), b.g2()
            n = b.g1()
            kids = [b.g2() for _ in range(n + 1)]
            o['+multi'] = {'varbit': None if vb == 65535 else vb, 'varp': None if vp == 65535 else vp,
                           'children': [None if k == 65535 else k for k in kids]}
        elif c == 107:
            o['+active'] = False
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


def dec_obj(b):
    o = {'ops': {}, 'iops': {}, 'count': {}}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c == 1:
            o['model'] = b.g2()
        elif c == 2:
            o['name'] = b.gjstr()
        elif c == 3:
            o['desc'] = b.gjstr()
        elif c == 4:
            o['2dzoom'] = b.g2()
        elif c == 5:
            o['2dxan'] = b.g2()
        elif c == 6:
            o['2dyan'] = b.g2()
        elif c == 7:
            o['2dxof'] = b.g2b()
        elif c == 8:
            o['2dyof'] = b.g2b()
        elif c == 10:
            o['code10'] = b.g2()
        elif c == 11:
            o['stackable'] = True
        elif c == 12:
            o['cost'] = b.g4()
        elif c == 16:
            o['members'] = True
        elif c == 23:
            o['manwear'] = (b.g2(), b.g1b())
        elif c == 24:
            o['manwear2'] = b.g2()
        elif c == 25:
            o['womanwear'] = (b.g2(), b.g1b())
        elif c == 26:
            o['womanwear2'] = b.g2()
        elif 30 <= c < 35:
            o['ops'][c - 29] = b.gjstr()
        elif 35 <= c < 40:
            o['iops'][c - 34] = b.gjstr()
        elif c == 40:
            n = b.g1()
            o['recol'] = [(b.g2(), b.g2()) for _ in range(n)]
        elif c == 78:
            o['manwear3'] = b.g2()
        elif c == 79:
            o['womanwear3'] = b.g2()
        elif c == 90:
            o['manhead'] = b.g2()
        elif c == 91:
            o['womanhead'] = b.g2()
        elif c == 92:
            o['manhead2'] = b.g2()
        elif c == 93:
            o['womanhead2'] = b.g2()
        elif c == 95:
            o['2dzan'] = b.g2()
        elif c == 97:
            o['certlink'] = b.g2()
        elif c == 98:
            o['certtemplate'] = b.g2()
        elif 100 <= c < 110:
            o['count'][c - 99] = (b.g2(), b.g2())
        elif c == 110:
            o['resizex'] = b.g2()
        elif c == 111:
            o['resizey'] = b.g2()
        elif c == 112:
            o['resizez'] = b.g2()
        elif c == 113:
            o['ambient'] = b.g1b()
        elif c == 114:
            o['contrast'] = b.g1b()
        elif c == 115:
            o['+team'] = b.g1()
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


def dec_seq(b):
    o = {}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c == 1:
            n = b.g1()
            fr = [(b.g2(), b.g2(), b.g2()) for _ in range(n)]
            o['frames'] = [f[0] for f in fr]
            o['iframes'] = [None if f[1] == 65535 else f[1] for f in fr]
            o['delays'] = [f[2] for f in fr]
        elif c == 2:
            o['loops'] = b.g2()
        elif c == 3:
            n = b.g1()
            o['walkmerge'] = [b.g1() for _ in range(n)]
        elif c == 4:
            o['reachforward'] = True
        elif c == 5:
            o['priority'] = b.g1()
        elif c == 6:
            o['replaceheldleft'] = b.g2()
        elif c == 7:
            o['replaceheldright'] = b.g2()
        elif c == 8:
            o['maxloops'] = b.g1()
        elif c == 9:
            o['preanim_move'] = b.g1()
        elif c == 10:
            o['postanim_move'] = b.g1()
        elif c == 11:
            o['duplicatebehaviour'] = b.g1()
        elif c == 12:
            o['+code12'] = b.g4()
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


def dec_spotanim(b):
    o = {'recol_s': {}, 'recol_d': {}}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c == 1:
            o['model'] = b.g2()
        elif c == 2:
            o['anim'] = b.g2()
        elif c == 4:
            o['resizeh'] = b.g2()
        elif c == 5:
            o['resizev'] = b.g2()
        elif c == 6:
            o['angle'] = b.g2()
        elif c == 7:
            o['ambient'] = b.g1()
        elif c == 8:
            o['contrast'] = b.g1()
        elif 40 <= c < 50:
            o['recol_s'][c - 39] = b.g2()
        elif 50 <= c < 60:
            o['recol_d'][c - 49] = b.g2()
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


def dec_flo(b):
    o = {}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c == 1:
            o['colour'] = b.g3()
        elif c == 2:
            o['texture'] = b.g1()
        elif c == 3:
            o['overlay'] = True
        elif c == 5:
            o['occlude'] = False
        elif c == 6:
            o['name'] = b.gjstr()
        elif c == 7:
            o['+mapcolour'] = b.g3()
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


def dec_idk(b):
    o = {'recol_s': {}, 'recol_d': {}, 'heads': {}}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c == 1:
            o['type'] = b.g1()
        elif c == 2:
            n = b.g1()
            o['models'] = [b.g2() for _ in range(n)]
        elif c == 3:
            o['disable'] = True
        elif 40 <= c < 50:
            o['recol_s'][c - 39] = b.g2()
        elif 50 <= c < 60:
            o['recol_d'][c - 49] = b.g2()
        elif 60 <= c < 70:
            o['heads'][c - 59] = b.g2()
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


def dec_varp(b):
    o = {}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c in (1, 2):
            o[f'code{c}'] = b.g1()
        elif c in (3, 4, 6, 8, 11):
            o[f'code{c}'] = True
        elif c == 5:
            o['clientcode'] = b.g2()
        elif c == 7:
            o['code7'] = b.g4()
        elif c == 10:
            o['name'] = b.gjstr()
        elif c == 12:
            o['code12'] = b.g4()
        elif c == 13:
            o['code13'] = True
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


def dec_varbit(b):
    o = {}
    while True:
        c = b.g1()
        if c == 0:
            break
        if c == 1:
            o['basevar'], o['startbit'], o['endbit'] = b.g2(), b.g1(), b.g1()
        elif c == 10:
            o['name'] = b.gjstr()
        elif c in (2, 3, 4):
            if c == 2:
                o['code2'] = True
            else:
                o[f'code{c}'] = b.g4()
        else:
            o.setdefault('_unknown', []).append(c)
            break
    return o


DECODERS = {'loc': dec_loc, 'npc': dec_npc, 'obj': dec_obj, 'seq': dec_seq, 'spotanim': dec_spotanim,
            'flo': dec_flo, 'idk': dec_idk, 'varp': dec_varp, 'varbit': dec_varbit}
# seq/spotanim/flo/idk/varp/varbit are a single .dat with a leading count; loc/npc/obj have an .idx
SEQUENTIAL = {'seq': 'seq.dat', 'spotanim': 'spotanim.dat', 'flo': 'flo.dat', 'idk': 'idk.dat', 'varp': 'varp.dat',
              'varbit': 'varbit.dat'}


class Later:
    """Decoded view of the later cache."""

    def __init__(self, rev, d=None):
        self.rev = rev
        self.cache = Cache(rev, d)
        self._all = {}
        self._frames = None

    def all(self, kind):
        """[decoded dict or None] indexed by later id."""
        if kind in self._all:
            return self._all[kind]
        out = []
        if kind in SEQUENTIAL:
            dat = self.cache.jag('config').read(SEQUENTIAL[kind])
            b = Buf(dat)
            n = b.g2()
            for i in range(n):
                start = b.p
                o = DECODERS[kind](b)
                if o.get('_unknown'):
                    die(f'{kind} {i}: unknown opcode {o["_unknown"]} at {start}; the rev {self.rev} {kind} decoder is wrong')
                out.append(o)
            if b.left() != 0:
                die(f'{kind}: {b.left()} bytes left after {n} entries; the decoder is wrong')
        else:
            dat, offs, lens = self.cache.config(kind)
            for i, (off, ln) in enumerate(zip(offs, lens)):
                b = Buf(dat, off)
                o = DECODERS[kind](b)
                if o.get('_unknown') or b.p != off + ln:
                    die(f'{kind} {i}: decoder consumed {b.p - off} of {ln} bytes, unknown {o.get("_unknown")}')
                out.append(o)
        self._all[kind] = out
        return out

    def get(self, kind, i):
        a = self.all(kind)
        if i < 0 or i >= len(a):
            die(f'{kind} {i}: out of range (rev {self.rev} has {len(a)})')
        return a[i]

    # --- anims: a frame id -> the animset file holding it
    def frame_index(self):
        """{frame id: animset file}, from versionlist anim_index."""
        if self._frames is None:
            b = Buf(self.cache.jag('versionlist').read('anim_index'))
            self._frames = [b.g2() - 1 for _ in range(len(b.d) // 2)]
        return self._frames

    def animset(self, file):
        return self.cache.gz(2, file)

    def model(self, i):
        return self.cache.gz(1, i)

    # --- maps
    def land(self, mx, mz):
        e = self.cache.map_index().get((mx, mz))
        if not e:
            return None
        d = self.cache.gz(4, e[0])
        if d is None:
            return None
        b = Buf(d)
        tiles = {}
        for level in range(4):
            for x in range(64):
                for z in range(64):
                    t = {}
                    while True:
                        c = b.g1()
                        if c == 0:
                            break
                        if c == 1:
                            t['h'] = b.g1()
                            break
                        if c <= 49:
                            t['o'] = b.g1()
                            t['shape'] = (c - 2) >> 2
                            t['rot'] = (c - 2) & 3
                        elif c <= 81:
                            t['f'] = c - 49
                        else:
                            t['u'] = c - 81
                    if t:
                        tiles[(level, x, z)] = t
        return tiles

    def locs(self, mx, mz):
        """[(level, x, z, loc id, shape, angle)] or None"""
        e = self.cache.map_index().get((mx, mz))
        if not e:
            return None
        d = self.cache.gz(4, e[1])
        if d is None:
            return None
        b = Buf(d)
        out = []
        lid = -1
        while True:
            dl = b.gsmart()
            if dl == 0:
                break
            lid += dl
            pos = 0
            while True:
                dp = b.gsmart()
                if dp == 0:
                    break
                pos += dp - 1
                info = b.g1()
                out.append((pos >> 12, (pos >> 6) & 63, pos & 63, lid, info >> 2, info & 3))
        return out


# ---------------------------------------------------------------- inspect
def fmt(o):
    return json.dumps({k: v for k, v in o.items() if v not in ({}, [], None) and not k.startswith('_')}, sort_keys=True)


def parse_ids(spec):
    out = []
    for part in spec.split(','):
        if '-' in part:
            a, b = part.split('-')
            out.extend(range(int(a), int(b) + 1))
        else:
            out.append(int(part))
    return out


def cmd_list(later, a):
    kind = a.kind
    rx = re.compile(a.name, re.I) if a.name else None
    ids = set(parse_ids(a.ids)) if a.ids else None
    if kind in DECODERS:
        for i, o in enumerate(later.all(kind)):
            if ids is not None and i not in ids:
                continue
            name = o.get('name', '')
            if rx and not rx.search(name or ''):
                continue
            extra = ''
            if kind == 'loc':
                extra = ' '.join(f'op{k}={v}' for k, v in sorted(o['ops'].items()))
                if '+multi' in o:
                    extra += f' multi(varbit={o["+multi"]["varbit"]},varp={o["+multi"]["varp"]})'
                extra += f' models={[m for m, _ in o.get("models", [])]}'
            elif kind == 'npc':
                extra = f'lvl={o.get("vislevel", 0)} ' + ' '.join(f'op{k}={v}' for k, v in sorted(o['ops'].items()))
            elif kind == 'obj':
                extra = ' '.join(f'iop{k}={v}' for k, v in sorted(o['iops'].items()))
                if 'certtemplate' in o:
                    extra += f' cert-of={o.get("certlink")}'
            else:
                extra = fmt(o)
            print(f'{i}\t{name}\t{extra}')
    elif kind == 'map':
        for (mx, mz), (land, loc, mem) in sorted(later.cache.map_index().items()):
            ok = later.cache.raw(4, land) is not None and later.cache.raw(4, loc) is not None
            print(f'{mx} {mz}\tland={land} loc={loc} members={mem} present={"yes" if ok else "NO"}')
    elif kind == 'model':
        for i in range(later.cache.count(1)):
            if ids is not None and i not in ids:
                continue
            d = later.model(i)
            if d:
                print(f'{i}\t{len(d)} bytes')
    elif kind == 'animset':
        for i in range(later.cache.count(2)):
            d = later.animset(i)
            if d:
                print(f'{i}\t{len(d)} bytes\tframes={Buf(d).g2()}')
    elif kind in ('midi', 'jingle'):
        names = later.midi_names() if hasattr(later, 'midi_names') else {}
        for i in range(later.cache.count(3)):
            d = later.cache.gz(3, i)
            if d:
                print(f'{i}\t{len(d)} bytes\t{names.get(i, "")}')
    elif kind in ('sprite', 'media'):
        for name, info in sorted(list_sprites(later).items()):
            if rx and not rx.search(name):
                continue
            print(f'{name}\t{info}')
    elif kind == 'texture':
        for i, t in enumerate(read_textures(later)):
            print(f'{i}\t{t["w"]}x{t["h"]}')
    elif kind == 'interface':
        comps = read_interfaces(later)

        def texts_under(i, seen):
            out = []
            for k in comps.get(i, {}).get('children', []):
                if k in comps and k not in seen:
                    seen.add(k)
                    if comps[k].get('text'):
                        out.append(comps[k]['text'])
                    out.extend(texts_under(k, seen))
            return out
        for i, c in sorted(comps.items()):
            if c['layer'] != i:
                continue
            if ids is not None and i not in ids:
                continue
            texts = texts_under(i, {i})
            if rx and not any(rx.search(t) for t in texts):
                continue
            line = ' | '.join(t.replace('\n', '\\n') for t in texts[:6])
            print(f'{i}\t{line[:160]}')
    else:
        die(f'list: unknown kind {kind}')


def cmd_show(later, a):
    kind = a.kind
    if kind == 'map':
        return show_map(later, a)
    for i in a.ids:
        i = int(i)
        if kind in DECODERS:
            o = later.get(kind, i)
            print(f'[{kind} {i}]')
            for k, v in sorted(o.items()):
                if v in ({}, [], None) or k.startswith('_'):
                    continue
                if k == '+multi':
                    v = f'varbit={v["varbit"]} varp={v["varp"]} (opcode {77 if kind == "loc" else 106}; the 274 client cannot decode it)'
                print(f'  {k} = {v}')
            if '+multi' in o:
                names = later.all(kind)
                kids = {}
                for n, kid in enumerate(o['+multi']['children']):
                    kids.setdefault(kid, []).append(n)
                print(f'    {len(o["+multi"]["children"])} values, {len(kids)} distinct children (value list per child):')
                for kid, vals in kids.items():
                    nm = names[kid].get('name', '') if kid is not None else '(nothing)'
                    print(f'    child {kid} {nm!r}: values {compact(vals)}')
            if kind == 'npc':
                # attack/defend/death anims are server params, not in the npc config: list the seqs that use the
                # same animsets as its ready/walk anims, which is where the rest of its anims live
                fi = later.frame_index()
                files = set()
                for s in [o.get('readyanim'), o.get('walkanim')] + list(o.get('walkanims', [])):
                    if s is not None and s != 65535:
                        files.update(fi[f] for f in later.get('seq', s).get('frames', []) if 0 <= f < len(fi))
                rel = [sid for sid, s in enumerate(later.all('seq'))
                       if s.get('frames') and fi[s['frames'][0]] in files]
                print(f'  seqs on the same animsets {sorted(files)}: {rel}  (import the ones you need: import seq ...)')
        elif kind == 'model':
            d = later.model(i)
            if d is None:
                die(f'model {i}: not in the cache')
            print(f'[model {i}] {json.dumps(model_info(d))}')
        elif kind == 'animset':
            d = later.animset(i)
            print(f'[animset {i}] {json.dumps(animset_info(d))}')
        elif kind == 'interface':
            comps = read_interfaces(later)
            for cid, c in sorted(comps.items()):
                if c['layer'] == i:
                    print(json.dumps(c, sort_keys=True))
        else:
            die(f'show: unknown kind {kind}')


def compact(vals):
    """[1,2,3,7] -> '1-3,7'"""
    out, i = [], 0
    while i < len(vals):
        j = i
        while j + 1 < len(vals) and vals[j + 1] == vals[j] + 1:
            j += 1
        out.append(str(vals[i]) if i == j else f'{vals[i]}-{vals[j]}')
        i = j + 1
    return ','.join(out)


def parse_box(s):
    x1, z1, x2, z2 = (int(v) for v in s.split(','))
    return min(x1, x2), min(z1, z2), max(x1, x2), max(z1, z2)


def show_map(later, a):
    mx, mz = int(a.ids[0]), int(a.ids[1])
    locs = later.locs(mx, mz)
    land = later.land(mx, mz)
    if locs is None or land is None:
        die(f'map {mx},{mz}: not in the rev {later.rev} cache')
    box = parse_box(a.box) if a.box else (0, 0, 63, 63)
    lt = later.all('loc')
    sel = [l for l in locs if box[0] <= l[1] <= box[2] and box[1] <= l[2] <= box[3] and (a.level is None or l[0] == a.level)]
    if a.json:
        print(json.dumps([{'level': l[0], 'x': l[1], 'z': l[2], 'absx': mx * 64 + l[1], 'absz': mz * 64 + l[2], 'loc': l[3],
                           'shape': l[4], 'angle': l[5], 'name': lt[l[3]].get('name')} for l in sel]))
        return
    print(f'map {mx},{mz} (abs {mx * 64},{mz * 64} to {mx * 64 + 63},{mz * 64 + 63}): {len(land)} land tiles, {len(locs)} locs, {len(sel)} in box')
    if a.summary:
        cnt = {}
        for l in sel:
            cnt[l[3]] = cnt.get(l[3], 0) + 1
        for lid, n in sorted(cnt.items()):
            o = lt[lid]
            print(f'  loc {lid}\tx{n}\t{o.get("name", "")}\t' + ' '.join(f'op{k}={v}' for k, v in sorted(o['ops'].items()))
                  + (' multi' if '+multi' in o else ''))
        fl = {}
        for t in land.values():
            for k in ('o', 'u'):
                if k in t:
                    fl[(k, t[k])] = fl.get((k, t[k]), 0) + 1
        print('  floors (later flo id = number - 1): ' + ', '.join(f'{k}{v}x{n}' for (k, v), n in sorted(fl.items())))
        return
    for l in sorted(sel):
        o = lt[l[3]]
        print(f'  {l[0]} {l[1]} {l[2]} (abs {mx * 64 + l[1]},{mz * 64 + l[2]}): loc {l[3]} shape {l[4]} angle {l[5]}\t{o.get("name", "")}'
              + (' multi' if '+multi' in o else ''))


def cmd_find_loc(later, a):
    want = {int(i) for i in a.ids}
    for (mx, mz) in sorted(later.cache.map_index()):
        locs = later.locs(mx, mz)
        if not locs:
            continue
        for l in locs:
            if l[3] in want:
                print(f'loc {l[3]}\tmap {mx},{mz}\tlevel {l[0]} local {l[1]},{l[2]} abs {mx * 64 + l[1]},{mz * 64 + l[2]}\tshape {l[4]} angle {l[5]}')


# ---------------------------------------------------------------- models / anims: structure checks
def model_info(d):
    """Parse the 18-byte trailer the way the 274 client does and check the section sizes add up."""
    if len(d) < 18:
        return {'ok': False, 'why': 'shorter than the trailer'}
    b = Buf(d, len(d) - 18)
    nv, nf, nt = b.g2(), b.g2(), b.g1()
    has_type, pri, has_alpha, has_flab, has_vlab = b.g1(), b.g1(), b.g1(), b.g1(), b.g1()
    lx, ly, lz, lf = b.g2(), b.g2(), b.g2(), b.g2()
    size = nv + nf  # vertex flags + face orientation
    if pri == 255:
        size += nf
    if has_flab == 1:
        size += nf
    if has_type == 1:
        size += nf
    if has_vlab == 1:
        size += nv
    if has_alpha == 1:
        size += nf
    size += lf + nf * 2 + nt * 6 + lx + ly + lz + 18
    info = {'points': nv, 'faces': nf, 'textured': nt, 'ok': size == len(d), 'bytes': len(d)}
    if size != len(d):
        info['why'] = f'sections add to {size}, file is {len(d)}'
        return info
    # face colours / texture ids: with a render type bit 2 set the face colour is a texture id
    if has_type == 1:
        off = nv + nf
        if pri == 255:
            off += nf
        if has_flab == 1:
            off += nf
        types = d[off:off + nf]
        coff = nv + nf + (nf if pri == 255 else 0) + (nf if has_flab == 1 else 0) + nf + (nv if has_vlab == 1 else 0) + (nf if has_alpha == 1 else 0) + lf
        tex = set()
        for f in range(nf):
            if types[f] & 2:
                tex.add((d[coff + f * 2] << 8) | d[coff + f * 2 + 1])
        info['textures'] = sorted(tex)
    return info


def animset_info(d):
    b = Buf(d, len(d) - 8)
    head, t1, t2, dl = b.g2(), b.g2(), b.g2(), b.g2()
    h = Buf(d)
    n = h.g2()
    base = Buf(d, head + 2 + t1 + t2 + dl)
    bn = base.g1()
    types = [base.g1() for _ in range(bn)]
    for _ in range(bn):
        c = base.g1()
        base.p += c
    ids = []
    t1p = head + 2
    for _ in range(n):
        ids.append(h.g2())
        gc = h.g1()
        t1p += gc
    ok = base.p == len(d) - 8 and h.p == head + 2 and t1p == head + 2 + t1
    return {'frames': ids, 'base_groups': bn, 'ok': ok, 'bytes': len(d), 'max_group_type': max(types) if types else 0}


# ---------------------------------------------------------------- interfaces (274 layout; rev 377 decodes with it)
def read_interfaces(later):
    """{component id: dict}.  The 274 IfType layout; the decoder must consume the archive exactly."""
    if getattr(later, '_ifs', None) is not None:
        return later._ifs
    b = Buf(later.cache.jag('interface').read('data'))
    b.g2()
    layer = -1
    out = {}
    graphics = set()
    while b.left() > 0:
        cid = b.g2()
        if cid == 65535:
            layer = b.g2()
            cid = b.g2()
        c = {'id': cid, 'layer': layer}
        t = c['type'] = b.g1()
        bt = c['button'] = b.g1()
        c['clientcode'] = b.g2()
        c['width'], c['height'] = b.g2(), b.g2()
        alpha = b.g1()
        if alpha:
            c['alpha'] = alpha
        if b.g1():
            c['overlayer'] = b.g1()
        comps = [(b.g1(), b.g2()) for _ in range(b.g1())]
        scripts = [[b.g2() for _ in range(b.g2())] for _ in range(b.g1())]
        if comps:
            # CS1: script i is true when comparator i (1 =, 2 <, 3 >, 4 !=; ours as in IfType.ts) holds against value i
            c['comparators'] = comps
            c['scripts'] = scripts
        elif scripts:
            c['scripts'] = scripts
        if t == 0:
            c['scroll'] = b.g2()
            c['hide'] = b.g1()
            c['children'] = []
            c['childxy'] = []
            for _ in range(b.g2()):
                c['children'].append(b.g2())
                c['childxy'].append((b.g2(), b.g2()))
        if t == 1:
            b.p += 3
        if t == 2:
            c['draggable'], c['interactable'], c['usable'], c['swappable'] = b.g1(), b.g1(), b.g1(), b.g1()
            c['marginx'], c['marginy'] = b.g1(), b.g1()
            for _ in range(20):
                if b.g1() == 1:
                    b.g2()
                    b.g2()
                    g = b.gjstr()
                    if g:
                        graphics.add(g)
            c['iops'] = [b.gjstr() for _ in range(5)]
        if t == 3:
            c['fill'] = b.g1()
        if t in (1, 4):
            c['center'], c['font'], c['shadowed'] = b.g1(), b.g1(), b.g1()
        if t == 4:
            c['text'] = b.gjstr()
            c['text2'] = b.gjstr()
        if t in (1, 3, 4):
            c['colour'] = b.g4()
        if t in (3, 4):
            c['activecolour'], c['overcolour'], c['activeovercolour'] = b.g4(), b.g4(), b.g4()
        if t == 5:
            c['graphic'] = b.gjstr()
            c['graphic2'] = b.gjstr()
            graphics.update(x for x in (c['graphic'], c['graphic2']) if x)
        if t == 6:
            for k in ('model', 'model2', 'anim', 'anim2'):
                v = b.g1()
                c[k] = ((v - 1) << 8) + b.g1() if v else None
            c['zoom'], c['xan'], c['yan'] = b.g2(), b.g2(), b.g2()
        if t == 7:
            b.p += 3
            b.g4()
            b.g2()
            b.g2()
            b.g1()
            c['iops'] = [b.gjstr() for _ in range(5)]
        if bt == 2 or t == 2:
            c['targetverb'] = b.gjstr()
            b.gjstr()
            b.g2()
        if t == 8:
            # rev 377 adds type 8 (a hover text box, e.g. the skill tab's xp tooltips); the 274 client has no type 8
            c['text'] = b.gjstr()
        if bt in (1, 4, 5, 6):
            c['buttontext'] = b.gjstr()
        if t > 8:
            die(f'interface {cid}: component type {t} is not in the 274 layout; extend read_interfaces')
        out[cid] = c
    later._ifs = out
    later._if_graphics = graphics
    return out


# ---------------------------------------------------------------- sprites (media.jag)
KNOWN_SPRITES = ['invback', 'chatback', 'mapback', 'backbase1', 'backbase2', 'backhmid1', 'backhmid2', 'backleft1',
                 'backleft2', 'backright1', 'backright2', 'backtop1', 'backtop2', 'backvmid1', 'backvmid2', 'backvmid3',
                 'backhmid3', 'redstone1', 'redstone2', 'redstone3', 'sideicons', 'sideicons2', 'compass', 'mapedge',
                 'mapscene', 'mapfunction', 'hitmarks', 'headicons', 'headicons_pk', 'headicons_prayer',
                 'headicons_hint', 'overlay_multiway', 'mapmarker', 'cross', 'mapdots', 'scrollbar', 'mod_icons',
                 'staticons', 'staticons2', 'miscgraphics', 'miscgraphics2', 'miscgraphics3', 'combaticons',
                 'combaticons2', 'combaticons3', 'combatboxes', 'magicon', 'magicoff', 'magicon2', 'magicoff2',
                 'prayeron', 'prayeroff', 'prayerglow', 'leftarrow', 'rightarrow', 'steelborder', 'steelborder2',
                 'wornicons', 'tradebacking', 'number_button', 'keys', 'key', 'button_brown', 'button_red',
                 'gnomeball_buttons', 'sworddecor', 'titlebox', 'titlebutton', 'runes', 'logo', 'chest',
                 'coins', 'tex_brown', 'tex_red', 'leftarrow_small', 'rightarrow_small', 'blackmark', 'button_brown_big',
                 'headicons_hint', 'mapmarker', 'staticons', 'skillicons', 'shopicons', 'clanchat', 'tabs']


def sprite_names(later):
    """{hash: name} for every media.jag file whose name we can recover (our names, interface refs, known list)."""
    if getattr(later, '_sprite_names', None) is not None:
        return later._sprite_names
    names = set(KNOWN_SPRITES)
    try:
        read_interfaces(later)
        names.update(g.split(',')[0] for g in later._if_graphics)
    except SystemExit:
        pass
    jag = later.cache.jag('media')
    out = {}
    for n in names:
        h = jag_hash(n + '.dat')
        if h in jag.files:
            out[h] = n
    later._sprite_names = out
    return out


def sprite_read(later, name):
    """(tile w, tile h, palette, [(xoff, yoff, w, h, pixels row-major)])"""
    jag = later.cache.jag('media')
    dat, idx = jag.read(name + '.dat'), jag.read('index.dat')
    if dat is None:
        die(f'sprite {name}: not in the rev {later.rev} media archive (list sprite shows the names)')
    d = Buf(dat)
    i = Buf(idx, d.g2())
    cw, ch = i.g2(), i.g2()
    n = i.g1()
    pal = [0xff00ff] + [i.g3() for _ in range(n - 1)]
    frames = []
    while d.left() > 0:
        xo, yo, w, h, order = i.g1(), i.g1(), i.g2(), i.g2(), i.g1()
        raw = d.d[d.p:d.p + w * h]
        d.p += w * h
        if order == 1:
            px = bytearray(w * h)
            for x in range(w):
                for y in range(h):
                    px[y * w + x] = raw[x * h + y]
            raw = bytes(px)
        frames.append((xo, yo, w, h, raw))
    return cw, ch, pal, frames


def list_sprites(later):
    jag = later.cache.jag('media')
    names = sprite_names(later)
    out = {}
    for h in jag.files:
        if h == jag_hash('index.dat'):
            continue
        n = names.get(h)
        if n is None:
            out[f'#{h:08x}'] = 'name unknown'
            continue
        cw, ch, _, fr = sprite_read(later, n)
        out[n] = f'{len(fr)} frame(s), tile {cw}x{ch}'
    return out


def png_write(path, w, h, rgb):
    """rgb: bytes of w*h*3"""
    raw = b''.join(b'\x00' + rgb[y * w * 3:(y + 1) * w * 3] for y in range(h))

    def chunk(t, d):
        c = t + d
        return struct.pack('>I', len(d)) + c + struct.pack('>I', zlib.crc32(c) & 0xffffffff)
    with open(path, 'wb') as f:
        f.write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
                + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))


def png_read(path):
    """(w, h, rgb bytes) for 8-bit non-interlaced RGB/RGBA/palette PNGs (what our sprites/ holds); alpha 0 -> ff00ff"""
    d = open(path, 'rb').read()
    if d[:8] != b'\x89PNG\r\n\x1a\n':
        die(f'{path}: not a PNG')
    p, idat, pal = 8, b'', None
    while p < len(d):
        n = struct.unpack_from('>I', d, p)[0]
        t, body = d[p + 4:p + 8], d[p + 8:p + 8 + n]
        if t == b'IHDR':
            w, h, bd, ct, _, _, il = struct.unpack('>IIBBBBB', body)
        elif t == b'PLTE':
            pal = body
        elif t == b'IDAT':
            idat += body
        p += 12 + n
    if bd != 8 or il or ct not in (2, 3, 6):
        die(f'{path}: unsupported PNG (bit depth {bd}, colour type {ct}, interlace {il})')
    bpp = {2: 3, 3: 1, 6: 4}[ct]
    raw = zlib.decompress(idat)
    stride = w * bpp
    rows, prev, q = [], bytearray(stride), 0
    for _ in range(h):
        f = raw[q]
        line = bytearray(raw[q + 1:q + 1 + stride])
        q += 1 + stride
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + ((a + b) >> 1)) & 255
            elif f == 4:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(line)
        prev = line
    out = bytearray()
    for line in rows:
        for x in range(w):
            if ct == 3:
                out += pal[line[x] * 3:line[x] * 3 + 3]
            elif ct == 2:
                out += line[x * 3:x * 3 + 3]
            else:
                out += line[x * 4:x * 4 + 3] if line[x * 4 + 3] else b'\xff\x00\xff'
    return w, h, bytes(out)


def read_textures(later):
    jag = later.cache.jag('textures')
    out = []
    for i in range(256):
        d = jag.read(f'{i}.dat')
        if d is None:
            break
        out.append({'w': 128, 'h': 128, 'bytes': len(d), 'data': d})
    return out


# ---------------------------------------------------------------- colours: loc recol source is rgb15 (LocConfig.ts)
def _hsl24to16(h, s, l):
    if l > 243:
        s >>= 4
    elif l > 217:
        s >>= 3
    elif l > 192:
        s >>= 2
    elif l > 179:
        s >>= 1
    return (((h & 0xff) >> 2) << 10) + ((s >> 5) << 7) + (l >> 1)


def rgb15_to_hsl16(rgb):
    """ColorConversion.rgb15toHsl16, float for float."""
    r, g, b = ((rgb >> 10) & 31) / 31.0, ((rgb >> 5) & 31) / 31.0, (rgb & 31) / 31.0
    mn, mx = min(r, g, b), max(r, g, b)
    hn = sn = 0.0
    ln = (mn + mx) / 2.0
    if mn != mx:
        sn = (mx - mn) / (mx + mn) if ln < 0.5 else (mx - mn) / (2.0 - mx - mn)
        if r == mx:
            hn = (g - b) / (mx - mn)
        elif g == mx:
            hn = (b - r) / (mx - mn) + 2.0
        else:
            hn = (r - g) / (mx - mn) + 4.0
    hn /= 6.0

    def trunc(v):
        return int(v)  # JS `| 0` truncates toward zero
    h, s, l = trunc(hn * 256.0), trunc(sn * 256.0), trunc(ln * 256.0)
    s = max(0, min(255, s))
    l = max(0, min(255, l))
    return _hsl24to16(h, s, l)


_HSL_INV = None


def hsl16_to_rgb15(hsl):
    """(rgb15, exact) such that LocConfig's rgb15->hsl16 gives back hsl (or the nearest one when none does)."""
    global _HSL_INV
    if _HSL_INV is None:
        _HSL_INV = {}
        for rgb in range(32768):
            _HSL_INV.setdefault(rgb15_to_hsl16(rgb) & 0xffff, rgb)
    if hsl in _HSL_INV:
        return _HSL_INV[hsl], True

    def dist(a):
        ha, sa, la = a >> 10, (a >> 7) & 7, a & 127
        hb, sb, lb = hsl >> 10, (hsl >> 7) & 7, hsl & 127
        dh = min(abs(ha - hb), 64 - abs(ha - hb))
        return dh * dh * 4 + (sa - sb) ** 2 * 16 + (la - lb) ** 2
    best = min(_HSL_INV, key=dist)
    return _HSL_INV[best], False


# ---------------------------------------------------------------- our content checkout
class Pack:
    """pack/<kind>.pack: id=name lines.  Additions are appended; existing lines are never rewritten."""

    def __init__(self, path):
        self.path = path
        self.by_name, self.by_id = {}, {}
        self.added = []
        if os.path.exists(path):
            with open(path, encoding='utf-8') as f:
                for line in f:
                    m = re.match(r'^(\d+)=(.*)$', line.rstrip('\n'))
                    if m:
                        i, n = int(m.group(1)), m.group(2)
                        self.by_id[i] = n
                        self.by_name[n] = i

    def max(self):
        return max(self.by_id) + 1 if self.by_id else 0

    def add(self, name, want=None):
        if name in self.by_name:
            return self.by_name[name]
        i = want if want is not None and want not in self.by_id else self.max()
        cap = ID_CAPS.get(os.path.basename(self.path)[:-5])
        if cap is not None and i >= cap:
            die(f'{self.path}: {name} would get id {i}, but the 274 protocol carries at most {cap} ids of this kind '
                f'({ID_CAP_WHY[os.path.basename(self.path)[:-5]]})')
        self.by_id[i] = name
        self.by_name[name] = i
        self.added.append((i, name))
        return i

    def save(self):
        if not self.added:
            return
        with open(self.path, 'rb') as f:
            ends_nl = f.read().endswith(b'\n')
        with open(self.path, 'a', encoding='utf-8') as f:
            if not ends_nl:
                f.write('\n')
            for i, n in sorted(self.added):
                f.write(f'{i}={n}\n')
        self.added = []


# hard limits of the rev 274 client/protocol on our ids (the client API is frozen)
ID_CAPS = {'npc': 2048, 'anim': 65536, 'model': 65536, 'obj': 65536 - 512, 'loc': 65536, 'seq': 65536, 'flo': 255}
ID_CAP_WHY = {'npc': 'NPC_INFO sends the npc type in 11 bits: Client.ts NpcType.list(buf.gBit(11))',
              'anim': 'frame ids are g2', 'model': 'model ids are g2', 'obj': 'seq replaceheld sends obj id + 512 in g2',
              'loc': 'loc ids are g2', 'seq': 'seq ids are g2', 'flo': 'a .jm2 floor is one byte'}

PACK_KINDS = ('loc', 'npc', 'obj', 'seq', 'spotanim', 'flo', 'idk', 'model', 'anim', 'animset', 'midi', 'map')


class Content:
    def __init__(self, d, rev):
        if not os.path.isdir(os.path.join(d, 'pack')) or not os.path.isdir(os.path.join(d, 'scripts')):
            die(f'{d} is not a content checkout (no pack/ and scripts/)')
        self.dir = d
        self.rev = rev
        self.packs = {}

    def pack(self, kind):
        if kind not in self.packs:
            self.packs[kind] = Pack(os.path.join(self.dir, 'pack', f'{kind}.pack'))
        return self.packs[kind]

    def path(self, *parts):
        p = os.path.join(self.dir, *parts)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        return p

    def cfg_path(self, kind, name):
        return self.path('scripts', '_import', f'r{self.rev}', 'configs', kind, f'{name}.{kind}')

    def model_path(self, name):
        return self.path('models', '_import', f'r{self.rev}', f'{name}.ob2')

    def anim_path(self, name):
        return self.path('models', '_import', f'r{self.rev}', f'{name}.anim')

    def meta_path(self, name):
        return self.path('scripts', '_import', f'r{self.rev}', 'meta', f'{name}.json')

    def save(self):
        for p in self.packs.values():
            p.save()


# ---------------------------------------------------------------- the importer
LOC_SUFFIX = {0: '_1', 1: '_2', 2: '_3', 3: '_4', 4: '_q', 9: '_5', 5: '_w', 6: '_r', 7: '_e', 8: '_t', 10: '',
              11: '_9', 22: '_0', 12: '_a', 13: '_s', 14: '_d', 15: '_f', 16: '_g', 17: '_h', 18: '_z', 19: '_x',
              20: '_c', 21: '_v'}
IDK_TYPES = ['man_hair', 'man_jaw', 'man_torso', 'man_arms', 'man_hands', 'man_legs', 'man_feet', 'woman_hair',
             'woman_jaw', 'woman_torso', 'woman_arms', 'woman_hands', 'woman_legs', 'woman_feet']
FORCEAPPROACH = {14: 'north', 13: 'east', 11: 'south', 7: 'west'}
OURS_DEFAULT = os.path.join(os.environ.get('RSARMY_HOME', os.path.expanduser('~/rsarmy')), 'server/engine/data/pack')  # main checkout: RSARMY_HOME, else ~/rsarmy
CONFIG_KINDS = ('loc', 'npc', 'obj', 'seq', 'spotanim', 'flo', 'idk')
PREFIX = {'loc': 'loc', 'npc': 'npc', 'obj': 'obj', 'seq': 'seq', 'spotanim': 'spot', 'flo': 'flo', 'idk': 'idk'}


def yn(v):
    return 'yes' if v else 'no'


def strip(o):
    return {k: v for k, v in o.items() if not k.startswith('_')}


class Importer:
    def __init__(self, later, content, ours_dir=None, reuse=True, force=False, multi='child0'):
        self.later = later
        self.c = content
        self.rev = later.rev
        self.force = force
        self.multi_mode = multi
        self.done = {}
        self.log = []      # (action, kind, later id, our name, note)
        self.warnings = []
        self.notes = []    # reuse despite cosmetic differences
        self.ours = None
        d = ours_dir or OURS_DEFAULT
        if reuse:
            if os.path.exists(os.path.join(d, 'main_file_cache.dat')):
                self.ours = Later(274, d)
            else:
                die(f'no built 274 cache at {d} to decide reuse; pass --ours <data/pack dir>, or --no-reuse to import '
                    f'everything (only then do names differ from other owners\' imports of the same ids)')
        self._tex_count = None

    def warn(self, msg):
        self.warnings.append(msg)
        warn(msg)

    def name(self, kind, i):
        return f'{PREFIX[kind]}{self.rev}_{i}'

    # --- reuse: a later id that is the same thing as our 274 config with that id keeps our id (and our scripts).
    # "The same thing" = equal on the identity fields below; other differences (a desc's capitals, recolours,
    # lighting) are cosmetic later edits, logged, and our 274 version wins.
    IDENTITY = {'loc': ('name', 'models', 'ops', 'width', 'length', 'blockwalk', 'blockrange', 'active', 'anim', '+multi'),
                'npc': ('name', 'models', 'ops', 'size', '+multi'),
                'obj': ('name', 'model', 'iops', 'ops', 'stackable', 'certlink', 'certtemplate', 'manwear', 'womanwear'),
                'seq': ('frames', 'iframes', 'walkmerge', 'replaceheldleft', 'replaceheldright'),
                'spotanim': ('model', 'anim'), 'idk': ('type', 'models', 'heads'),
                'flo': ('colour', 'texture', 'overlay', 'occlude')}

    def reusable(self, kind, i):
        if self.ours is None:
            return None
        ours = self.ours.all(kind)
        if i >= len(ours) or i not in self.c.pack(kind).by_id:
            return None
        a, b = strip(ours[i]), strip(self.later.get(kind, i))
        if any(a.get(k) != b.get(k) for k in self.IDENTITY[kind]):
            return None
        diff = sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k) and not (kind == 'seq' and k == 'delays'))
        if diff:
            self.notes.append(f'{kind} {i}: reused our {self.c.pack(kind).by_id[i]}; rev {self.rev} differs only in {", ".join(diff)}')
        return self.c.pack(kind).by_id.get(i)

    def begin(self, kind, i):
        """(our name, True if the caller must write the config)"""
        key = (kind, i)
        if key in self.done:
            return self.done[key], False
        r = self.reusable(kind, i)
        if r is not None:
            self.done[key] = r
            self.log.append(('reuse', kind, i, r, ''))
            return r, False
        n = self.name(kind, i)
        self.done[key] = n
        exists = n in self.c.pack(kind).by_name and os.path.exists(self.c.cfg_path(kind, n))
        if exists and not self.force:
            self.log.append(('have', kind, i, n, ''))
            return n, False
        self.c.pack(kind).add(n)
        self.log.append(('import', kind, i, n, self.later.get(kind, i).get('name', '') or ''))
        return n, True

    def write_cfg(self, kind, i, n, lines):
        o = self.later.get(kind, i)
        head = [f'[{n}]', f'// imported from rev {self.rev} {kind} {i}' + (f' "{o["name"]}"' if o.get('name') else '')
                + ' by bots/tools/cache_import.py']
        with open(self.c.cfg_path(kind, n), 'w', encoding='utf-8') as f:
            f.write('\n'.join(head + lines) + '\n')

    # --- models
    def tex_count(self):
        if self._tex_count is None:
            self._tex_count = self.c.pack('texture').max() if os.path.exists(os.path.join(self.c.dir, 'pack', 'texture.pack')) else 50
        return self._tex_count

    def model_check(self, mid, d, who):
        if d is None:
            die(f'{who}: model {mid} is not in the rev {self.rev} cache')
        info = model_info(d)
        if not info['ok']:
            die(f'{who}: model {mid} does not parse in the 274 layout ({info.get("why")}); not importable')
        bad = [t for t in info.get('textures', []) if t >= self.tex_count()]
        if bad:
            die(f'{who}: model {mid} uses texture(s) {bad}; our client has {self.tex_count()} textures')
        return info

    def model(self, mid, who):
        """A model referenced by an npc/obj/idk/spotanim: reuse ours when byte-identical, else import."""
        key = ('model', mid)
        if key in self.done:
            return self.done[key]
        d = self.later.model(mid)
        self.model_check(mid, d, who)
        mp = self.c.pack('model')
        if self.ours is not None and mid in mp.by_id and self.ours.model(mid) == d:
            self.done[key] = mp.by_id[mid]
            return mp.by_id[mid]
        n = f'mdl{self.rev}_{mid}'
        self.write_model(n, d)
        self.done[key] = n
        return n

    def write_model(self, n, d):
        p = self.c.model_path(n)
        if n not in self.c.pack('model').by_name or not os.path.exists(p) or self.force:
            with open(p, 'wb') as f:
                f.write(d)
            self.c.pack('model').add(n)

    # --- anims
    def frame(self, f, who):
        key = ('frame', f)
        if key in self.done:
            return self.done[key]
        ap = self.c.pack('anim')
        if self.ours is not None:
            ofi = self.ours.frame_index()
            if f < len(ofi) and ofi[f] >= 0 and ap.by_id.get(f) == f'anim_{f}':
                self.done[key] = f'anim_{f}'
                return self.done[key]
        lfi = self.later.frame_index()
        if f >= len(lfi) or lfi[f] < 0:
            die(f'{who}: frame {f} is in no rev {self.rev} animset')
        self.animset(lfi[f], who)
        return self.done[key]

    def animset(self, file, who):
        key = ('animset', file)
        if key in self.done:
            return
        self.done[key] = True
        d = self.later.animset(file)
        if d is None:
            die(f'{who}: animset {file} is not in the rev {self.rev} cache')
        info = animset_info(d)
        if not info['ok']:
            die(f'{who}: animset {file} does not parse in the 274 layout')
        ap = self.c.pack('anim')
        n = f'animset{self.rev}_{file}'
        out = bytearray(d)
        # header: g2 count, then per frame g2 id + g1 group count
        p = 2
        for fid in info['frames']:
            fname = f'anim_{fid}'
            if ap.by_name.get(fname) is not None and ap.by_name[fname] != fid:
                fname = f'anim{self.rev}_{fid}'
            if fname in ap.by_name:
                our = ap.by_name[fname]
            elif fid not in ap.by_id:
                our = ap.add(fname, fid)
            else:
                # the later frame id is one of our 274 frames (a re-exported animset): give it a fresh id
                fname = f'anim{self.rev}_{fid}'
                our = ap.add(fname)
            out[p:p + 2] = struct.pack('>H', our)
            p += 3
            self.done[('frame', fid)] = fname
        if our > 65535:
            die('frame ids overflow')
        if n not in self.c.pack('animset').by_name or self.force or not os.path.exists(self.c.anim_path(n)):
            with open(self.c.anim_path(n), 'wb') as f:
                f.write(bytes(out))
            self.c.pack('animset').add(n)
            self.log.append(('import', 'animset', file, n, f'{len(info["frames"])} frames'))

    # --- configs
    def seq(self, i, who=None):
        if i is None or i == 65535:
            return None
        n, write = self.begin('seq', i)
        if not write:
            return n
        o = self.later.get('seq', i)
        L = []
        for k, f in enumerate(o.get('frames', []), 1):
            L.append(f'frame{k}={self.frame(f, f"seq {i}")}')
        for k, f in enumerate(o.get('iframes', []), 1):
            if f is not None:
                L.append(f'iframe{k}={self.frame(f, f"seq {i}")}')
        for k, dl in enumerate(o.get('delays', []), 1):
            L.append(f'delay{k}={dl}')
        if 'loops' in o and o['loops'] != 65535:
            L.append(f'loops={o["loops"]}')
        if 'walkmerge' in o:
            L.append('walkmerge=' + ','.join(f'label_{x}' for x in o['walkmerge']))
        if o.get('reachforward'):
            L.append('reachforward=yes')
        if 'priority' in o:
            L.append(f'priority={o["priority"]}')
        for k in ('replaceheldleft', 'replaceheldright'):
            if k in o:
                v = o[k]
                if v == 0:
                    L.append(f'{k}=hide')
                elif v >= 512 and v != 65535:
                    L.append(f'{k}={self.obj(v - 512)}')
                elif v != 65535:
                    self.warn(f'seq {i}: {k}={v} is not an obj; dropped')
        if 'maxloops' in o:
            L.append(f'maxloops={o["maxloops"]}')
        for k, names in (('preanim_move', ('delaymove', 'delayanim', 'merge')), ('postanim_move', ('delaymove', 'abortanim', 'merge')),
                         ('duplicatebehaviour', ('0', 'reset', 'reset_loop'))):
            if k in o:
                if o[k] < len(names):
                    L.append(f'{k}={names[o[k]]}')
                else:
                    self.warn(f'seq {i}: {k}={o[k]} has no 274 name; dropped')
        if '+code12' in o:
            self.warn(f'seq {i}: opcode 12 ({o["+code12"]}) is unknown to the 274 client; dropped')
        self.write_cfg('seq', i, n, L)
        return n

    def recol(self, kind, i, o, L, rgb15=False):
        for k, (s, d) in enumerate(o.get('recol', []), 1):
            if rgb15:
                rs, es = hsl16_to_rgb15(s)
                rd, ed = hsl16_to_rgb15(d)
                if not (es and ed):
                    self.warn(f'{kind} {i}: recol {s}->{d} has no exact rgb15 source value; nearest used')
                s, d = rs, rd
            L.append(f'recol{k}s={s}')
            L.append(f'recol{k}d={d}')

    def ops(self, o, L, key='ops', prefix='op'):
        for k, v in sorted(o.get(key, {}).items()):
            if k > 5:
                continue
            L.append(f'{prefix}{k}={v}')

    def loc(self, i, multi_children=True):
        n, write = self.begin('loc', i)
        o = self.later.get('loc', i)
        if '+multi' in o and multi_children:
            for k in o['+multi']['children']:
                if k is not None:
                    self.loc(k)
        if not write:
            return n
        L = []
        for k in ('name', 'desc'):
            if k in o:
                L.append(f'{k}={o[k]}')
        # our source names a loc's models <base><shape suffix> (LocConfig.ts LocShapeSuffix), so every imported loc
        # gets its own base name = the loc's name; extra shape-10 models (opcode 5 lists) become model2=<base>_m2...
        models = o.get('models', [])
        if models:
            seen = set()
            extra = []
            for mid, shape in models:
                if shape not in LOC_SUFFIX:
                    die(f'loc {i}: model shape {shape} is unknown')
                d = self.later.model(mid)
                self.model_check(mid, d, f'loc {i}')
                if shape in seen:
                    if shape != 10:
                        self.warn(f'loc {i}: second model for shape {shape} dropped (the client uses the first)')
                        continue
                    base = f'{n}_m{len(extra) + 2}'
                    self.write_model(base, d)
                    extra.append(base)
                    continue
                seen.add(shape)
                self.write_model(n + LOC_SUFFIX[shape], d)
            L.append(f'model={n}')
            L.extend(f'model{k}={b}' for k, b in enumerate(extra, 2))
        for k in ('width', 'length', 'wallwidth', 'ambient', 'contrast', 'resizex', 'resizey', 'resizez', 'offsetx', 'offsety', 'offsetz'):
            if k in o:
                L.append(f'{k}={o[k]}')
        if o.get('blockwalk') is False:
            L.append('blockwalk=no')
        if o.get('blockrange') is False:
            L.append('blockrange=no')
        if 'active' in o:
            L.append(f'active={yn(o["active"])}')
        for k in ('hillskew', 'sharelight', 'occlude', 'mirror', 'forcedecor', 'breakroutefinding'):
            if o.get(k):
                L.append(f'{k}=yes')
        if o.get('shadow') is False:
            L.append('shadow=no')
        if 'raiseobject' in o:
            L.append(f'raiseobject={yn(o["raiseobject"])}')
        if 'anim' in o:
            L.append(f'anim={self.seq(o["anim"])}')
        self.ops(o, L)
        for k, lim in (('mapfunction', self.sprite_frames('mapfunction')), ('mapscene', self.sprite_frames('mapscene'))):
            if k in o:
                if lim is not None and o[k] >= lim:
                    self.warn(f'loc {i}: {k}={o[k]} but our client has {lim} {k} icons; dropped (import the icon to use it)')
                else:
                    L.append(f'{k}={o[k]}')
        if 'forceapproach' in o:
            v = o['forceapproach']
            if v in FORCEAPPROACH:
                L.append(f'forceapproach={FORCEAPPROACH[v]}')
            elif v != 15:
                self.warn(f'loc {i}: forceapproach flags {v:04b} cannot be written in our source (one side only); dropped')
        self.recol('loc', i, o, L, rgb15=True)
        if '+multi' in o:
            m = o['+multi']
            L.append(f'// rev {self.rev} multiloc (opcode 77, the 274 client cannot decode it): varbit={m["varbit"]} varp={m["varp"]}')
            L.append('// children by value: ' + ' '.join(f'{v}={self.done.get(("loc", k), "-") if k is not None else "-"}'
                                                       for v, k in enumerate(m['children'])))
        self.write_cfg('loc', i, n, L)
        return n

    def sprite_frames(self, name):
        """how many frames our content's sprite sheet has (sprites/<name>.png cut by meta/<name>.opt)"""
        path = os.path.join(self.c.dir, 'sprites', f'{name}.png')
        if not os.path.exists(path):
            return None
        with open(path, 'rb') as f:
            w, h = struct.unpack('>II', f.read(24)[16:24])
        opt = os.path.join(self.c.dir, 'sprites', 'meta', f'{name}.opt')
        tw, th = (int(v) for v in open(opt).read().split()[0].split('x')) if os.path.exists(opt) else (w, h)
        return (w // tw) * (h // th)

    def npc(self, i, multi_children=True):
        n, write = self.begin('npc', i)
        o = self.later.get('npc', i)
        if '+multi' in o and multi_children:
            for k in o['+multi']['children']:
                if k is not None:
                    self.npc(k)
        if not write:
            return n
        L = []
        for k in ('name', 'desc'):
            if k in o:
                L.append(f'{k}={o[k]}')
        for k, m in enumerate(o.get('models', []), 1):
            L.append(f'model{k}={self.model(m, f"npc {i}")}')
        for k, m in enumerate(o.get('heads', []), 1):
            L.append(f'head{k}={self.model(m, f"npc {i}")}')
        for k in ('size', 'resizex', 'resizey', 'resizez', 'resizeh', 'resizev', 'ambient', 'contrast', 'headicon', 'turnspeed'):
            if k in o:
                L.append(f'{k}={o[k]}')
        if 'readyanim' in o:
            s = self.seq(o['readyanim'])
            if s:
                L.append(f'readyanim={s}')
        if 'walkanims' in o:
            w = [self.seq(x) for x in o['walkanims']]
            if all(w):
                L.append('walkanim=' + ','.join(w))
            elif w[0]:
                self.warn(f'npc {i}: walkanims {o["walkanims"]} has an empty entry; only the walk anim kept')
                L.append(f'walkanim={w[0]}')
        elif 'walkanim' in o:
            s = self.seq(o['walkanim'])
            if s:
                L.append(f'walkanim={s}')
        self.ops(o, L)
        self.recol('npc', i, o, L)
        if o.get('minimap') is False:
            L.append('minimap=no')
        if 'vislevel' in o:
            L.append(f'vislevel={o["vislevel"]}')
        if o.get('alwaysontop'):
            L.append('alwaysontop=yes')
        if '+active' in o:
            self.warn(f'npc {i}: opcode 107 (not clickable) is unknown to the 274 client; dropped')
        if '+multi' in o:
            m = o['+multi']
            L.append(f'// rev {self.rev} multinpc (opcode 106, the 274 client cannot decode it): varbit={m["varbit"]} varp={m["varp"]}')
            L.append('// children by value: ' + ' '.join(f'{v}={self.done.get(("npc", k), "-") if k is not None else "-"}'
                                                       for v, k in enumerate(m['children'])))
        L.append('// server-side stats (hitpoints, attack, ..., params) are not in any client cache: add them by hand')
        self.write_cfg('npc', i, n, L)
        return n

    def obj(self, i):
        o = self.later.get('obj', i)
        if 'certtemplate' in o and 'certlink' in o:
            base = self.obj(o['certlink'])
            cert = f'cert_{base}'
            self.c.pack('obj').add(cert)
            self.done[('obj', i)] = cert
            return cert
        n, write = self.begin('obj', i)
        if not write:
            return n
        L = []
        for k in ('name', 'desc'):
            if k in o:
                L.append(f'{k}={o[k]}')
        if 'model' in o:
            L.append(f'model={self.model(o["model"], f"obj {i}")}')
        for k in ('2dzoom', '2dxan', '2dyan', '2dzan', '2dxof', '2dyof', 'cost', 'resizex', 'resizey', 'resizez', 'ambient', 'contrast'):
            if k in o:
                L.append(f'{k}={o[k]}')
        if 'code10' in o:
            L.append(f'code10={self.seq(o["code10"])}')
        if o.get('stackable'):
            L.append('stackable=yes')
        if o.get('members'):
            L.append('members=yes')
        for k in ('manwear', 'womanwear'):
            if k in o:
                L.append(f'{k}={self.model(o[k][0], f"obj {i}")},{o[k][1]}')
        for k in ('manwear2', 'womanwear2', 'manwear3', 'womanwear3', 'manhead', 'womanhead', 'manhead2', 'womanhead2'):
            if k in o and o[k] != 65535:
                L.append(f'{k}={self.model(o[k], f"obj {i}")}')
        self.ops(o, L)
        self.ops(o, L, 'iops', 'iop')
        self.recol('obj', i, o, L)
        for k, (oi, cnt) in sorted(o.get('count', {}).items()):
            if oi:
                L.append(f'count{k}={self.obj(oi)},{cnt}')
        if 'certlink' in o and 'certtemplate' not in o:
            pass
        if '+team' in o:
            self.warn(f'obj {i}: team={o["+team"]} (opcode 115) is unknown to the 274 client; dropped')
        L.append('// server-side fields (weight, wearpos, tradeable, params) are not in any client cache: add them by hand')
        self.write_cfg('obj', i, n, L)
        # a later cert of this obj gets our auto-generated cert_<name>
        return n

    def spotanim(self, i):
        n, write = self.begin('spotanim', i)
        if not write:
            return n
        o = self.later.get('spotanim', i)
        L = []
        if 'model' in o:
            L.append(f'model={self.model(o["model"], f"spotanim {i}")}')
        if 'anim' in o:
            s = self.seq(o['anim'])
            if s:
                L.append(f'anim={s}')
        for k in ('resizeh', 'resizev', 'angle', 'ambient', 'contrast'):
            if k in o:
                L.append(f'{k}={o[k]}')
        for k in sorted(o.get('recol_s', {})):
            L.append(f'recol{k}s={o["recol_s"][k]}')
            L.append(f'recol{k}d={o["recol_d"].get(k, 0)}')
        self.write_cfg('spotanim', i, n, L)
        return n

    def idk(self, i):
        n, write = self.begin('idk', i)
        if not write:
            return n
        o = self.later.get('idk', i)
        L = []
        if 'type' in o:
            L.append(f'type={IDK_TYPES[o["type"]]}')
        for k, m in enumerate(o.get('models', []), 1):
            L.append(f'model{k}={self.model(m, f"idk {i}")}')
        for k in sorted(o.get('heads', {})):
            if o['heads'][k] != 65535:
                L.append(f'head{k}={self.model(o["heads"][k], f"idk {i}")}')
        if o.get('disable'):
            L.append('disable=yes')
        for k in sorted(o.get('recol_s', {})):
            L.append(f'recol{k}s={o["recol_s"][k]}')
            L.append(f'recol{k}d={o["recol_d"].get(k, 0)}')
        self.write_cfg('idk', i, n, L)
        return n

    def flo(self, i):
        n, write = self.begin('flo', i)
        if not write:
            return n
        o = self.later.get('flo', i)
        L = []
        if 'colour' in o:
            L.append(f'colour=0x{o["colour"]:06X}')
        if 'texture' in o:
            tp = self.c.pack('texture')
            if o['texture'] not in tp.by_id:
                die(f'flo {i}: texture {o["texture"]} is not one of our {tp.max()} textures')
            L.append(f'texture={tp.by_id[o["texture"]]}')
        if o.get('overlay'):
            L.append('overlay=yes')
        if o.get('occlude') is False:
            L.append('occlude=no')
        if '+mapcolour' in o:
            self.warn(f'flo {i}: minimap colour 0x{o["+mapcolour"]:06X} (opcode 7) is unknown to the 274 client; dropped')
        self.write_cfg('flo', i, n, L)
        return n

    def midi(self, i, jingle=False, name=None):
        d = self.later.cache.gz(3, i)
        if d is None:
            die(f'midi {i}: not in the rev {self.rev} cache')
        if not d.startswith(b'MThd'):
            die(f'midi {i}: not a MIDI file')
        n = name or f'midi{self.rev}_{i}'
        mp = self.c.pack('midi')
        folder = 'jingles' if jingle else 'songs'
        p = self.c.path(folder, f'{n}.mid')
        with open(p, 'wb') as f:
            f.write(d)
        mp.add(n)
        self.log.append(('import', 'midi', i, n, f'{folder}/, {len(d)} bytes'))
        return n

    def sprite(self, lname, name=None, frames=None, append_to=None):
        cw, ch, pal, fr = sprite_read(self.later, lname)
        sel = list(range(len(fr))) if frames is None else frames
        n = name or f'{lname}{self.rev}'
        old = []  # our existing tiles (append mode), each a cw*ch*3 rgb block
        if append_to:
            n = append_to
            path = os.path.join(self.c.dir, 'sprites', f'{n}.png')
            if not os.path.exists(path):
                die(f'--append-to: {path} does not exist')
            ow, oh, orgb = png_read(path)
            opt = os.path.join(self.c.dir, 'sprites', 'meta', f'{n}.opt')
            tw, th = (int(v) for v in open(opt).read().split()[0].split('x')) if os.path.exists(opt) else (ow, oh)
            if (tw, th) != (cw, ch):
                die(f'--append-to {n}: our tiles are {tw}x{th}, the later sheet\'s are {cw}x{ch}')
            for ty in range(oh // th):
                for tx in range(ow // tw):
                    old.append(b''.join(orgb[((ty * th + y) * ow + tx * tw) * 3:((ty * th + y) * ow + tx * tw + tw) * 3] for y in range(th)))
            if sel and sel[0] != len(old):
                self.warn(f'{n}: we have {len(old)} frames, the first appended is later frame {sel[0]}: '
                          f'indexes will not match the later cache (configs that use them need renumbering)')
        w, h = cw * (len(old) + len(sel)), ch
        rgb = bytearray(b'\xff\x00\xff' * (w * h))
        for t, tile in enumerate(old):
            for y in range(ch):
                q = (y * w + t * cw) * 3
                rgb[q:q + cw * 3] = tile[y * cw * 3:(y + 1) * cw * 3]
        for t, fi in enumerate(sel, len(old)):
            if fi >= len(fr):
                die(f'sprite {lname}: frame {fi} out of range ({len(fr)})')
            xo, yo, fw, fh, px = fr[fi]
            for y in range(fh):
                for x in range(fw):
                    c = px[y * fw + x]
                    if c == 0:
                        continue
                    v = pal[c]
                    if v == 0xff00ff:
                        v = 0xfe00fe
                    q = ((yo + y) * w + t * cw + xo + x) * 3
                    rgb[q:q + 3] = bytes(((v >> 16) & 255, (v >> 8) & 255, v & 255))
        png_write(self.c.path('sprites', f'{n}.png'), w, h, bytes(rgb))
        if len(sel) + len(old) > 1:
            with open(self.c.path('sprites', 'meta', f'{n}.opt'), 'w') as f:
                f.write(f'{cw}x{ch}\n')
        with open(self.c.meta_path(f'sprite_{n}'), 'w') as f:
            json.dump({'sprite': n, 'later': lname, 'frames': sel, 'tile': [cw, ch], 'rev': self.rev,
                       'appended_at': len(old) if append_to else None}, f, sort_keys=True)
            f.write('\n')
        self.log.append(('import', 'sprite', lname, n, f'frames {sel} -> sprites/{n}.png ({cw}x{ch} tiles)'))
        return n

    # --- maps
    def floor(self, raw):
        """raw map value (flo id + 1) -> our raw value"""
        key = ('floraw', raw)
        if key not in self.done:
            n = self.flo(raw - 1)
            self.done[key] = self.c.pack('flo').by_name[n] + 1
            if self.done[key] > 255 - 81:
                die(f'flo {n}: our id {self.done[key] - 1} is too high for an underlay (the land opcode is underlay + 81 in one byte, max 173)')
        return self.done[key]

    def place_loc(self, lid):
        """the loc id to write into a map for a later loc placement (multilocs: their value-0 child by default)"""
        o = self.later.get('loc', lid)
        if '+multi' in o and self.multi_mode == 'child0':
            kid = o['+multi']['children'][0]
            self.loc(lid)
            if kid is None:
                return None, lid
            return self.c.pack('loc').by_name[self.loc(kid)], lid
        return self.c.pack('loc').by_name[self.loc(lid)], None

    def map_square(self, mx, mz, force=False):
        land = self.later.land(mx, mz)
        locs = self.later.locs(mx, mz)
        if land is None or locs is None:
            die(f'map {mx},{mz}: not in the rev {self.rev} cache')
        path = os.path.join(self.c.dir, 'maps', f'm{mx}_{mz}.jm2')
        keep = []
        if os.path.exists(path):
            if not force:
                die(f'{path} exists (our 274 square); pass --force to replace its terrain and locs')
            with open(path, encoding='utf-8') as f:
                sec = None
                for line in f:
                    line = line.rstrip('\n')
                    if line.startswith('===='):
                        sec = line
                    elif sec in ('==== NPC ====', '==== OBJ ====') and line:
                        keep.append((sec, line))
        out = ['==== MAP ====']
        hz = 0
        for level in range(4):
            for x in range(64):
                for z in range(64):
                    t = land.get((level, x, z))
                    if not t:
                        continue
                    tok = []
                    if 'h' in t:
                        if t['h'] == 0:
                            hz += 1
                        else:
                            tok.append(f'h{t["h"]}')
                    if 'o' in t:
                        o = self.floor(t['o'])
                        tok.append(f'o{o}' if t['shape'] == 0 and t['rot'] == 0 else f'o{o};{t["shape"]};{t["rot"]}')
                    if 'f' in t:
                        tok.append(f'f{t["f"]}')
                    if 'u' in t:
                        tok.append(f'u{self.floor(t["u"])}')
                    if tok:
                        out.append(f'{level} {x} {z}: ' + ' '.join(tok))
        if hz:
            self.warn(f'map {mx},{mz}: {hz} tiles have an explicit height 0, which our .jm2 cannot say (they get perlin height)')
        out.append('==== LOC ====')
        placed = []
        rows = []
        for (level, x, z, lid, shape, angle) in locs:
            our, parent = self.place_loc(lid)
            if parent is not None:
                placed.append({'level': level, 'x': x, 'z': z, 'shape': shape, 'angle': angle, 'parent': lid,
                               'parent_name': self.done[('loc', lid)], 'placed': None if our is None else self.c.pack('loc').by_id[our]})
            if our is None:
                continue
            rows.append((level, x, z, our, shape, angle))
        for level, x, z, our, shape, angle in sorted(rows):
            out.append(f'{level} {x} {z}: ' + loc_tail(our, shape, angle))
        for sec in ('==== NPC ====', '==== OBJ ===='):
            lines = [l for s, l in keep if s == sec]
            if lines or sec == '==== NPC ====' or True:
                out.append(sec)
                out.extend(lines)
        with open(self.c.path('maps', f'm{mx}_{mz}.jm2'), 'w', encoding='utf-8') as f:
            f.write('\n'.join(out) + '\n')
        mp = self.c.pack('map')
        mp.add(f'm{mx}_{mz}')
        mp.add(f'l{mx}_{mz}')
        meta = {'square': [mx, mz], 'rev': self.rev, 'tiles': len(land), 'locs': len(rows),
                'kept_our_spawns': len(keep), 'multiloc_placements': placed}
        with open(self.c.meta_path(f'map_{mx}_{mz}'), 'w') as f:
            json.dump(meta, f, indent=1, sort_keys=True)
            f.write('\n')
        self.log.append(('import', 'map', f'{mx},{mz}', f'maps/m{mx}_{mz}.jm2',
                         f'{len(land)} tiles, {len(rows)} locs, {len(placed)} multiloc placements, kept {len(keep)} of our spawn lines'))


def loc_tail(our, shape, angle):
    if angle:
        return f'{our} {shape} {angle}'
    if shape != 10:
        return f'{our} {shape}'
    return f'{our}'


# ---------------------------------------------------------------- the mapping file (derived; regenerate after merges)
NAME_RE = re.compile(r'^(loc|npc|obj|seq|spot|flo|idk|mdl|animset|midi)(\d+)_(\d+)$')
PACK_OF = {'loc': 'loc', 'npc': 'npc', 'obj': 'obj', 'seq': 'seq', 'spot': 'spotanim', 'flo': 'flo', 'idk': 'idk',
           'mdl': 'model', 'animset': 'animset', 'midi': 'midi'}


def reindex(later, content):
    """scripts/_import/import-map.json: every imported asset (later id -> our name + id), the multiloc/multinpc
    child tables, and the map squares.  It is derived from pack/*.pack names and the meta files, so after a merge
    conflict just run `cache_import.py reindex --into <dir>`."""
    rev = later.rev
    out = {'about': 'generated by bots/tools/cache_import.py reindex; do not hand-edit, do not merge by hand',
           'source': {'rev': rev, 'openrs2_id': SOURCES.get(rev)}}
    for short, kind in PACK_OF.items():
        p = content.pack(kind)
        sect = {}
        for name, i in p.by_name.items():
            m = NAME_RE.match(name)
            if m and m.group(1) == short and int(m.group(2)) == rev:
                lid = int(m.group(3))
                e = {'name': name, 'id': i}
                if kind in CONFIG_KINDS:
                    ln = later.get(kind, lid).get('name')
                    if ln:
                        e['later_name'] = ln
                sect[str(lid)] = e
        if sect:
            out[kind] = dict(sorted(sect.items(), key=lambda kv: int(kv[0])))
    vb = later.all('varbit')
    for kind in ('loc', 'npc'):
        multi = {}
        for lid, e in out.get(kind, {}).items():
            o = later.get(kind, int(lid))
            if '+multi' not in o:
                continue
            m = o['+multi']
            kids = []
            for v, k in enumerate(m['children']):
                ours = out.get(kind, {}).get(str(k)) if k is not None else None
                kids.append({'value': v, 'later': k, 'name': ours['name'] if ours else None, 'id': ours['id'] if ours else None})
            ent = {'parent': e['name'], 'parent_id': e['id'], 'varbit': m['varbit'], 'varp': m['varp'], 'children': kids}
            if m['varbit'] is not None and m['varbit'] < len(vb):
                b = vb[m['varbit']]
                ent['varbit_def'] = {'basevar': b.get('basevar'), 'startbit': b.get('startbit'), 'endbit': b.get('endbit')}
            multi[lid] = ent
        if multi:
            out[f'multi{kind}'] = multi
    meta = os.path.join(content.dir, 'scripts', '_import', f'r{rev}', 'meta')
    if os.path.isdir(meta):
        maps = {}
        for f in sorted(os.listdir(meta)):
            if f.startswith('map_') and f.endswith('.json'):
                with open(os.path.join(meta, f)) as fh:
                    maps[f[4:-5]] = json.load(fh)
        if maps:
            out['maps'] = maps
        boxes = {}
        for f in sorted(os.listdir(meta)):
            if f.startswith('box_') and f.endswith('.json'):
                with open(os.path.join(meta, f)) as fh:
                    boxes[f[4:-5]] = json.load(fh)
        if boxes:
            out['boxes'] = boxes
        sprites = {}
        for f in sorted(os.listdir(meta)):
            if f.startswith('sprite_') and f.endswith('.json'):
                with open(os.path.join(meta, f)) as fh:
                    e = json.load(fh)
                sprites[e['sprite']] = e
        if sprites:
            out['sprite'] = sprites
    p = content.path('scripts', '_import', 'import-map.json')
    with open(p, 'w') as f:
        json.dump(out, f, indent=1)
        f.write('\n')
    return p


# ---------------------------------------------------------------- loc boxes onto our squares
def box_locs(imp, mx, mz, box, level, apply, to=None, terrain=False):
    """The locs (and with terrain=True the land tiles) in a tile box of a later square, with our ids.
    to=(tmx, tmz, dx, dz) moves them onto our square tmx,tmz at local (x + dx, z + dz); default: same place.
    apply=True writes them into our .jm2, replacing what our square has inside the (moved) box on the box's levels
    (every level unless --level)."""
    later = imp.later
    locs = later.locs(mx, mz)
    land = later.land(mx, mz) if terrain else None
    if locs is None:
        die(f'map {mx},{mz}: not in the rev {later.rev} cache')
    tmx, tmz, dx, dz = to if to else (mx, mz, 0, 0)
    if not (0 <= box[0] + dx and box[2] + dx <= 63 and 0 <= box[1] + dz and box[3] + dz <= 63):
        die(f'the box {box} moved by ({dx},{dz}) leaves square {tmx},{tmz} (local tiles 0-63)')
    levels = set(range(4)) if level is None else {level}
    inbox = lambda x, z: box[0] <= x <= box[2] and box[1] <= z <= box[3]
    sel = [l for l in locs if inbox(l[1], l[2]) and l[0] in levels]
    rows = []
    for (lv, x, z, lid, shape, angle) in sel:
        our, parent = imp.place_loc(lid)
        rows.append({'level': lv, 'x': x + dx, 'z': z + dz, 'absx': tmx * 64 + x + dx, 'absz': tmz * 64 + z + dz,
                     'later_square': [mx, mz], 'later_x': x, 'later_z': z, 'later': lid,
                     'later_name': later.get('loc', lid).get('name'), 'shape': shape, 'angle': angle,
                     'id': our, 'name': None if our is None else imp.c.pack('loc').by_id[our],
                     'multi_parent': None if parent is None else imp.done[('loc', parent)]})
    tiles = {}
    if terrain:
        for lv in levels:
            for x in range(box[0], box[2] + 1):
                for z in range(box[1], box[3] + 1):
                    t = land.get((lv, x, z))
                    tok = []
                    if t:
                        if t.get('h'):
                            tok.append(f'h{t["h"]}')
                        if 'o' in t:
                            o = imp.floor(t['o'])
                            tok.append(f'o{o}' if t['shape'] == 0 and t['rot'] == 0 else f'o{o};{t["shape"]};{t["rot"]}')
                        if 'f' in t:
                            tok.append(f'f{t["f"]}')
                        if 'u' in t:
                            tok.append(f'u{imp.floor(t["u"])}')
                    tiles[(lv, x + dx, z + dz)] = ' '.join(tok)
    if apply:
        path = os.path.join(imp.c.dir, 'maps', f'm{tmx}_{tmz}.jm2')
        if not os.path.exists(path):
            die(f'--apply: {path} does not exist (use import map for a whole new square)')
        with open(path, encoding='utf-8') as f:
            lines = f.read().split('\n')
        tbox = (box[0] + dx, box[1] + dz, box[2] + dx, box[3] + dz)
        out, sec, dropped, replaced = [], None, 0, 0
        for line in lines:
            if line.startswith('===='):
                if sec == '==== LOC ====':
                    out.extend(f'{r["level"]} {r["x"]} {r["z"]}: ' + loc_tail(r['id'], r['shape'], r['angle'])
                               for r in rows if r['id'] is not None)
                if sec == '==== MAP ====' and terrain:
                    out.extend(f'{lv} {x} {z}: {tok}' for (lv, x, z), tok in tiles.items() if tok)
                sec = line
                out.append(line)
                continue
            if line and sec in ('==== LOC ====', '==== MAP ===='):
                lv, x, z = (int(v) for v in line.split(':')[0].split())
                if lv in levels and tbox[0] <= x <= tbox[2] and tbox[1] <= z <= tbox[3]:
                    if sec == '==== LOC ====':
                        dropped += 1
                        continue
                    if terrain:
                        replaced += 1
                        continue
            out.append(line)
        # a square whose LOC section is the last one (no NPC/OBJ after it): the rows go at the end
        if sec == '==== LOC ====':
            out.extend(f'{r["level"]} {r["x"]} {r["z"]}: ' + loc_tail(r['id'], r['shape'], r['angle'])
                       for r in rows if r['id'] is not None)
        with open(path, 'w', encoding='utf-8') as f:
            f.write(sort_jm2('\n'.join(out)))
        with open(imp.c.meta_path(f'box_{tmx}_{tmz}_from_{mx}_{mz}_{box[0]}_{box[1]}'), 'w') as f:
            json.dump({'target': [tmx, tmz], 'target_box': list(tbox), 'source': [mx, mz], 'box': list(box),
                       'levels': sorted(levels), 'terrain': terrain, 'rev': imp.rev,
                       'locs': len([r for r in rows if r['id'] is not None]),
                       'multiloc_placements': [r for r in rows if r['multi_parent']]}, f, indent=1, sort_keys=True)
            f.write('\n')
        imp.log.append(('apply', 'map', f'{mx},{mz}', f'maps/m{tmx}_{tmz}.jm2',
                        f'box {box} -> local {tbox}: replaced {dropped} of our locs with {len([r for r in rows if r["id"] is not None])}'
                        + (f', {replaced} of our land tiles with {len([t for t in tiles.values() if t])}' if terrain else '')))
    return rows


def sort_jm2(text):
    secs, cur = [], None
    for line in text.split('\n'):
        if line.startswith('===='):
            cur = [line, []]
            secs.append(cur)
        elif line and cur is not None:
            cur[1].append(line)

    def key(l):
        a = l.split(':')[0].split()
        return (int(a[0]), int(a[1]), int(a[2]))
    out = []
    for name, lines in secs:
        out.append(name)
        out.extend(sorted(lines, key=key) if name in ('==== LOC ====', '==== MAP ====') else lines)
    return '\n'.join(out) + '\n'


# ---------------------------------------------------------------- verify: does everything we imported parse?
def cmd_verify(later, content):
    """Re-reads every imported model/animset file and checks each imported config references existing pack names."""
    bad = 0
    mdir = os.path.join(content.dir, 'models', '_import', f'r{later.rev}')
    n_m = n_a = 0
    if os.path.isdir(mdir):
        for f in sorted(os.listdir(mdir)):
            with open(os.path.join(mdir, f), 'rb') as fh:
                d = fh.read()
            if f.endswith('.ob2'):
                n_m += 1
                if not model_info(d)['ok']:
                    print(f'BAD model {f}')
                    bad += 1
                if f[:-4] not in content.pack('model').by_name:
                    print(f'BAD model {f}: no model.pack line')
                    bad += 1
            elif f.endswith('.anim'):
                n_a += 1
                info = animset_info(d)
                ap = content.pack('anim')
                if not info['ok']:
                    print(f'BAD animset {f}')
                    bad += 1
                for fid in info['frames']:
                    if fid not in ap.by_id:
                        print(f'BAD animset {f}: frame id {fid} has no anim.pack line')
                        bad += 1
    for kind in PACK_KINDS:
        path = os.path.join(content.dir, 'pack', f'{kind}.pack')
        if not os.path.exists(path):
            continue
        ids, names, junk = set(), set(), 0
        for line in open(path, encoding='utf-8'):
            m = re.match(r'^(\d+)=(.*)$', line.rstrip('\n'))
            if not m:
                junk += line.strip() != ''
                continue
            i, n = int(m.group(1)), m.group(2)
            if i in ids or n in names:
                print(f'BAD pack/{kind}.pack: id {i} or name {n} appears twice (a bad merge: see resolve-merge)')
                bad += 1
            ids.add(i)
            names.add(n)
        if junk:
            print(f'BAD pack/{kind}.pack: {junk} lines that are not id=name (merge conflict markers?)')
            bad += 1
        if kind in ID_CAPS and ids and max(ids) >= ID_CAPS[kind]:
            print(f'BAD pack/{kind}.pack: id {max(ids)} is past the 274 limit {ID_CAPS[kind]} ({ID_CAP_WHY[kind]})')
            bad += 1
    print(f'verify: {n_m} models, {n_a} animsets, the pack files checked; {bad} problems')
    return bad


# ---------------------------------------------------------------- rebase-ids: replay a branch's imports on top of another
def git_show(d, ref, path):
    r = subprocess.run(['git', '-C', d, 'show', f'{ref}:{path}'], capture_output=True)
    return r.stdout.decode('utf-8') if r.returncode == 0 else None


def parse_pack_text(t):
    out = {}
    for line in (t or '').split('\n'):
        m = re.match(r'^(\d+)=(.*)$', line)
        if m:
            out[int(m.group(1))] = m.group(2)
    return out


def cmd_rebase(later, content, onto):
    """Run in the INCOMING branch's checkout (clean tree), before merging it into <onto>.

    For every pack the branch added lines to (since its merge base with <onto>), rewrite pack/<kind>.pack as
    <onto>'s file plus this branch's additions, keeping an addition's id when <onto> has it free and moving it to
    the next free id otherwise.  Names that both sides added keep <onto>'s id.  Map squares (.jm2) on this branch
    are rewritten for moved loc/npc/obj/flo ids, and imported .anim headers for moved frame ids.  Afterwards
    `git merge` into <onto> conflicts only on files that are now supersets: resolve every pack/*.pack and the
    import map with the branch's side, then run `cache_import.py reindex`."""
    d = content.dir
    r = subprocess.run(['git', '-C', d, 'merge-base', 'HEAD', onto], capture_output=True, text=True)
    if r.returncode != 0:
        die(f'no merge base between HEAD and {onto}')
    base = r.stdout.strip()
    moved = {}
    for kind in sorted(os.listdir(os.path.join(d, 'pack'))):
        if not kind.endswith('.pack'):
            continue
        kind = kind[:-5]
        rel = f'pack/{kind}.pack'
        mine = parse_pack_text(open(os.path.join(d, rel), encoding='utf-8').read())
        b = parse_pack_text(git_show(d, base, rel))
        o = parse_pack_text(git_show(d, onto, rel))
        added = {i: n for i, n in mine.items() if b.get(i) != n}
        if not added or kind == 'interface':
            continue
        o_by_name = {n: i for i, n in o.items()}
        new = dict(o)
        nxt = max(list(o) + list(mine) + [-1]) + 1
        mv = {}
        for i, n in sorted(added.items()):
            if n in o_by_name:
                j = o_by_name[n]
            elif i not in new:
                j = i
            else:
                j = nxt
                nxt += 1
            new[j] = n
            if kind in ID_CAPS and j >= ID_CAPS[kind]:
                die(f'rebase-ids: {kind} {n} would move to id {j}, past the 274 limit {ID_CAPS[kind]} ({ID_CAP_WHY[kind]}); '
                    f'drop imports on one side first')
            if j != i:
                mv[i] = j
        with open(os.path.join(d, rel), 'w', encoding='utf-8') as f:
            for i in sorted(new):
                f.write(f'{i}={new[i]}\n')
        if mv:
            moved[kind] = mv
            print(f'{kind}: {len(added)} added lines, {len(mv)} moved: ' + ', '.join(f'{a}->{b}' for a, b in sorted(mv.items())[:12])
                  + (' ...' if len(mv) > 12 else ''))
        else:
            print(f'{kind}: {len(added)} added lines, none moved')
    # maps this branch touched
    r = subprocess.run(['git', '-C', d, 'diff', '--name-only', base, 'HEAD', '--', 'maps'], capture_output=True, text=True)
    for rel in r.stdout.split():
        if not rel.endswith('.jm2') or not os.path.exists(os.path.join(d, rel)):
            continue
        rewrite_jm2(os.path.join(d, rel), moved)
    if 'anim' in moved:
        for root, _, files in os.walk(os.path.join(d, 'models', '_import')):
            for f in files:
                if f.endswith('.anim'):
                    p = os.path.join(root, f)
                    data = bytearray(open(p, 'rb').read())
                    n = struct.unpack_from('>H', data, 0)[0]
                    for k in range(n):
                        fid = struct.unpack_from('>H', data, 2 + 3 * k)[0]
                        if fid in moved['anim']:
                            struct.pack_into('>H', data, 2 + 3 * k, moved['anim'][fid])
                    open(p, 'wb').write(bytes(data))
    for kind in ('model', 'animset', 'midi', 'seq', 'spotanim', 'idk', 'varp', 'varbit'):
        pass  # referenced by name only: nothing else to rewrite
    print('rebase-ids: done; review `git diff`, commit, then merge (see docs/factions/CACHE-IMPORT.md)')


def cmd_resolve_merge(content, theirs):
    """Run in the TARGET checkout while `git merge <theirs>` is in progress (or right after it), where <theirs> is
    a branch that ran rebase-ids onto this target's tip.  Every pack/*.pack that <theirs> changed is a superset of
    ours, so take it whole (conflicted or auto-merged: git's line merge can duplicate pack lines); the generated
    import map is rebuilt by reindex.  Packs only we changed keep git's merge."""
    d = content.dir
    base = subprocess.run(['git', '-C', d, 'merge-base', 'HEAD', theirs], capture_output=True, text=True).stdout.strip()
    if not base:
        die(f'no merge base between HEAD and {theirs}')
    changed = subprocess.run(['git', '-C', d, 'diff', '--name-only', base, theirs, '--', 'pack'],
                             capture_output=True, text=True).stdout.split()
    for rel in changed:
        if rel.endswith('.pack') and not rel.endswith('interface.pack'):
            subprocess.run(['git', '-C', d, 'checkout', theirs, '--', rel], check=True)
            print(f'{rel}: taken from {theirs}')
    imap = 'scripts/_import/import-map.json'
    if os.path.exists(os.path.join(d, imap)):
        subprocess.run(['git', '-C', d, 'checkout', theirs, '--', imap], capture_output=True)


def rewrite_jm2(path, moved):
    loc, npc, obj, flo = (moved.get(k, {}) for k in ('loc', 'npc', 'obj', 'flo'))
    if not (loc or npc or obj or flo):
        return
    out, sec, n = [], None, 0
    for line in open(path, encoding='utf-8').read().split('\n'):
        if line.startswith('===='):
            sec = line
            out.append(line)
            continue
        if not line:
            out.append(line)
            continue
        head, data = line.split(': ', 1)
        parts = data.split(' ')
        if sec == '==== LOC ====' and int(parts[0]) in loc:
            parts[0] = str(loc[int(parts[0])])
            n += 1
        elif sec == '==== NPC ====' and int(parts[0]) in npc:
            parts[0] = str(npc[int(parts[0])])
            n += 1
        elif sec == '==== OBJ ====' and int(parts[0]) in obj:
            parts[0] = str(obj[int(parts[0])])
            n += 1
        elif sec == '==== MAP ====' and flo:
            # raw values are flo id + 1
            for k, t in enumerate(parts):
                if t[0] in 'ou':
                    v = t[1:].split(';')
                    raw = int(v[0])
                    if raw - 1 in flo:
                        v[0] = str(flo[raw - 1] + 1)
                        parts[k] = t[0] + ';'.join(v)
                        n += 1
        out.append(f'{head}: ' + ' '.join(parts))
    open(path, 'w', encoding='utf-8').write('\n'.join(out))
    print(f'{path}: {n} ids rewritten')


# ---------------------------------------------------------------- main
def print_log(imp):
    counts = {}
    for act, kind, lid, ours, note in imp.log:
        counts[(act, kind)] = counts.get((act, kind), 0) + 1
        if act != 'reuse' or len(imp.log) < 60:
            print(f'{act:7} {kind:8} {lid!s:>8} -> {ours}' + (f'  ({note})' if note else ''))
    for n in imp.notes:
        print(f'note: {n}')
    print('summary: ' + ', '.join(f'{a} {k} x{n}' for (a, k), n in sorted(counts.items())))
    if imp.warnings:
        print(f'{len(imp.warnings)} warning(s), listed above on stderr')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--rev', type=int, default=DEFAULT_REV)
    sub = ap.add_subparsers(dest='cmd', required=True)
    sub.add_parser('fetch')
    p = sub.add_parser('list')
    p.add_argument('kind')
    p.add_argument('--name')
    p.add_argument('--ids')
    p = sub.add_parser('show')
    p.add_argument('kind')
    p.add_argument('ids', nargs='+')
    p.add_argument('--box')
    p.add_argument('--level', type=int)
    p.add_argument('--summary', action='store_true')
    p.add_argument('--json', action='store_true')
    p = sub.add_parser('find-loc')
    p.add_argument('ids', nargs='+')
    p = sub.add_parser('import')
    p.add_argument('kind', help='obj loc npc seq spotanim idk flo model map box sprite midi jingle (locs = box)')
    p.add_argument('ids', nargs='+', help='later ids; map/box: <mx> <mz>; sprite: <later sprite name>')
    p.add_argument('--into', required=True, help='content checkout, e.g. ~/rsarmy/wt/content-<ws>')
    p.add_argument('--name', help='our name (sprite, midi, model only)')
    p.add_argument('--frames', help='sprite: frame indexes to take, e.g. 0,3-5')
    p.add_argument('--append-to', help='sprite: append the frames to our sheet of this name (mapscene, mapfunction) '
                                       'so later indexes stay valid; the sheet is rewritten as one row')
    p.add_argument('--box', help='locs: x1,z1,x2,z2 local tiles in the later square')
    p.add_argument('--level', type=int)
    p.add_argument('--apply', action='store_true', help='box: write them into our existing square, replacing what is in the box')
    p.add_argument('--to', help='box: TMX,TMZ,DX,DZ = put the box on our square TMX,TMZ at local (x+DX, z+DZ)')
    p.add_argument('--terrain', action='store_true', help='box: also take the land tiles (heights, floors, flags)')
    p.add_argument('--json', action='store_true')
    p.add_argument('--force', action='store_true', help='rewrite files that exist (map: replace our square)')
    p.add_argument('--no-reuse', action='store_true', help='import even when our 274 asset with that id is identical')
    p.add_argument('--multi', choices=('child0', 'parent'), default='child0',
                   help='maps: place a multiloc as its value-0 child (what a fresh 377 client shows) or as the parent')
    p.add_argument('--ours', help=f'built 274 cache to compare against for reuse (default {OURS_DEFAULT})')
    p = sub.add_parser('reindex')
    p.add_argument('--into', required=True)
    p = sub.add_parser('verify')
    p.add_argument('--into', required=True)
    p = sub.add_parser('resolve-merge')
    p.add_argument('--into', required=True)
    p.add_argument('--theirs', required=True, help='the rebased branch being merged in')
    p = sub.add_parser('rebase-ids')
    p.add_argument('--into', required=True)
    p.add_argument('--onto', required=True, help='git ref the branch will merge into, e.g. rsarmy')
    a = ap.parse_args()
    if a.cmd == 'fetch':
        return fetch(a.rev)
    later = Later(a.rev)
    if a.cmd == 'list':
        cmd_list(later, a)
    elif a.cmd == 'show':
        cmd_show(later, a)
    elif a.cmd == 'find-loc':
        cmd_find_loc(later, a)
    elif a.cmd == 'reindex':
        print(reindex(later, Content(a.into, a.rev)))
    elif a.cmd == 'verify':
        sys.exit(1 if cmd_verify(later, Content(a.into, a.rev)) else 0)
    elif a.cmd == 'resolve-merge':
        cmd_resolve_merge(Content(a.into, a.rev), a.theirs)
        print(reindex(later, Content(a.into, a.rev)))
        sys.exit(1 if cmd_verify(later, Content(a.into, a.rev)) else 0)
    elif a.cmd == 'rebase-ids':
        cmd_rebase(later, Content(a.into, a.rev), a.onto)
        reindex(later, Content(a.into, a.rev))
    elif a.cmd == 'import':
        c = Content(a.into, a.rev)
        imp = Importer(later, c, a.ours, reuse=not a.no_reuse, force=a.force, multi=a.multi)
        k = a.kind
        if k in ('map', 'locs', 'box'):
            mx, mz = int(a.ids[0]), int(a.ids[1])
            if k == 'map':
                imp.map_square(mx, mz, a.force)
            else:
                to = tuple(int(v) for v in a.to.split(',')) if a.to else None
                if to is not None and len(to) != 4:
                    die('--to takes TMX,TMZ,DX,DZ')
                rows = box_locs(imp, mx, mz, parse_box(a.box) if a.box else (0, 0, 63, 63), a.level, a.apply, to, a.terrain)
                if a.json:
                    print(json.dumps(rows, indent=1))
                else:
                    print(f'// {len(rows)} locs from rev {a.rev} square {mx},{mz}; .jm2 LOC lines (our ids, target square coords):')
                    for r in rows:
                        if r['id'] is not None:
                            print(f'{r["level"]} {r["x"]} {r["z"]}: {loc_tail(r["id"], r["shape"], r["angle"])}'
                                  f'\t// {r["name"]} = later {r["later"]} {r["later_name"] or ""}'
                                  + (f' (multiloc {r["multi_parent"]}, value-0 child)' if r['multi_parent'] else ''))
        elif k == 'sprite':
            imp.sprite(a.ids[0], a.name, parse_ids(a.frames) if a.frames else None, a.append_to)
        elif k in ('midi', 'jingle'):
            for i in a.ids:
                imp.midi(int(i), k == 'jingle', a.name)
        elif k == 'model':
            for i in a.ids:
                d = later.model(int(i))
                imp.model_check(int(i), d, 'import model')
                n = a.name or f'mdl{a.rev}_{i}'
                imp.write_model(n, d)
                imp.log.append(('import', 'model', int(i), n, ''))
        elif k in CONFIG_KINDS:
            fn = getattr(imp, k)
            for i in a.ids:
                fn(int(i))
        else:
            die(f'import: unknown kind {k}')
        c.save()
        print_log(imp)
        print(f'mapping: {reindex(later, c)}')
    else:
        die(f'unknown command {a.cmd}')


if __name__ == '__main__':
    try:
        main()
    except BrokenPipeError:
        pass
