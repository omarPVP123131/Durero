//! `durero-pdf::zlib` — deflate/zlib propio, sin dependencias (PDF-04).
//!
//! El compilador no enlaza ninguna biblioteca de compresión: este módulo
//! escribe un stream **zlib** (RFC 1950) cuyo deflate (RFC 1951) usa
//! bloques almacenados y bloques con **Huffman fijo** (`BTYPE = 01`), que
//! no requieren transmitir árboles. La búsqueda de repeticiones es LZ77
//! con ventana de 32 KiB y una tabla hash de 3-gramas (un candidato por
//! hash, estilo «fast» de zlib: barato y suficiente para contenido PDF,
//! donde los operadores se repiten).
//!
//! La salida es **determinista byte a byte**: no hay tablas que dependan
//! de direcciones de memoria ni orden de iteración de mapas.
//!
//! También trae un `inflate` mínimo (bloques almacenados y fijos) que se
//! usa en las pruebas para comprobar el round-trip sin zlib externo.

/// Calienta y rueda: `adler32` de RFC 1950.
pub fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

// ============================================================================
// escritor de bits (LSB primero, como manda deflate)
// ============================================================================

struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    nbits: u32,
}

impl BitWriter {
    fn new() -> BitWriter {
        BitWriter {
            out: Vec::new(),
            acc: 0,
            nbits: 0,
        }
    }

    /// Escribe `n` bits de `val`, el menos significativo primero.
    fn bits(&mut self, val: u32, n: u32) {
        debug_assert!(n <= 32);
        self.acc |= (val as u64 & ((1u64 << n) - 1)) << self.nbits;
        self.nbits += n;
        while self.nbits >= 8 {
            self.out.push((self.acc & 0xff) as u8);
            self.acc >>= 8;
            self.nbits -= 8;
        }
    }

    /// Código Huffman: se transmite **al revés** (el bit más significativo
    /// del código va primero en el flujo, que es LSB primero).
    fn huff(&mut self, code: u32, n: u32) {
        let mut r = 0u32;
        for i in 0..n {
            r |= ((code >> (n - 1 - i)) & 1) << i;
        }
        self.bits(r, n);
    }

    fn finish(mut self) -> Vec<u8> {
        if self.nbits > 0 {
            self.out.push((self.acc & 0xff) as u8);
        }
        self.out
    }
}

// ============================================================================
// códigos de longitud y distancia (RFC 1951 §3.2.5)
// ============================================================================

/// Longitudes de coincidencia 3..=258 → (símbolo, bits extra, valor extra).
fn length_code(len: usize) -> (u16, u32, u32) {
    const BASES: [usize; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const EXTRAS: [u32; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    for i in (0..29).rev() {
        if len >= BASES[i] {
            return (257 + i as u16, EXTRAS[i], (len - BASES[i]) as u32);
        }
    }
    (257, 0, 0)
}

/// Distancia 1..=32768 → (código 0..29, bits extra, valor extra).
fn dist_code(dist: usize) -> (u32, u32, u32) {
    const BASES: [usize; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const EXTRAS: [u32; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    for i in (0..30).rev() {
        if dist >= BASES[i] {
            return (i as u32, EXTRAS[i], (dist - BASES[i]) as u32);
        }
    }
    (0, 0, 0)
}

/// Código Huffman fijo de un símbolo literal/longitud (RFC 1951 §3.2.6).
fn fixed_code(sym: u16) -> (u32, u32) {
    match sym {
        0..=143 => (0b0011_0000 + sym as u32, 8),
        144..=255 => (0b1_1001_0000 + (sym as u32 - 144), 9),
        256..=279 => (sym as u32 - 256, 7),
        _ => (0b1100_0000 + (sym as u32 - 280), 8),
    }
}

// ============================================================================
// LZ77 + Huffman fijo
// ============================================================================

const WINDOW: usize = 32 * 1024;
const MAX_MATCH: usize = 258;
const MIN_MATCH: usize = 3;
const HASH_BITS: usize = 15;
const HASH_SIZE: usize = 1 << HASH_BITS;

fn hash3(a: u8, b: u8, c: u8) -> usize {
    (((a as usize) << 10) ^ ((b as usize) << 5) ^ (c as usize)) & (HASH_SIZE - 1)
}

/// Longitud del match más largo entre `data[pos..]` y `data[prev..prev+max)`
/// (ventana ≤ 32 KiB). Devuelve 0 si no llega a `MIN_MATCH`.
fn match_len(data: &[u8], pos: usize, prev: usize) -> usize {
    let max = MAX_MATCH.min(data.len() - pos).min(data.len() - prev);
    let mut n = 0;
    while n < max && data[pos + n] == data[prev + n] {
        n += 1;
    }
    n
}

/// Emite `data` como un único bloque deflate con Huffman fijo.
fn deflate_fixed(data: &[u8]) -> Vec<u8> {
    let mut bw = BitWriter::new();
    // BFINAL=1, BTYPE=01 (Huffman fijo)
    bw.bits(1, 1);
    bw.bits(1, 2);

    let mut head: Vec<u32> = vec![u32::MAX; HASH_SIZE];
    let mut i = 0usize;
    while i < data.len() {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        if i + MIN_MATCH <= data.len() {
            let h = hash3(data[i], data[i + 1], data[i + 2]);
            let prev = head[h];
            head[h] = i as u32;
            if prev != u32::MAX {
                let p = prev as usize;
                if i - p <= WINDOW {
                    let l = match_len(data, i, p);
                    if l >= MIN_MATCH {
                        best_len = l;
                        best_dist = i - p;
                    }
                }
            }
        }
        if best_len >= MIN_MATCH {
            let (sym, eb, ev) = length_code(best_len);
            let (c, n) = fixed_code(sym);
            bw.huff(c, n);
            bw.bits(ev, eb);
            let (dc, deb, dev) = dist_code(best_dist);
            bw.huff(dc, 5);
            bw.bits(dev, deb);
            // alimenta el hash con las posiciones intermedias del match
            let end = i + best_len;
            let mut k = i + 1;
            while k + MIN_MATCH <= end.min(data.len()) {
                head[hash3(data[k], data[k + 1], data[k + 2])] = k as u32;
                k += 1;
            }
            i = end;
        } else {
            let (c, n) = fixed_code(data[i] as u16);
            bw.huff(c, n);
            i += 1;
        }
    }
    // fin de bloque: símbolo 256
    let (c, n) = fixed_code(256);
    bw.huff(c, n);
    bw.finish()
}

/// Emite `data` como bloques **almacenados** (sin compresión): el seguro para
/// datos que no comprimen o muy cortos.
fn deflate_stored(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 5 * (data.len() / 65535 + 1));
    if data.is_empty() {
        out.push(0x01); // BFINAL=1, BTYPE=00
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(!0u16).to_le_bytes());
        return out;
    }
    let chunks: Vec<&[u8]> = data.chunks(65535).collect();
    for (ci, ch) in chunks.iter().enumerate() {
        let last = ci + 1 == chunks.len();
        out.push(if last { 0x01 } else { 0x00 });
        out.extend_from_slice(&(ch.len() as u16).to_le_bytes());
        out.extend_from_slice(&(!(ch.len() as u16)).to_le_bytes());
        out.extend_from_slice(ch);
    }
    out
}

/// Stream **zlib** de `data`: cabecera `0x78 0x9C` (deflate, ventana 32 KiB,
/// nivel por defecto), cuerpo deflate y Adler-32 big-endian.
///
/// Elige el bloque fijo si de verdad comprime (o empata); si no, almacenado.
/// Así nunca crece más que el original + 6 bytes de cabecera/cola.
pub fn compress(data: &[u8]) -> Vec<u8> {
    let fixed = deflate_fixed(data);
    let stored = deflate_stored(data);
    let body = if fixed.len() <= stored.len() {
        fixed
    } else {
        stored
    };
    let mut out = Vec::with_capacity(body.len() + 6);
    out.push(0x78);
    out.push(0x9c);
    out.extend_from_slice(&body);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

// ============================================================================
// inflate mínimo (solo para pruebas: almacenados y Huffman fijo)
// ============================================================================

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u64,
    nbits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> BitReader<'a> {
        BitReader {
            data,
            pos: 0,
            acc: 0,
            nbits: 0,
        }
    }
    fn bits(&mut self, n: u32) -> Result<u32, String> {
        while self.nbits < n {
            if self.pos >= self.data.len() {
                return Err("fin de flujo".into());
            }
            self.acc |= (self.data[self.pos] as u64) << self.nbits;
            self.pos += 1;
            self.nbits += 8;
        }
        let v = (self.acc & ((1u64 << n) - 1)) as u32;
        self.acc >>= n;
        self.nbits -= n;
        Ok(v)
    }
    fn align(&mut self) {
        self.acc = 0;
        self.nbits = 0;
    }
}

/// Lee un símbolo Huffman fijo (invierte el orden de lectura: el flujo va
/// LSB primero y el código se transmitió al revés).
fn read_fixed(br: &mut BitReader) -> Result<u16, String> {
    let mut code = 0u32;
    for n in 1..=9u32 {
        code = (code << 1) | br.bits(1)?;
        // coincide con algún rango transmitido tal cual (ya invertido)
        let sym = match n {
            7 => {
                if code <= 0b001_0111 {
                    Some(256 + code as u16)
                } else {
                    None
                }
            }
            8 => {
                if (0b0011_0000..=0b1011_1111).contains(&code) {
                    Some((code - 0b0011_0000) as u16)
                } else if (0b1100_0000..=0b1100_0111).contains(&code) {
                    Some(280 + (code - 0b1100_0000) as u16)
                } else {
                    None
                }
            }
            9 => {
                if (0b1_1001_0000..=0b1_1111_1111).contains(&code) {
                    Some(144 + (code - 0b1_1001_0000) as u16)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(s) = sym {
            return Ok(s);
        }
    }
    Err("código fijo inválido".into())
}

const LEN_BASES: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRAS: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASES: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRAS: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Descomprime un stream zlib producido por [`compress`] (almacenados y
/// Huffman fijo; no hace falta soportar árboles dinámicos).
pub fn decompress(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 6 {
        return Err("stream zlib demasiado corto".into());
    }
    if data[0] & 0x0f != 8 {
        return Err("método de compresión no soportado".into());
    }
    let mut br = BitReader::new(&data[2..data.len() - 4]);
    let mut out: Vec<u8> = Vec::new();
    loop {
        let bfinal = br.bits(1)?;
        let btype = br.bits(2)?;
        match btype {
            0 => {
                br.align();
                if br.pos + 4 > br.data.len() {
                    return Err("bloque almacenado truncado".into());
                }
                let len = u16::from_le_bytes([br.data[br.pos], br.data[br.pos + 1]]) as usize;
                let nlen = u16::from_le_bytes([br.data[br.pos + 2], br.data[br.pos + 3]]) as usize;
                if len != (!nlen & 0xffff) {
                    return Err("NLEN inválido".into());
                }
                br.pos += 4;
                if br.pos + len > br.data.len() {
                    return Err("datos almacenados truncados".into());
                }
                out.extend_from_slice(&br.data[br.pos..br.pos + len]);
                br.pos += len;
            }
            1 => loop {
                let sym = read_fixed(&mut br)?;
                match sym {
                    0..=255 => out.push(sym as u8),
                    256 => break,
                    257..=285 => {
                        let i = (sym - 257) as usize;
                        let len = LEN_BASES[i] + br.bits(LEN_EXTRAS[i])? as usize;
                        // el código de distancia es un Huffman de 5 bits: se lee MSB primero
                        let mut dcode = 0usize;
                        for _ in 0..5 {
                            dcode = (dcode << 1) | br.bits(1)? as usize;
                        }
                        if dcode >= 30 {
                            return Err("código de distancia inválido".into());
                        }
                        let dist = DIST_BASES[dcode] + br.bits(DIST_EXTRAS[dcode])? as usize;
                        if dist > out.len() {
                            return Err("distancia fuera de la ventana".into());
                        }
                        let start = out.len() - dist;
                        for k in 0..len {
                            let b = out[start + k];
                            out.push(b);
                        }
                    }
                    _ => return Err("símbolo inválido".into()),
                }
            },
            _ => return Err("BTYPE no soportado por el inflate de prueba".into()),
        }
        if bfinal == 1 {
            break;
        }
    }
    let want = u32::from_be_bytes([
        data[data.len() - 4],
        data[data.len() - 3],
        data[data.len() - 2],
        data[data.len() - 1],
    ]);
    if adler32(&out) != want {
        return Err("Adler-32 no coincide".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vector de `zlib.compress(b"hola", 9)`: `78 da cb c8 cf 49 04 00 04 2a 01 a5`.
    /// Nuestro deflate usa Huffman fijo (BTYPE=01) y cabecera 78 9c, pero el
    /// contenido debe decodificar exactamente a `hola`.
    #[test]
    fn adler_y_vectores_conocidos() {
        assert_eq!(adler32(b"hola"), 0x042a_01a5);
        assert_eq!(adler32(b""), 1);
        let z = compress(b"hola");
        assert_eq!(z[0], 0x78);
        assert_eq!(z[1], 0x9c);
        assert_eq!(&z[z.len() - 4..], &0x042a_01a5u32.to_be_bytes());
        assert_eq!(decompress(&z).unwrap(), b"hola");
    }

    #[test]
    fn roundtrip_200_casos_lcg() {
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as usize
        };
        for case in 0..200 {
            let n = next() % 4096;
            let mut data = Vec::with_capacity(n);
            // mezcla de repetitivo, texto y aleatorio
            for i in 0..n {
                let c = match case % 4 {
                    0 => b'a' + (next() % 4) as u8,
                    1 => {
                        const FRASE: &[u8] =
                            b"El veloz murcielago hindu comia feliz cardillo y kiwi. ";
                        FRASE[i % FRASE.len()]
                    }
                    2 => (next() & 0xff) as u8,
                    _ => {
                        if next() % 10 == 0 {
                            (next() & 0xff) as u8
                        } else {
                            b' '
                        }
                    }
                };
                data.push(c);
            }
            let z = compress(&data);
            let back = decompress(&z).unwrap_or_else(|e| panic!("caso {case}: {e}"));
            assert_eq!(back, data, "caso {case} (n={n})");
        }
    }

    #[test]
    fn comprime_de_verdad_el_texto_repetido() {
        let text = b"The quick brown fox jumps over the lazy dog. ".repeat(20);
        let z = compress(&text);
        assert!(
            z.len() < text.len() / 2,
            "zlib {} vs original {}",
            z.len(),
            text.len()
        );
        assert_eq!(decompress(&z).unwrap(), text);
        // una entrada vacía produce un stream válido
        let e = compress(b"");
        assert_eq!(decompress(&e).unwrap(), b"");
        // datos incompresibles: no crece más que la cabecera + bloque almacenado
        let mut s: u64 = 7;
        let mut rnd = Vec::new();
        for _ in 0..500 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            rnd.push((s >> 56) as u8);
        }
        let zr = compress(&rnd);
        assert!(
            zr.len() <= rnd.len() + 11,
            "no debe crecer: {} vs {}",
            zr.len(),
            rnd.len()
        );
        assert_eq!(decompress(&zr).unwrap(), rnd);
    }

    /// Vector cruzado: `zlib.compress(b"hola", 0)` de Python (bloque almacenado,
    /// cabecera `78 01`). Nuestro inflate debe decodificarlo tal cual, lo que
    /// valida cabecera, NLEN y Adler contra una implementación ajena.
    #[test]
    fn decodifica_un_stream_almacenado_de_python() {
        let py_hola: &[u8] = &[
            0x78, 0x01, 0x01, 0x04, 0x00, 0xfb, 0xff, 0x68, 0x6f, 0x6c, 0x61, 0x04, 0x2a, 0x01,
            0xa5,
        ];
        assert_eq!(decompress(py_hola).unwrap(), b"hola");
        // y el mismo dato por nuestro camino: sale un zlib que nuestro inflate lee
        let ours = compress(b"hola");
        assert_eq!(decompress(&ours).unwrap(), b"hola");
        // dos compresiones del mismo dato son idénticas (determinismo)
        assert_eq!(ours, compress(b"hola"));
    }
}
