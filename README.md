# MP3ToText Subtitles

A Rust command-line tool for checking SubRip (.srt) subtitles, shifting timestamps, and converting SRT to WebVTT. Export an SRT file with [MP3ToText](https://mp3totext.io/) or another transcription tool, then process it locally with this CLI.

## Install

Use Rust 1.88 or newer. After the crate is published:

```sh
cargo install mp3totext-subtitles --locked
```

To install from a local checkout:

```sh
cargo install --path . --locked
```

## Examples

```sh
mp3totext-subtitles check examples/sample.srt
mp3totext-subtitles check ./exports
mp3totext-subtitles shift examples/sample.srt --offset-ms=-350 -o corrected.srt
mp3totext-subtitles convert corrected.srt --to vtt -o subtitles.vtt
```

- `check` accepts a file or a directory. Directory scans cover regular `.srt` files directly inside it. Overlaps produce warnings and allow a successful exit. Invalid timestamps, reverse timing ranges, or cues that start before the preceding cue cause a nonzero exit.
- `shift` accepts a signed offset in milliseconds and stops if any timestamp would move below zero or exceed the supported range.
- `convert` writes WebVTT with the original cue order and line breaks. It treats text as literal text and rejects zero-duration cues because WebVTT requires a positive duration.
- Input must be UTF-8, with or without BOM. LF and CRLF line endings are accepted. Outputs use UTF-8 and LF. Both writing commands require a new output path and refuse to overwrite a file.

The CLI works with exported subtitles and runs locally without Python, FFmpeg, models, or credentials. License: MIT.
