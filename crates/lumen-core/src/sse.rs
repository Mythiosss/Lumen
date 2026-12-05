//! Splits a server-sent-events byte stream into the `data:` payload of each complete event.

#[derive(Default)]
pub struct Parser {
    buf: Vec<u8>,
}

impl Parser {
    /// Works on bytes so a multi-byte character or a CRLF split across network chunks is never corrupted.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        // Event payloads are JSON, which never holds a raw CR, so dropping every CR turns CRLF into LF safely.
        self.buf.extend(chunk.iter().filter(|&&b| b != b'\r'));
        let mut out = vec![];
        while let Some(end) = self.buf.windows(2).position(|w| w == b"\n\n") {
            let event: Vec<u8> = self.buf.drain(..end + 2).collect();
            let event = String::from_utf8_lossy(&event);
            let data: Vec<&str> = event
                .lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .map(|l| l.strip_prefix(' ').unwrap_or(l))
                .collect();
            if !data.is_empty() {
                out.push(data.join("\n"));
            }
        }
        out
    }

    /// The last event when a server closes the stream without a final blank line.
    pub fn finish(&mut self) -> Vec<String> {
        if self.buf.iter().all(u8::is_ascii_whitespace) {
            return vec![];
        }
        self.buf.extend(b"\n\n");
        self.push(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_events_across_awkward_chunks() {
        let stream = "event: a\ndata: {\"t\":\"Hel\"}\r\n\r\ndata: {\"t\":\"lo 😀\"}\n\n: comment\n\ndata: [DONE]";
        let mut p = Parser::default();
        let mut got = vec![];
        for piece in stream.as_bytes().chunks(5) {
            got.extend(p.push(piece));
        }
        got.extend(p.finish());
        assert_eq!(got, vec![r#"{"t":"Hel"}"#, r#"{"t":"lo 😀"}"#, "[DONE]"]);
        assert!(p.finish().is_empty());
    }
}
