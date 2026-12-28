//! PDFium handles actual signature fields. Some producers also add an empty
//! /Perms dictionary inside an object stream without a signature field. For
//! this extra, conservative read-only check, look only at common Flate streams.
//! Unknown encodings and irregular dictionaries fall back to PDFium.
use crate::model::MIB;
use memchr::memmem::{find, find_iter, rfind};
use std::io::Read;
pub(super) fn permissions_in_streams(data: &[u8]) -> Option<bool> {
    let mut budget = 16 * MIB;
    let mut inflated = Vec::new();
    for index in find_iter(data, b"/ObjStm") {
        let prefix = &data[index.saturating_sub(2048)..index];
        let start = rfind(prefix, b"<<")? + index - prefix.len();
        let window = &data[index..(index + 2048).min(data.len())];
        let end = index + find(window, b">>")?;
        let dict = &data[start..end];
        if find(dict, b"/FlateDecode").is_none()
            || find(dict, b"/DecodeParms").is_some()
            || dict.contains(&b'#')
            || dict.contains(&b'%')
        {
            return None;
        }
        let mut bytes = data[end + 2..].trim_ascii_start().strip_prefix(b"stream")?;
        if let Some(s) = bytes.strip_prefix(b"\r") {
            bytes = s
        }
        let bytes = bytes.strip_prefix(b"\n")?;
        inflated.clear();
        let mut reader = flate2::read::ZlibDecoder::new(bytes).take(budget as u64 + 1);
        let size = reader.read_to_end(&mut inflated).ok()?;
        if size < 2 || size > budget || find(&inflated, b"/P#").is_some() {
            return None;
        }
        budget -= size;
        if find(&inflated, b"/Perms").is_some() || find(&inflated, b"/ByteRange").is_some() {
            return Some(true);
        }
    }
    Some(false)
}
#[test]
fn compressed_permissions_and_fallback() {
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;
    for signed in [true, false] {
        let mut source = b"<</Type /ObjStm /Filter /FlateDecode>>\r\nstream\r\n".to_vec();
        let mut stream = ZlibEncoder::new(vec![], Compression::fast());
        stream
            .write_all(if signed {
                b"<< /Perms << >> >>"
            } else {
                b"<< /Type /Page >>"
            })
            .unwrap();
        source.extend(stream.finish().unwrap());
        source.extend_from_slice(b"\nendstream");
        assert_eq!(permissions_in_streams(&source), Some(signed));
    }
    assert_eq!(
        permissions_in_streams(b"<</Type /ObjStm/Filter/ASCIIHexDecode>>"),
        None
    );
}
