// SPDX-License-Identifier: GPL-3.0-only
//! TIFF PackBits compression of raster lines (Ref. 4 "M").
//!
//! A run of equal bytes is written as `-(count - 1)` followed by the byte, a series of different
//! bytes as `count - 1` followed by the bytes (Ref. 4 "M"). Counts are 1…128; `0x80` is never
//! produced and rejected by [`decode`].
//!
//! The C version sends every raster line as one literal run ([`literal`], FR-PRN-01, E24); that is
//! what `pt-print` sends by default. With `--compress` reference models get the real compression
//! ([`compress_line`], FR-PRN-08).

/// Longest run or literal of one count byte.
const MAX_RUN: usize = 128;

/// One literal run of `data` (at most 128 bytes): `len - 1` followed by the bytes (FR-PRN-01).
///
/// ```
/// assert_eq!(pt_print_protocol::packbits::literal(&[1, 2, 3]), [2, 1, 2, 3]);
/// ```
///
/// # Panics
/// Never for `data.len()` in `1..=128`; longer or empty data is a programming error and is cut
/// to what fits (debug builds assert).
pub fn literal(data: &[u8]) -> Vec<u8> {
    debug_assert!(
        (1..=MAX_RUN).contains(&data.len()),
        "literal run of {} bytes",
        data.len()
    );
    let data = &data[..data.len().min(MAX_RUN)];
    let mut out = Vec::with_capacity(data.len() + 1);
    out.push(count_byte(data.len()));
    out.extend_from_slice(data);
    out
}

/// Compresses `data` (Ref. 4 "M").
///
/// Runs of two or more equal bytes become repeat runs, as in the example of the reference. If the
/// result is longer than `n + ceil(n / 128)` bytes, the data is sent as literal runs instead
/// (for a 16-byte raster line: one literal of 17 bytes).
///
/// ```
/// use pt_print_protocol::packbits::encode;
///
/// let mut line = vec![0x00; 20];
/// line.extend([0x22, 0x22, 0x23, 0xBA, 0xBF, 0xA2, 0x22, 0x2B]);
/// assert_eq!(encode(&line), [0xED, 0x00, 0xFF, 0x22, 0x05, 0x23, 0xBA, 0xBF, 0xA2, 0x22, 0x2B]);
/// ```
pub fn encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / MAX_RUN + 1);
    let mut pending: Vec<u8> = Vec::new();
    let mut index = 0;
    while index < data.len() {
        let run = data[index..]
            .iter()
            .take(MAX_RUN)
            .take_while(|&&b| b == data[index])
            .count();
        if run >= 2 {
            flush_literal(&mut out, &mut pending);
            out.push(repeat_byte(run));
            out.push(data[index]);
            index += run;
        } else {
            pending.push(data[index]);
            if pending.len() == MAX_RUN {
                flush_literal(&mut out, &mut pending);
            }
            index += 1;
        }
    }
    flush_literal(&mut out, &mut pending);
    if out.len() > max_encoded_len(data.len()) {
        return data.chunks(MAX_RUN).flat_map(literal).collect();
    }
    out
}

/// A raster line with `--compress` (FR-PRN-08): [`encode`], or one literal run if that is longer
/// than the line ("more than 16 bytes … treated as being all different", Ref. 4 "M").
///
/// ```
/// use pt_print_protocol::packbits::compress_line;
///
/// assert_eq!(compress_line(&[0; 16]), [0xF1, 0x00]);
/// let mixed: Vec<u8> = (1..=16).collect();
/// assert_eq!(compress_line(&mixed).len(), 17);
/// ```
pub fn compress_line(line: &[u8]) -> Vec<u8> {
    let encoded = encode(line);
    if encoded.len() > line.len() {
        line.chunks(MAX_RUN).flat_map(literal).collect()
    } else {
        encoded
    }
}

/// Upper bound of [`encode`]: `n + ceil(n / 128)`.
pub fn max_encoded_len(n: usize) -> usize {
    n + n.div_ceil(MAX_RUN)
}

fn flush_literal(out: &mut Vec<u8>, pending: &mut Vec<u8>) {
    if !pending.is_empty() {
        out.extend(literal(pending));
        pending.clear();
    }
}

/// `len - 1` for a literal of 1…128 bytes.
fn count_byte(len: usize) -> u8 {
    u8::try_from(len - 1).unwrap_or(0x7F)
}

/// `-(len - 1)` as a byte for a run of 2…128 bytes.
fn repeat_byte(len: usize) -> u8 {
    count_byte(len).wrapping_neg()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Errors of [`decode`].
    #[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
    enum PackBitsError {
        /// The reserved count byte `0x80`.
        #[error("reserved count byte 0x80 at offset {0}")]
        Reserved(usize),
        /// The data ends inside a run or literal.
        #[error("data ends inside a run at offset {0}")]
        Truncated(usize),
    }

    /// Expands PackBits data.
    ///
    /// An error for the reserved count `0x80` or data that ends inside a run.
    fn decode(data: &[u8]) -> Result<Vec<u8>, PackBitsError> {
        let mut out = Vec::new();
        let mut index = 0;
        while index < data.len() {
            let count = data[index];
            match count {
                0x80 => return Err(PackBitsError::Reserved(index)),
                0x00..=0x7F => {
                    let len = usize::from(count) + 1;
                    let bytes = data
                        .get(index + 1..index + 1 + len)
                        .ok_or(PackBitsError::Truncated(index))?;
                    out.extend_from_slice(bytes);
                    index += 1 + len;
                }
                0x81..=0xFF => {
                    let len = 257 - usize::from(count);
                    let byte = *data.get(index + 1).ok_or(PackBitsError::Truncated(index))?;
                    out.extend(std::iter::repeat_n(byte, len));
                    index += 2;
                }
            }
        }
        Ok(out)
    }

    #[test]
    fn nfr_13_reference_example_ref_4_m() {
        let mut line = vec![0x00; 20];
        line.extend([0x22, 0x22, 0x23, 0xBA, 0xBF, 0xA2, 0x22, 0x2B]);
        let encoded = encode(&line);
        assert_eq!(
            encoded,
            [
                0xED, 0x00, 0xFF, 0x22, 0x05, 0x23, 0xBA, 0xBF, 0xA2, 0x22, 0x2B
            ]
        );
        assert_eq!(decode(&encoded).unwrap(), line);
    }

    #[test]
    fn fr_prn_01_c_literal_run_is_valid_packbits() {
        let line: Vec<u8> = (0..16).collect();
        let run = literal(&line);
        assert_eq!(run[0], 0x0F);
        assert_eq!(decode(&run).unwrap(), line);
    }

    #[test]
    fn nfr_13_worse_than_literal_falls_back_to_17_bytes() {
        // pairs alternate with single bytes: run-length coding would need 20 bytes
        let line = [1, 1, 2, 3, 3, 4, 5, 5, 6, 7, 7, 8, 9, 9, 10, 11];
        let encoded = encode(&line);
        assert_eq!(encoded.len(), 17);
        assert_eq!(encoded[0], 0x0F);
    }

    #[test]
    fn decode_rejects_invalid_data() {
        assert_eq!(decode(&[0x80]), Err(PackBitsError::Reserved(0)));
        assert_eq!(decode(&[0x03, 1, 2]), Err(PackBitsError::Truncated(0)));
        assert_eq!(decode(&[0x00, 7, 0xFE]), Err(PackBitsError::Truncated(2)));
    }

    fn check_counts(encoded: &[u8]) {
        let mut index = 0;
        while index < encoded.len() {
            let count = encoded[index];
            assert_ne!(count, 0x80, "reserved count");
            index += if count < 0x80 {
                usize::from(count) + 2
            } else {
                2
            };
        }
    }

    proptest! {
        #[test]
        fn nfr_14_roundtrip(data in prop::collection::vec(any::<u8>(), 0..1024)) {
            let encoded = encode(&data);
            prop_assert_eq!(decode(&encoded).unwrap(), data.clone());
            prop_assert!(encoded.len() <= max_encoded_len(data.len()));
            check_counts(&encoded);
        }

        #[test]
        fn nfr_14_raster_line_at_most_17_bytes(
            data in prop::collection::vec(prop::sample::select(vec![0u8, 0xFF, 0x0F, 0x22]), 1..=16)
        ) {
            let encoded = encode(&data);
            prop_assert!(encoded.len() <= 17);
            prop_assert_eq!(decode(&encoded).unwrap(), data);
        }

        #[test]
        fn fr_prn_08_compressed_line_at_most_17_bytes(
            data in prop::collection::vec(any::<u8>(), 16..=16)
        ) {
            let line = compress_line(&data);
            prop_assert!(line.len() <= 17);
            if line.len() == 17 {
                prop_assert_eq!(line[0], 0x0F);
            }
            prop_assert_eq!(decode(&line).unwrap(), data);
        }

        #[test]
        fn nfr_14_decoder_never_panics(data in prop::collection::vec(any::<u8>(), 0..64)) {
            let _ = decode(&data);
        }
    }
}
