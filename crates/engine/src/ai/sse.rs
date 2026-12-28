//! Reads a stream of server-sent events.

/// Collects bytes and returns the `data` of each finished event. A chunk from
/// the network may end anywhere, even inside a character.
#[derive(Default)]
pub struct EventReader {
    buffer: Vec<u8>,
}

impl EventReader {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.collect(chunk, false).unwrap_or_default()
    }

    /// Replacing broken UTF-8 would silently change tool arguments.
    pub(super) fn strict(&mut self, chunk: &[u8]) -> crate::Result<Vec<String>> {
        self.collect(chunk, true)
    }

    fn collect(&mut self, chunk: &[u8], strict: bool) -> crate::Result<Vec<String>> {
        self.buffer.extend_from_slice(chunk);
        let mut events = Vec::new();
        while let Some((end, gap)) = event_end(&self.buffer) {
            let event: Vec<u8> = self.buffer.drain(..end + gap).collect();
            if strict && std::str::from_utf8(&event[..end]).is_err() {
                return Err(crate::EngineError::code("ai_bad_reply"));
            }
            events.extend(data_of(&event[..end]));
        }
        Ok(events)
    }

    /// The last event, if the server closed without a blank line.
    pub fn finish(self) -> Option<String> {
        data_of(&self.buffer)
    }
}

/// Position of the next blank line and its length.
pub(super) fn event_end(buffer: &[u8]) -> Option<(usize, usize)> {
    let find = |gap: &[u8]| {
        buffer
            .windows(gap.len())
            .position(|window| window == gap)
            .map(|at| (at, gap.len()))
    };
    match (find(b"\n\n"), find(b"\r\n\r\n")) {
        (Some(unix), Some(windows)) => Some(unix.min(windows)),
        (unix, windows) => unix.or(windows),
    }
}

pub(super) fn data_of(event: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(event);
    let lines: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(|data| data.strip_prefix(' ').unwrap_or(data))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_events_that_arrive_in_pieces() {
        let stream =
            "event: x\ndata: {\"t\":\"冲突\"}\n\n: ping\n\ndata: a\r\ndata: b\r\n\r\ndata: end";
        let mut reader = EventReader::default();
        let mut events = Vec::new();
        for byte in stream.as_bytes() {
            events.extend(reader.push(&[*byte]));
        }
        assert_eq!(events, ["{\"t\":\"冲突\"}", "a\nb"]);
        assert_eq!(reader.finish().as_deref(), Some("end"));
    }
}
