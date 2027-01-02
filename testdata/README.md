# Test audio
`ru1.f32` and `ja1.f32` are 16 kHz mono little-endian float32 clips, synthesised with the macOS `say` command (a Russian greeting starting with «Привет» and a Japanese one containing «おはよう»). They are used by `core/tests/regression.rs`, which skips itself when the models are missing.
To make your own: `say -v <voice> -o x.aiff "text"` then `afconvert -f WAVE -d F32@16000 -c 1 x.aiff` and strip the header (or `ffmpeg -i x.aiff -ar 16000 -ac 1 -f f32le x.f32`).

`ru1.mp3`, `ru1.m4a`, `ru1.flac` and `ru1.opus` are the same Russian clip encoded with ffmpeg (mp3 48 kbit/s, AAC 48 kbit/s, FLAC, Opus 24 kbit/s). They are used by `apps/desktop/tests/transcribe-cli.sh` (`dictator --transcribe`); `.opus` is decoded through ffmpeg when it is installed, the other formats by the built-in decoder.
