use std::io::{BufRead, Read};

use crate::Error;

/// Más que esto en una sola línea no es una respuesta.
const LINE: u64 = 8 << 20;

/// Lo siguiente que manda el servidor, sin el nombre del suceso: todos los servicios lo repiten dentro.
/// `None` al acabar. Los comentarios, que solo mantienen viva la conexión, se saltan.
pub(crate) fn next(from: &mut impl BufRead) -> Result<Option<String>, std::io::Error> {
    let mut data: Option<String> = None;
    loop {
        let mut line = Vec::new();
        let read = from.by_ref().take(LINE).read_until(b'\n', &mut line)?;
        if read as u64 == LINE {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        // Cortado a medias: lo que no acaba en una línea en blanco no cuenta.
        if read == 0 {
            return Ok(None);
        }
        let line = String::from_utf8(line).map_err(|_| std::io::ErrorKind::InvalidData)?;
        let line = line.trim_end_matches(['\n', '\r']);
        if line.is_empty() {
            if data.is_some() {
                return Ok(data);
            }
        } else if let Some(more) = line.strip_prefix("data:") {
            let more = more.strip_prefix(' ').unwrap_or(more);
            match &mut data {
                Some(data) => {
                    data.push('\n');
                    data.push_str(more);
                }
                None => data = Some(more.into()),
            }
        }
    }
}

pub(crate) fn json(data: &str) -> Result<serde_json::Value, Error> {
    serde_json::from_str(data).map_err(|_| Error::Broken)
}

#[cfg(test)]
mod tests {
    #[test]
    fn events() {
        let mut text = ": hola\r\n\r\nevent: a\r\ndata: 1\r\n\r\ndata:2\ndata: 3\nid: 4\n\n\n\ndata: cortado\n".as_bytes();
        let mut all = Vec::new();
        while let Some(data) = super::next(&mut text).unwrap() {
            all.push(data);
        }
        assert_eq!(all, ["1", "2\n3"]);
        assert!(super::next(&mut &b"data: \xff\n\n"[..]).is_err());
    }
}
