//! Bounded `laika_proto` binary (`.pb` / `.pb.gz`), canonical JSON (`.json`), and
//! pure-Rust `#session=<base64>` hash encoders/decoders.

use crate::limits::{MAX_FILE_BYTES, validate_bytes_len, validate_session};
use flate2::read::GzDecoder;
use laika_rs::{Session, TreeNode};
use laika_viewer_model::{Error, Result};
use std::borrow::Cow;
use std::io::Read;

/// Encode a `Session` into `laika_proto` binary protobuf bytes.
pub fn encode_session_pb(session: &mut Session) -> Vec<u8> {
    session.pb_dumps()
}

/// Unpack gzip (`0x1f 0x8b`) payloads with a strict `MAX_FILE_BYTES` ceiling against zip bombs.
pub fn unpack_gzip_if_needed<'a>(bytes: &'a [u8], label: &str) -> Result<Cow<'a, [u8]>> {
    validate_bytes_len(bytes.len(), label)?;
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok(Cow::Borrowed(bytes));
    }
    let cap = (MAX_FILE_BYTES as u64).saturating_add(1);
    let mut out = Vec::with_capacity(bytes.len().saturating_mul(2).min(16 * 1024 * 1024));
    GzDecoder::new(bytes)
        .take(cap)
        .read_to_end(&mut out)
        .map_err(|e| Error::io(format!("{label}: invalid gzip stream: {e}")))?;
    validate_bytes_len(out.len(), label)?;
    Ok(Cow::Owned(out))
}

/// Decode and validate a `laika_proto` binary `.pb` (or gzip-compressed `.pb.gz`) buffer.
pub fn decode_session_pb(bytes: &[u8]) -> Result<Session> {
    let raw = unpack_gzip_if_needed(bytes, "protobuf .pb")?;
    let mut session = Session::pb_loads(&raw)
        .map_err(|e| Error::io(format!("invalid laika protobuf payload: {e}")))?;
    ensure_session_tree(&mut session);
    validate_session(&session)?;
    Ok(session)
}

/// Encode a `Session` into sorted canonical JSON text.
pub fn encode_session_json(session: &Session) -> Result<String> {
    session
        .jsondump()
        .map_err(|e| Error::io(format!("JSON session encode failed: {e}")))
}

/// Decode and validate a JSON `Session` string.
pub fn decode_session_json(json_text: &str) -> Result<Session> {
    validate_bytes_len(json_text.len(), "session .json")?;
    let mut session = Session::jsonload(json_text)
        .map_err(|e| Error::io(format!("invalid laika JSON payload: {e}")))?;
    ensure_session_tree(&mut session);
    validate_session(&session)?;
    Ok(session)
}

fn ensure_session_tree(session: &mut Session) {
    if session.tree.root().is_none() {
        let rname = if session.name.is_empty() {
            "root"
        } else {
            &session.name
        };
        session.tree.add(&TreeNode::new(rname), None);
    }
    if let Some(root) = session.tree.root() {
        for guid in session.order() {
            if session.get_node(&guid).is_none() {
                session.tree.add(&TreeNode::new(&guid), Some(&root));
            }
        }
    }
}

/// Pure-Rust RFC 4648 standard Base64 encoder (used by tests and `#session=` round-trips).
pub fn encode_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Pure-Rust streaming Base64 / URL-safe Base64 decoder (`<= MAX_FILE_BYTES`), handling `%XX` escapes.
pub fn decode_base64_bounded(raw: &str) -> Result<Vec<u8>> {
    validate_bytes_len(raw.len().saturating_mul(3) / 4, "base64 session")?;
    let unescaped = percent_unescape(raw)?;
    let mut out = Vec::with_capacity(unescaped.len().saturating_mul(3) / 4);
    let (mut grp, mut n_grp, mut saw_pad) = ([0_u8; 4], 0_usize, false);
    for &b in unescaped.as_bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            saw_pad = true;
            continue;
        }
        if saw_pad {
            return Err(Error::io("base64 data after '=' padding"));
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err(Error::io(format!("invalid base64 byte 0x{b:02x}"))),
        };
        grp[n_grp] = val;
        n_grp += 1;
        if n_grp == 4 {
            let (a, b1, c, d) = (
                u32::from(grp[0]),
                u32::from(grp[1]),
                u32::from(grp[2]),
                u32::from(grp[3]),
            );
            out.push(((a << 2) | (b1 >> 4)) as u8);
            out.push((((b1 & 0x0f) << 4) | (c >> 2)) as u8);
            out.push((((c & 0x03) << 6) | d) as u8);
            n_grp = 0;
        }
    }
    if n_grp == 1 {
        return Err(Error::io("truncated base64 quantum"));
    }
    if n_grp >= 2 {
        let (a, b1) = (u32::from(grp[0]), u32::from(grp[1]));
        out.push(((a << 2) | (b1 >> 4)) as u8);
        if n_grp == 3 {
            let c = u32::from(grp[2]);
            out.push((((b1 & 0x0f) << 4) | (c >> 2)) as u8);
        }
    }
    validate_bytes_len(out.len(), "decoded base64 session")?;
    Ok(out)
}

/// Extract `#session=<base64_or_url_safe_base64>` from a URL hash fragment and decode its `Session`.
pub fn decode_hash_session(hash: &str) -> Result<Option<Session>> {
    let trimmed = hash.trim().strip_prefix('#').unwrap_or(hash.trim());
    let mut payload = "";
    for pair in trimmed.split('&') {
        if let Some(value) = pair.strip_prefix("session=") {
            payload = value;
            break;
        }
    }
    if payload.is_empty() {
        return Ok(None);
    }
    let bytes = decode_base64_bounded(payload)?;
    let session = decode_session_pb(&bytes)?;
    Ok(Some(session))
}

fn percent_unescape(s: &str) -> Result<Cow<'_, str>> {
    if !s.contains('%') {
        return Ok(Cow::Borrowed(s));
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let Some(hex) = bytes
                .get(i + 1..i + 3)
                .and_then(|h| core::str::from_utf8(h).ok())
            else {
                return Err(Error::io("incomplete percent escape in #session="));
            };
            let decoded = u8::from_str_radix(hex, 16)
                .map_err(|_| Error::io("bad hex in #session= escape"))?;
            out.push(decoded);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    match String::from_utf8(out) {
        Ok(text) => Ok(Cow::Owned(text)),
        Err(_) => Err(Error::io("non-UTF-8 #session= fragment")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use laika_rs::BRep;
    use std::io::Write;

    #[test]
    fn protobuf_gzip_json_and_hash_session_round_trip_losslessly() {
        let mut s = Session::new("roundtrip");
        s.add_brep(BRep::create_box(150.0, 250.0, 400.0), None);
        let pb = encode_session_pb(&mut s);
        let s_pb = decode_session_pb(&pb).unwrap();
        assert_eq!(s_pb.order().len(), 1);

        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        gz.write_all(&pb).unwrap();
        let gz_bytes = gz.finish().unwrap();
        assert!(gz_bytes.starts_with(&[0x1f, 0x8b]));
        assert_eq!(decode_session_pb(&gz_bytes).unwrap().order().len(), 1);

        let b64 = encode_base64(&pb);
        let from_std = decode_hash_session(&format!("#session={b64}"))
            .unwrap()
            .unwrap();
        assert_eq!(from_std.order().len(), 1);
        let url_safe = encode_base64(&gz_bytes)
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_owned();
        let from_url = decode_hash_session(&format!("#foo=1&session={url_safe}"))
            .unwrap()
            .unwrap();
        assert_eq!(from_url.order().len(), 1);
        assert!(decode_hash_session("#other=1").unwrap().is_none());

        let js = encode_session_json(&s_pb).unwrap();
        assert_eq!(decode_session_json(&js).unwrap().order().len(), 1);
    }
}
