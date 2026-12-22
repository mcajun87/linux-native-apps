//! 移植自 MyDouyin internal/sign（a_bogus + SM3），用于抖音 Web 匿名接口签名。
use std::time::{SystemTime, UNIX_EPOCH};

const SALT: &str = "dhzx";
const PAYLOAD_KEY: u8 = 0xD3;
const PAGE_ID: i64 = 6241;
const AID: i64 = 6383;
const FORTNIGHT_EPOCH: i64 = 1_721_836_800_000;
const ALPHABET_S3: &[u8] = b"ckdp1h4ZKsUB80/Mfvw36XIgR25+WQAlEi7NLboqYTOPuzmFjJnryx9HVGDaStCe";
const ALPHABET_S4: &[u8] = b"Dkdpgh2ZmsQB80/MfvV36XI1R45-WUAlEixNLwoqYTOPuzKFjJnry79HbGcaStCe";
pub const BROWSER_INFO: &str = "1920|947|1920|1032|1920|1032|1920|1080|Win32";
const NOISE_MASKS: [u8; 3] = [0x91, 0x42, 0x2C];
const DATA_MASKS: [u8; 3] = [0x6E, 0xBD, 0xD3];
const FIELD_ORDER: [usize; 50] = [
    34, 44, 56, 61, 73, 29, 70, 45, 35, 49, 38, 66, 51, 68, 28, 48, 64, 47, 30, 71,
    26, 55, 31, 69, 59, 40, 62, 63, 27, 72, 41, 74, 57, 52, 42, 39, 33, 67, 53, 43,
    65, 46, 36, 24, 60, 32, 79, 80, 84, 85,
];

struct Rng(u64);
impl Rng {
    fn new() -> Self {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
        Rng(n ^ (n << 13) ^ 0x9E3779B97F4A7C15)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        self.0 = x; x
    }
    fn n(&mut self, max: u32) -> u32 { if max == 0 { 0 } else { (self.next() % max as u64) as u32 } }
}

fn sm3_rotl(x: u32, n: u32) -> u32 { x.rotate_left(n) }
/// GB/T 32905-2016 SM3
pub fn sm3(msg: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [0x7380166F, 0x4914B2B9, 0x172442D7, 0xDA8A0600, 0xA96F30BC, 0x163138AA, 0xE38DEE4D, 0xB0FB0E4E];
    let mut padded = msg.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 { padded.push(0); }
    padded.extend_from_slice(&((msg.len() as u64) * 8).to_be_bytes());
    let p1 = |x: u32| x ^ sm3_rotl(x, 15) ^ sm3_rotl(x, 23);
    for chunk in padded.chunks(64) {
        let mut w = [0u32; 68];
        for i in 0..16 { w[i] = u32::from_be_bytes([chunk[4*i], chunk[4*i+1], chunk[4*i+2], chunk[4*i+3]]); }
        for j in 16..68 {
            w[j] = p1(w[j-16] ^ w[j-9] ^ sm3_rotl(w[j-3], 15)) ^ sm3_rotl(w[j-13], 7) ^ w[j-6];
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (state[0], state[1], state[2], state[3], state[4], state[5], state[6], state[7]);
        for j in 0..64 {
            let (t, ff, gg) = if j < 16 { (0x79CC4519u32, a ^ b ^ c, e ^ f ^ g) } else { (0x7A879D8Au32, (a & b) | (a & c) | (b & c), (e & f) | ((!e) & g)) };
            let ss1 = sm3_rotl(sm3_rotl(a, 12).wrapping_add(e).wrapping_add(sm3_rotl(t, (j % 32) as u32)), 7);
            let ss2 = ss1 ^ sm3_rotl(a, 12);
            let tt1 = ff.wrapping_add(d).wrapping_add(ss2).wrapping_add(w[j] ^ w[j+4]);
            let tt2 = gg.wrapping_add(h).wrapping_add(ss1).wrapping_add(w[j]);
            d = c; c = sm3_rotl(b, 9); b = a; a = tt1;
            h = g; g = sm3_rotl(f, 19); f = e;
            e = tt2 ^ sm3_rotl(tt2, 9) ^ sm3_rotl(tt2, 17);
        }
        for (i, v) in [a,b,c,d,e,f,g,h].iter().enumerate() { state[i] ^= *v; }
    }
    let mut out = [0u8; 32];
    for i in 0..8 { out[4*i..4*i+4].copy_from_slice(&state[i].to_be_bytes()); }
    out
}

fn js_bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for u in s.encode_utf16() {
        if u & 0xFF00 != 0 { out.push((u >> 8) as u8); }
        out.push((u & 0xFF) as u8);
    }
    out
}

fn digest_twice(text: &str) -> [u8; 32] {
    let mut v = text.as_bytes().to_vec(); v.extend_from_slice(SALT.as_bytes());
    let d = sm3(&v); sm3(&d)
}

fn canary_of(d: &[u8], sentinel: u8, offset: usize, fallback: u8) -> u8 {
    for &b in d[offset.min(d.len())..].iter() { if b != sentinel { return b; } }
    fallback
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut box_ = [0u8; 256];
    for i in 0..256 { box_[255 - i] = i as u8; }
    let mut j: usize = 0;
    for i in 0..256 {
        j = (j.wrapping_mul(box_[i] as usize).wrapping_add(j).wrapping_add(key[i % key.len()] as usize)) % 256;
        box_.swap(i, j);
    }
    let mut out = vec![0u8; data.len()];
    let (mut i, mut j) = (0usize, 0usize);
    for (n, &c) in data.iter().enumerate() {
        i = (i + 1) % 256;
        j = (j + box_[i] as usize) % 256;
        box_.swap(i, j);
        out[n] = c ^ box_[(box_[i] as usize + box_[j] as usize) % 256];
    }
    out
}

fn b64(data: &[u8], alphabet: &[u8]) -> String {
    let mut out: Vec<u8> = Vec::new();
    for chunk in data.chunks(3) {
        let mut blk = [0u8; 3];
        blk[..chunk.len()].copy_from_slice(chunk);
        let v = ((blk[0] as u32) << 16) | ((blk[1] as u32) << 8) | blk[2] as u32;
        for (i, sh) in [18u32, 12, 6, 0].iter().enumerate() {
            if i <= chunk.len() { out.push(alphabet[((v >> sh) & 0x3F) as usize]); }
        }
    }
    while out.len() % 4 != 0 { out.push(b'='); }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn sign(user_agent: &str, query: &str, body: &str) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
    let mut rng = Rng::new();
    let mut f = [0u8; 86];
    let qd = digest_twice(query);
    let bd = digest_twice(body);
    let ua_trim = user_agent.trim();
    let ua_rc4 = rc4(&[0, 1, 14], &js_bytes(ua_trim));
    let ud = sm3(&js_bytes(&b64(&ua_rc4, ALPHABET_S3)));
    f[24] = 41;
    f[26] = (((now - FORTNIGHT_EPOCH) / (1000*60*60*24*14)) & 0xFF) as u8;
    f[27] = 6; f[28] = 3;
    f[35] = 1; f[36] = 0; f[38] = 0x21; f[39] = 0; f[66] = 3;
    let info = js_bytes(BROWSER_INFO);
    f[79] = info.len() as u8; f[80] = (info.len() >> 8) as u8;
    let tail = js_bytes(&format!("{},", (now + 3) & 0xFF));
    f[84] = tail.len() as u8; f[85] = (tail.len() >> 8) as u8;
    let le = |f: &mut [u8; 86], first: usize, v: i64, n: usize| { for i in 0..n { f[first + i] = ((v >> (8 * i)) & 0xFF) as u8; } };
    le(&mut f, 29, now, 6);
    le(&mut f, 44, 14, 4);
    le(&mut f, 40, 0, 4);
    le(&mut f, 60, now - 1, 6);
    le(&mut f, 67, PAGE_ID, 4);
    le(&mut f, 71, AID, 4);
    let chain = |f: &mut [u8; 86], d: &[u8; 32], slots: [usize; 3], i0: usize, i1: usize, canary: [u8; 3]| {
        f[slots[0]] = d[i0]; f[slots[1]] = d[i1];
        f[slots[2]] = canary_of(d, canary[1], canary[0] as usize, canary[2]);
    };
    chain(&mut f, &qd, [48, 49, 51], 9, 18, [3, 11, 12]);
    chain(&mut f, &bd, [52, 53, 55], 10, 19, [4, 8, 9]);
    chain(&mut f, &ud, [56, 57, 59], 11, 21, [5, 12, 13]);

    let mask_pair = |rng: &mut Rng, a: u8, b: u8, low: i32, high: i32| -> Vec<u8> {
        let noise = rng.n(65535) as u32;
        let low = if low < 0 { noise & 0xFF } else { low as u32 };
        let high = if high < 0 { (noise >> 8) & 0xFF } else { high as u32 };
        let (l, h) = ((low & 0xFF) as u8, (high & 0xFF) as u8);
        vec![(l & 0xAA) | (a & 0x55), (l & 0x55) | (a & 0xAA), (h & 0xAA) | (b & 0x55), (h & 0x55) | (b & 0xAA)]
    };
    let mut version = mask_pair(&mut rng, 1, 0, -1, -1);
    let v = rng.n(240);
    let probe = (if v > 109 { v + v % 2 + 1 } else { v }) as i32;
    let hi = (rng.n(255) & 0x4D | 0xB2) as i32;
    version.extend(mask_pair(&mut rng, 1, 0, probe, hi));

    let mut checksum: u8 = 0;
    for &b in &version { checksum ^= b; }
    let mut plain: Vec<u8> = Vec::with_capacity(128);
    for &n in FIELD_ORDER.iter() { checksum ^= f[n]; plain.push(f[n]); }
    plain.extend_from_slice(&info);
    plain.extend_from_slice(&tail);
    plain.push(checksum);

    let r40 = rng.n(40) as i32;
    let header = mask_pair(&mut rng, 3, 82, -1, r40);
    // expand noise
    let mut frame: Vec<u8> = Vec::new();
    let mut off = 0;
    while off < plain.len() {
        let g = &plain[off..plain.len().min(off + 3)];
        if g.len() < 3 {
            frame.push(g[0]);
            if g.len() > 1 && g[1] != 0 { frame.push(g[1]); }
            break;
        }
        let noise = rng.n(1000) as u8;
        for i in 0..3 { frame.push((noise & NOISE_MASKS[i]) | (g[i] & DATA_MASKS[i])); }
        frame.push((g[0] & NOISE_MASKS[0]) | (g[1] & NOISE_MASKS[1]) | (g[2] & NOISE_MASKS[2]));
        off += 3;
    }
    let mut sealed_in = version.clone(); sealed_in.extend_from_slice(&frame);
    let sealed = rc4(&[PAYLOAD_KEY], &sealed_in);
    let mut all = header; all.extend_from_slice(&sealed);
    b64(&all, ALPHABET_S4)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sm3_abc() {
        let d = sm3(b"abc");
        let hexs: String = d.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(hexs, "66c7f0f462eeedd9d1f2d46bdc10e4e24167c4875cf2f7a2297da02b8f4ba8e0");
    }
}
