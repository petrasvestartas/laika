//! Deterministic `.laika` / `.session` archive encoder (`save_canonical_laika`) sorting
//! `laika_proto::Mesh` `HashMap<u64, _>` wire entries (`vertices`, `faces`, `triangulation`)
//! by ascending `u64` key so separate processes emit byte-identical archives.

use laika_viewer_doc::Document;
use laika_viewer_io::{LaikaArchive, encode_session_pb, saved_arrays};
use laika_viewer_model::{Error, Result};

/// Serialize `doc` into canonical `.laika` JSON bytes with key-sorted `Mesh` protobuf maps.
pub fn save_canonical_laika(doc: &mut Document) -> Result<Vec<u8>> {
    let raw_pb = encode_session_pb(&mut doc.session);
    let pb = canon_session(&raw_pb).unwrap_or(raw_pb);
    let archive = LaikaArchive {
        format: "laika-viewer-project".to_owned(),
        version: 1,
        camera: doc.camera.clone(),
        cplane: doc.cplane.clone(),
        snap: doc.snap,
        gizmo: doc.gizmo,
        display: doc.display.clone(),
        layers: doc.layers.clone(),
        active_layer: doc.active_layer,
        records: doc.records.clone(),
        session_pb_hex: encode_hex(&pb),
        instance_arrays: saved_arrays(doc),
    };
    serde_json::to_vec_pretty(&archive)
        .map_err(|e| Error::io(format!(".laika serialize failed: {e}")))
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn read_varint(buf: &[u8], mut i: usize) -> Option<(u64, usize)> {
    let mut acc = 0_u64;
    for shift in 0..10_u32 {
        let &b = buf.get(i)?;
        i += 1;
        acc |= u64::from(b & 0x7f) << (shift * 7);
        if (b & 0x80) == 0 {
            return Some((acc, i));
        }
    }
    None
}

fn push_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(((v as u8) & 0x7f) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn push_ld(out: &mut Vec<u8>, field_num: u64, payload: &[u8]) {
    push_varint(out, (field_num << 3) | 2);
    push_varint(out, payload.len() as u64);
    out.extend_from_slice(payload);
}

fn next_field(buf: &[u8], pos: usize) -> Option<(u64, u8, usize, usize, &[u8])> {
    let (tag, p1) = read_varint(buf, pos)?;
    let (fnum, wt) = (tag >> 3, (tag & 7) as u8);
    match wt {
        0 => {
            let (_, p2) = read_varint(buf, p1)?;
            Some((fnum, wt, pos, p2, &[]))
        }
        1 => {
            let p2 = p1.checked_add(8)?;
            (p2 <= buf.len()).then_some((fnum, wt, pos, p2, &[]))
        }
        2 => {
            let (len, p2) = read_varint(buf, p1)?;
            let p3 = p2.checked_add(usize::try_from(len).ok()?)?;
            Some((fnum, wt, pos, p3, buf.get(p2..p3)?))
        }
        5 => {
            let p2 = p1.checked_add(4)?;
            (p2 <= buf.len()).then_some((fnum, wt, pos, p2, &[]))
        }
        _ => None,
    }
}

fn map_u64_key(entry: &[u8]) -> Option<u64> {
    let mut pos = 0;
    while pos < entry.len() {
        let (fnum, wt, start, end, _) = next_field(entry, pos)?;
        if fnum == 1 && wt == 0 {
            let (_, val_pos) = read_varint(entry, start)?;
            return read_varint(entry, val_pos).map(|(k, _)| k);
        }
        pos = end;
    }
    Some(0)
}

fn canon_mesh(buf: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(buf.len());
    let mut pos = 0;
    while pos < buf.len() {
        let (fnum, wt, start, end, payload) = next_field(buf, pos)?;
        if wt == 2 && matches!(fnum, 3 | 4 | 17) {
            let mut run = vec![(map_u64_key(payload)?, &buf[start..end])];
            pos = end;
            while pos < buf.len() {
                let (nf, nwt, ns, ne, np) = next_field(buf, pos)?;
                if nwt != 2 || nf != fnum {
                    break;
                }
                run.push((map_u64_key(np)?, &buf[ns..ne]));
                pos = ne;
            }
            run.sort_by_key(|&(k, raw)| (k, raw));
            for (_, raw) in run {
                out.extend_from_slice(raw);
            }
        } else {
            out.extend_from_slice(&buf[start..end]);
            pos = end;
        }
    }
    Some(out)
}

fn rewrite_ld(
    buf: &[u8],
    mut f: impl FnMut(u64, &[u8]) -> Option<Option<Vec<u8>>>,
) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(buf.len());
    let mut pos = 0;
    while pos < buf.len() {
        let (fnum, wt, start, end, payload) = next_field(buf, pos)?;
        if wt == 2
            && let Some(rewritten) = f(fnum, payload)?
        {
            push_ld(&mut out, fnum, &rewritten);
        } else {
            out.extend_from_slice(&buf[start..end]);
        }
        pos = end;
    }
    Some(out)
}

fn canon_nurbs_surface(buf: &[u8]) -> Option<Vec<u8>> {
    rewrite_ld(buf, |f, p| match f {
        21 => canon_mesh(p).map(Some),
        _ => Some(None),
    })
}

fn canon_brep(buf: &[u8]) -> Option<Vec<u8>> {
    rewrite_ld(buf, |f, p| match f {
        5 => canon_nurbs_surface(p).map(Some),
        _ => Some(None),
    })
}

fn canon_element(buf: &[u8]) -> Option<Vec<u8>> {
    let mut gtype = "";
    let mut pos = 0;
    while pos < buf.len() {
        let (fnum, wt, _, end, payload) = next_field(buf, pos)?;
        if wt == 2 && fnum == 3 {
            gtype = core::str::from_utf8(payload).ok()?;
            break;
        }
        pos = end;
    }
    rewrite_ld(buf, |f, p| match (f, gtype) {
        (4, "Mesh") => canon_mesh(p).map(Some),
        (4, "BRep") => canon_brep(p).map(Some),
        (4, "NurbsSurface") => canon_nurbs_surface(p).map(Some),
        _ => Some(None),
    })
}

fn canon_objects(buf: &[u8]) -> Option<Vec<u8>> {
    rewrite_ld(buf, |f, p| match f {
        9 => canon_mesh(p).map(Some),
        13 => canon_nurbs_surface(p).map(Some),
        14 => canon_brep(p).map(Some),
        15 => canon_element(p).map(Some),
        _ => Some(None),
    })
}

fn canon_session(buf: &[u8]) -> Option<Vec<u8>> {
    rewrite_ld(buf, |f, p| match f {
        3 | 8 => canon_objects(p).map(Some),
        _ => Some(None),
    })
}
