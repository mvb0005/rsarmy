//! ISAAC stream cipher, bit-identical to server/engine/src/io/Isaac.ts.
//! (JS number arithmetic there is wrapped by ToInt32/ToUint32 at every bitwise op and Int32Array store,
//! so plain wrapping u32 arithmetic is equivalent. Verified against engine output in tests/fixtures/isaac.json.)

/// Exported cipher state (hot reload: a session's ISAAC streams move to the re-exec'd process).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct IsaacState { pub count: usize, pub rsl: Vec<u32>, pub mem: Vec<u32>, pub a: u32, pub b: u32, pub c: u32 }

pub struct Isaac {
    count: usize,
    rsl: [u32; 256],
    mem: [u32; 256],
    a: u32,
    b: u32,
    c: u32,
}

macro_rules! mix {
    ($a:ident,$b:ident,$c:ident,$d:ident,$e:ident,$f:ident,$g:ident,$h:ident) => {
        $a ^= $b << 11; $d = $d.wrapping_add($a); $b = $b.wrapping_add($c);
        $b ^= $c >> 2;  $e = $e.wrapping_add($b); $c = $c.wrapping_add($d);
        $c ^= $d << 8;  $f = $f.wrapping_add($c); $d = $d.wrapping_add($e);
        $d ^= $e >> 16; $g = $g.wrapping_add($d); $e = $e.wrapping_add($f);
        $e ^= $f << 10; $h = $h.wrapping_add($e); $f = $f.wrapping_add($g);
        $f ^= $g >> 4;  $a = $a.wrapping_add($f); $g = $g.wrapping_add($h);
        $g ^= $h << 8;  $b = $b.wrapping_add($g); $h = $h.wrapping_add($a);
        $h ^= $a >> 9;  $c = $c.wrapping_add($h); $a = $a.wrapping_add($b);
    };
}

impl Isaac {
    pub fn state(&self) -> IsaacState { IsaacState { count: self.count, rsl: self.rsl.to_vec(), mem: self.mem.to_vec(), a: self.a, b: self.b, c: self.c } }
    pub fn from_state(s: &IsaacState) -> Self {
        let mut rsl = [0u32; 256]; rsl.copy_from_slice(&s.rsl);
        let mut mem = [0u32; 256]; mem.copy_from_slice(&s.mem);
        Isaac { count: s.count, rsl, mem, a: s.a, b: s.b, c: s.c }
    }
    pub fn new(seed: &[i32]) -> Self {
        let mut s = Isaac { count: 0, rsl: [0; 256], mem: [0; 256], a: 0, b: 0, c: 0 };
        for (i, v) in seed.iter().enumerate() {
            s.rsl[i] = *v as u32;
        }
        s.init();
        s
    }

    fn init(&mut self) {
        const GOLDEN: u32 = 0x9e3779b9;
        let (mut a, mut b, mut c, mut d) = (GOLDEN, GOLDEN, GOLDEN, GOLDEN);
        let (mut e, mut f, mut g, mut h) = (GOLDEN, GOLDEN, GOLDEN, GOLDEN);
        for _ in 0..4 {
            mix!(a, b, c, d, e, f, g, h);
        }
        for pass in 0..2 {
            for i in (0..256).step_by(8) {
                let src = if pass == 0 { &self.rsl } else { &self.mem };
                a = a.wrapping_add(src[i]); b = b.wrapping_add(src[i + 1]);
                c = c.wrapping_add(src[i + 2]); d = d.wrapping_add(src[i + 3]);
                e = e.wrapping_add(src[i + 4]); f = f.wrapping_add(src[i + 5]);
                g = g.wrapping_add(src[i + 6]); h = h.wrapping_add(src[i + 7]);
                mix!(a, b, c, d, e, f, g, h);
                self.mem[i] = a; self.mem[i + 1] = b; self.mem[i + 2] = c; self.mem[i + 3] = d;
                self.mem[i + 4] = e; self.mem[i + 5] = f; self.mem[i + 6] = g; self.mem[i + 7] = h;
            }
        }
        self.isaac();
        self.count = 256;
    }

    fn isaac(&mut self) {
        self.c = self.c.wrapping_add(1);
        self.b = self.b.wrapping_add(self.c);
        for i in 0..256 {
            let x = self.mem[i];
            match i & 3 {
                0 => self.a ^= self.a << 13,
                1 => self.a ^= self.a >> 6,
                2 => self.a ^= self.a << 2,
                _ => self.a ^= self.a >> 16,
            }
            self.a = self.a.wrapping_add(self.mem[(i + 128) & 0xff]);
            let y = self.mem[((x >> 2) & 0xff) as usize].wrapping_add(self.a).wrapping_add(self.b);
            self.mem[i] = y;
            self.b = self.mem[((y >> 10) & 0xff) as usize].wrapping_add(x);
            self.rsl[i] = self.b;
        }
    }

    #[inline]
    pub fn next_int(&mut self) -> u32 {
        if self.count == 0 {
            self.isaac();
            self.count = 256;
        }
        self.count -= 1;
        self.rsl[self.count]
    }
}

