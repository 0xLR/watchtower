use std::time::Duration;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AudioAvailability {
    Pcma,
    None,
    Unsupported,
    Unavailable,
}
impl AudioAvailability {
    pub fn header(self) -> &'static str {
        match self {
            Self::Pcma => "pcma",
            Self::None => "none",
            Self::Unsupported => "unsupported",
            Self::Unavailable => "unavailable",
        }
    }
}
pub(super) fn supports_pcma(codec: &str, rate: u32, channels: Option<u16>) -> bool {
    codec.eq_ignore_ascii_case("pcma") && rate == 8000 && channels.unwrap_or(1) == 1
}
pub(super) fn pcma_duration(bytes: usize) -> Option<Duration> {
    (1..=8000)
        .contains(&bytes)
        .then(|| Duration::from_nanos(bytes as u64 * 1_000_000_000 / 8000))
}
pub(super) fn pcma_gap(previous_end: Option<i64>, timestamp: i64) -> Option<Duration> {
    let samples = timestamp.checked_sub(previous_end?)?;
    if !(1..=8000).contains(&samples) {
        return None;
    }
    pcma_duration(samples as usize)
}
/// Guard compatibility with video-only clients before adding an audio sender.
/// The full offer is also validated by the WebRTC SDP parser.
pub(super) fn accepts_pcma(sdp: &str) -> bool {
    let mut active = false;
    let mut formats: Vec<&str> = Vec::new();
    let mut pcma = false;
    let mut receive = true;
    for line in sdp.lines().map(str::trim).chain(std::iter::once("m=end")) {
        if line.starts_with("m=") {
            if active && pcma && receive {
                return true;
            }
            let fields: Vec<_> = line.split_whitespace().collect();
            active = fields.first() == Some(&"m=audio")
                && fields
                    .get(1)
                    .and_then(|port| port.parse::<u16>().ok())
                    .is_some_and(|port| port > 0);
            formats = fields.into_iter().skip(3).collect();
            pcma = formats.contains(&"8");
            receive = true;
        } else if active {
            if line == "a=sendonly" || line == "a=inactive" {
                receive = false;
            }
            if let Some(value) = line.strip_prefix("a=rtpmap:") {
                if let Some((payload, encoding)) = value.split_once(' ') {
                    if formats.contains(&payload)
                        && (encoding.eq_ignore_ascii_case("PCMA/8000")
                            || encoding.eq_ignore_ascii_case("PCMA/8000/1"))
                    {
                        pcma = true;
                    }
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcma_requires_the_advertised_g711_format() {
        assert!(supports_pcma("pcma", 8000, Some(1)));
        assert!(supports_pcma("PCMA", 8000, None));
        for (codec, rate, channels) in [
            ("mpeg4-generic", 8000, Some(1)),
            ("pcma", 16000, Some(1)),
            ("pcma", 8000, Some(2)),
        ] {
            assert!(!supports_pcma(codec, rate, channels));
        }
    }
    #[test]
    fn encoded_samples_determine_audio_packet_duration() {
        assert_eq!(
            pcma_duration(160),
            Some(std::time::Duration::from_millis(20))
        );
        assert_eq!(
            pcma_duration(80),
            Some(std::time::Duration::from_millis(10))
        );
        assert_eq!(pcma_duration(0), None);
        assert_eq!(pcma_duration(8001), None);
    }
    #[test]
    fn audio_clock_preserves_bounded_loss_gaps() {
        assert_eq!(pcma_gap(Some(800), 960), Some(Duration::from_millis(20)));
        assert_eq!(pcma_gap(Some(800), 800), None);
        assert_eq!(pcma_gap(Some(800), 700), None);
        assert_eq!(pcma_gap(None, 0), None);
        assert_eq!(pcma_gap(Some(0), i64::MAX), None);
    }
    #[test]
    fn only_receiving_clients_with_pcma_can_receive_the_audio_track() {
        assert!(accepts_pcma(
            "v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111 8\r\na=recvonly\r\n"
        ));
        for sdp in [
            "m=video 9 UDP/TLS/RTP/SAVPF 102",
            "m=audio 0 UDP/TLS/RTP/SAVPF 8",
            "m=audio 9 UDP/TLS/RTP/SAVPF 111",
            "m=audio 9 UDP/TLS/RTP/SAVPF 8\na=sendonly",
            "m=audio 9 UDP/TLS/RTP/SAVPF 8\na=inactive",
        ] {
            assert!(!accepts_pcma(sdp));
        }
    }
}
