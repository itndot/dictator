# Test audio
`ru1.f32` and `ja1.f32` are 16 kHz mono little-endian float32 clips, synthesised with the macOS `say` command (a Russian greeting starting with «Привет» and a Japanese one containing «おはよう»). They are used by `core/tests/regression.rs`, which skips itself when the models are missing.
To make your own: `say -v <voice> -o x.aiff "text"` then `afconvert -f WAVE -d F32@16000 -c 1 x.aiff` and strip the header (or `ffmpeg -i x.aiff -ar 16000 -ac 1 -f f32le x.f32`).
