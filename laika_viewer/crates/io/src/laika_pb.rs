//! Bounded `laika_proto` binary (`.pb`) and canonical JSON encoders/decoders.

use crate::limits::{validate_bytes_len, validate_session};
use laika_rs::Session;
use laika_viewer_model::{Error, Result};

/// Encode a `Session` into `laika_proto` binary protobuf bytes.
pub fn encode_session_pb(session: &mut Session) -> Vec<u8> {
    session.pb_dumps()
}

/// Decode and validate a `laika_proto` binary `.pb` buffer.
pub fn decode_session_pb(bytes: &[u8]) -> Result<Session> {
    validate_bytes_len(bytes.len(), "protobuf .pb")?;
    let session = Session::pb_loads(bytes)
        .map_err(|e| Error::io(format!("invalid laika protobuf payload: {e}")))?;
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
    let session = Session::jsonload(json_text)
        .map_err(|e| Error::io(format!("invalid laika JSON payload: {e}")))?;
    validate_session(&session)?;
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_rs::BRep;

    #[test]
    fn protobuf_and_json_round_trip_laika_session_losslessly() {
        let mut s = Session::new("roundtrip");
        s.add_brep(BRep::create_box(150.0, 250.0, 400.0), None);
        let pb = encode_session_pb(&mut s);
        let s_pb = decode_session_pb(&pb).unwrap();
        assert_eq!(s_pb.order().len(), 1);

        let js = encode_session_json(&s_pb).unwrap();
        let s_js = decode_session_json(&js).unwrap();
        assert_eq!(s_js.order().len(), 1);
    }
}
