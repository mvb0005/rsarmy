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
    def __init__(self, rev):
        self.rev = rev
        self.dir = os.path.join(CACHE_ROOT, str(rev), 'cache')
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

    def __init__(self, rev):
        self.rev = rev
        self.cache = Cache(rev)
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
        for i, c in sorted(read_interfaces(later).items()):
            if c['layer'] != i:
                continue
            if ids is not None and i not in ids:
                continue
            texts = [x['text'] for x in read_interfaces(later).values() if x['layer'] == i and x.get('text')]
            line = ' | '.join(t.replace('\n', '\\n') for t in texts[:6])
            if rx and not rx.search(line):
                continue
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
                print(f'  {k} = {v}')
            if '+multi' in o:
                names = later.all(kind)
                for n, kid in enumerate(o['+multi']['children']):
                    if kid is not None:
                        print(f'    child[{n}] = {kid} {names[kid].get("name", "")!r}')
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


def list_sprites(later):
    return {}


def read_textures(later):
    return []


def read_interfaces(later):
    return {}


# ---------------------------------------------------------------- main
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


if __name__ == '__main__':
    try:
        main()
    except BrokenPipeError:
        pass
