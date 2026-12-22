//! 纯 Rust 最小 QR Code 编码器（Byte mode, ECC Level M, 版本 1–12, Mask 0）
//! 用于原生绘制 B站 / 移动云盘登录二维码，不依赖任何网页服务或第三方二维码库。
#[derive(Clone, Debug)]
pub struct QrCode { pub size: usize, pub modules: Vec<Vec<bool>> }

const BLOCKS_M: [&[(usize, usize, usize)]; 12] = [
    &[(1, 16, 10)], &[(1, 28, 16)], &[(1, 44, 26)], &[(2, 32, 18)],
    &[(2, 43, 24)], &[(4, 27, 16)], &[(4, 31, 18)], &[(2, 38, 22), (2, 39, 22)],
    &[(3, 36, 22), (2, 37, 22)], &[(4, 43, 26), (1, 44, 26)], &[(1, 50, 30), (4, 51, 30)], &[(6, 36, 22), (2, 37, 22)],
];
fn align_positions(ver: usize) -> Vec<usize> {
    match ver { 1 => vec![], 2 => vec![6,18], 3 => vec![6,22], 4 => vec![6,26], 5 => vec![6,30], 6 => vec![6,34],
        7 => vec![6,22,38], 8 => vec![6,24,42], 9 => vec![6,26,46], 10 => vec![6,28,50], 11 => vec![6,30,54], 12 => vec![6,32,58], _ => vec![] }
}
fn data_capacity(ver: usize) -> usize { BLOCKS_M[ver-1].iter().map(|(n, d, _)| n * d).sum() }

fn gf_mul(x: u8, y: u8) -> u8 {
    let mut z = 0u8;
    for i in (0..8).rev() {
        z = if z & 0x80 != 0 { (z << 1) ^ 0x1d } else { z << 1 };
        if (y >> i) & 1 != 0 { z ^= x; }
    }
    z
}
fn rs_divisor(degree: usize) -> Vec<u8> {
    let mut result = vec![0u8; degree]; result[degree - 1] = 1; let mut root = 1u8;
    for _ in 0..degree {
        for j in 0..degree { result[j] = gf_mul(result[j], root); if j + 1 < degree { result[j] ^= result[j + 1]; } }
        root = gf_mul(root, 0x02);
    }
    result
}
fn rs_remainder(data: &[u8], divisor: &[u8]) -> Vec<u8> {
    let mut result = vec![0u8; divisor.len()];
    for &b in data {
        let factor = b ^ result[0];
        result.remove(0); result.push(0);
        for (i, &d) in divisor.iter().enumerate() { result[i] ^= gf_mul(d, factor); }
    }
    result
}
fn push_bits(bits: &mut Vec<bool>, val: u32, len: usize) { for i in (0..len).rev() { bits.push((val >> i) & 1 != 0); } }

fn encode_data(bytes: &[u8], ver: usize) -> Vec<u8> {
    let cap = data_capacity(ver);
    let mut bits: Vec<bool> = vec![];
    push_bits(&mut bits, 0b0100, 4);
    push_bits(&mut bits, bytes.len() as u32, if ver <= 9 { 8 } else { 16 });
    for &b in bytes { push_bits(&mut bits, b as u32, 8); }
    let cap_bits = cap * 8;
    let term = (cap_bits - bits.len()).min(4); for _ in 0..term { bits.push(false); }
    while bits.len() % 8 != 0 { bits.push(false); }
    let mut data = vec![]; for chunk in bits.chunks(8) { let mut v = 0u8; for &b in chunk { v = (v << 1) | if b {1} else {0}; } data.push(v); }
    let mut pad = [0xECu8, 0x11].iter().cycle(); while data.len() < cap { data.push(*pad.next().unwrap()); }
    data
}
fn interleave(data: &[u8], ver: usize) -> Vec<u8> {
    let groups = BLOCKS_M[ver - 1];
    let mut blocks: Vec<(Vec<u8>, usize)> = vec![]; let mut off = 0;
    for &(count, dlen, eclen) in groups { for _ in 0..count {
        let d = data[off..off + dlen].to_vec(); off += dlen; let div = rs_divisor(eclen); let ec = rs_remainder(&d, &div); blocks.push((d, eclen)); blocks.push((ec, eclen)); } }
    // blocks currently alternates (data, ec); reorganize
    let mut datas: Vec<&Vec<u8>> = vec![]; let mut ecs: Vec<&Vec<u8>> = vec![];
    for (i, (vec, _)) in blocks.iter().enumerate() { if i % 2 == 0 { datas.push(vec); } else { ecs.push(vec); } }
    let maxd = datas.iter().map(|d| d.len()).max().unwrap_or(0); let maxe = ecs.iter().map(|d| d.len()).max().unwrap_or(0);
    let mut out = vec![];
    for i in 0..maxd { for d in &datas { if i < d.len() { out.push(d[i]); } } }
    for i in 0..maxe { for e in &ecs { if i < e.len() { out.push(e[i]); } } }
    out
}

impl QrCode {
    pub fn encode_text(text: &str) -> Option<QrCode> {
        let bytes = text.as_bytes();
        let mut ver = 0;
        for v in 1..=12usize { let count_bits = if v <= 9 { 8 } else { 16 }; let need_bits = 4 + count_bits + bytes.len() * 8; if bytes.len() < (1 << count_bits) && need_bits <= data_capacity(v) * 8 { ver = v; break; } }
        if ver == 0 { return None; }
        let data = encode_data(bytes, ver);
        let all = interleave(&data, ver);
        let size = 17 + 4 * ver;
        let mut modules = vec![vec![false; size]; size];
        let mut is_func = vec![vec![false; size]; size];
        let mut set = |r: usize, c: usize, v: bool, f: bool, m: &mut Vec<Vec<bool>>, isf: &mut Vec<Vec<bool>>| { if r < size && c < size { m[r][c] = v; if f { isf[r][c] = true; } } };
        // finder + separator
        for &(fr, fc) in &[(0usize, 0usize), (0, size - 7), (size - 7, 0)] {
            for dr in -1i32..=7 { for dc in -1i32..=7 {
                let r = fr as i32 + dr; let c = fc as i32 + dc; if r < 0 || c < 0 || r >= size as i32 || c >= size as i32 { continue; }
                let dark = (0..7).contains(&dr) && (0..7).contains(&dc) && (dr == 0 || dr == 6 || dc == 0 || dc == 6 || (2..=4).contains(&dr) && (2..=4).contains(&dc));
                set(r as usize, c as usize, dark, true, &mut modules, &mut is_func);
            } }
        }
        // timing
        for i in 0..size { let v = i % 2 == 0; if !is_func[6][i] { set(6, i, v, true, &mut modules, &mut is_func); } if !is_func[i][6] { set(i, 6, v, true, &mut modules, &mut is_func); } }
        // alignment
        let pos = align_positions(ver); let last = pos.len().saturating_sub(1);
        for (i, &r) in pos.iter().enumerate() { for (j, &c) in pos.iter().enumerate() {
            if (i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0) { continue; }
            for dr in -2i32..=2 { for dc in -2i32..=2 { let dark = dr.abs().max(dc.abs()) != 1; set((r as i32 + dr) as usize, (c as i32 + dc) as usize, dark, true, &mut modules, &mut is_func); } }
        } }
        // reserve format areas by writing mask 0 format bits now
        draw_format(&mut modules, &mut is_func, size, 0);
        // version info
        if ver >= 7 {
            let mut rem = ver as u32;
            for _ in 0..12 { rem = (rem << 1) ^ if rem >> 11 != 0 { 0x1F25 } else { 0 }; }
            let bits = ((ver as u32) << 12) | rem;
            for i in 0..18 { let bit = (bits >> i) & 1 != 0; let a = size - 11 + i % 3; let b = i / 3;
                set(b, a, bit, true, &mut modules, &mut is_func); set(a, b, bit, true, &mut modules, &mut is_func); }
        }
        // data placement
        let total_bits = all.len() * 8; let mut bi = 0usize;
        let mut right = size as i32 - 1;
        while right >= 1 {
            if right == 6 { right = 5; }
            for vert in 0..size {
                for j in 0..2usize {
                    let x = (right - j as i32) as usize;
                    let upward = ((right + 1) & 2) == 0;
                    let y = if upward { size - 1 - vert } else { vert };
                    if !is_func[y][x] {
                        let mut bit = false;
                        if bi < total_bits { bit = (all[bi >> 3] >> (7 - (bi & 7))) & 1 != 0; bi += 1; }
                        modules[y][x] = bit;
                    }
                }
            }
            right -= 2;
        }
        // mask 0: (row + col) % 2 == 0
        for r in 0..size { for c in 0..size { if !is_func[r][c] && (r + c) % 2 == 0 { modules[r][c] = !modules[r][c]; } } }
        Some(QrCode { size, modules })
    }
}

fn draw_format(modules: &mut Vec<Vec<bool>>, is_func: &mut Vec<Vec<bool>>, size: usize, mask: u32) {
    let data: u32 = (0b00 << 3) | mask; // ECC level M = 00
    let mut rem = data;
    for _ in 0..10 { rem = (rem << 1) ^ if rem >> 9 != 0 { 0x537 } else { 0 }; }
    let bits = ((data << 10) | rem) ^ 0x5412;
    let mut put = |r: usize, c: usize, v: bool| { modules[r][c] = v; is_func[r][c] = true; };
    let bit = |i: u32| (bits >> i) & 1 != 0;
    for i in 0..=5u32 { put(i as usize, 8, bit(i)); }
    put(7, 8, bit(6)); put(8, 8, bit(7)); put(8, 7, bit(8));
    for i in 9..15u32 { put(8, (14 - i) as usize, bit(i)); }
    for i in 0..8u32 { put(8, size - 1 - i as usize, bit(i)); }
    for i in 8..15u32 { put(size - 15 + i as usize, 8, bit(i)); }
    put(size - 8, 8, true);
}
