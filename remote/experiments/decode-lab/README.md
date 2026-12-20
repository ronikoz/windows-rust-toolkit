# Windows H.264 decode experiment

From this directory with the pinned Rust toolchain and a trusted FFmpeg build supporting libx264, CUDA and CUVID, run

    cargo run --locked --offline -- "C:\Program Files\ShareX\ffmpeg.exe"

Rust pipes two seconds of synthetic 720p30 Annex B video through separate FFmpeg processes. The GPU path requires h264_cuvid and CUDA surfaces followed by hwdownload. The independent native H.264 decoder runs with hardware acceleration disabled. Any process failure, unexpected frame count, NV12 size or ordered SHA-256 mismatch fails the run.

Local run on RTX 3060 Ti with driver 610.88 and ShareX FFmpeg n9.0.2-982-g836df4e858-20261126 passed all 60 frames. FFmpeg reported HW cuda and SW nv12. This tests the FFmpeg CLI hardware path only. It includes CPU readback and does not measure latency or exercise RDP or rendering.
