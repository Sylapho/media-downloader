Synthetic one-second 64×64 test pattern and 440 Hz tone, generated for this project
with FFmpeg 8.0.1. No third-party media or network source is required.

`sample.mp4` contains H.264 video and AAC audio. `sample.mpd` exposes the same
streams as separate DASH representations with initialization and media segments
to exercise merging. The static manifest refers only to files in this directory. The Rust HTTP fixture
serves an explicit allowlist on an ephemeral loopback port; it is test-only.
Path prefixes (`/truncated/`, `/slow/`, `/corrupt/`) inject faults into the segments
the manifest references, and `/malformed.mpd` is an invalid manifest; see
[docs/TESTING.md](../../../../docs/TESTING.md).
