# Changelog

## Unreleased

- `interplay-acm`: ACM encoding and decoding and WAVC headers as a library with no dependencies. Block decoding starts
  playback before a whole stream is decoded and can rewind without allocating.

## 0.4.0

- `lip`: a voice held 0.15 s or more in a pause between the text's words (a drawn-out vowel, a word the text lacks)
  moves the mouth; a breath does not. A word that runs on into a pause keeps its shape.
- `lip --msg` takes several files and directories; the first naming a sound gives its line, so transcripts override the
  dialog.
- Russian: bracketed noises (`(вздыхает)`) are noises, emphasis in capitals is read as a word, abbreviations are spelled
  out, `$` amounts are read in dollars. Drawn-out words ("Нууу") in every translation.
- A sound whose header gives a rate above 768 kHz is refused as damaged; for lip sync, its analysis took memory and time
  in proportion to the rate.
- `check` given a directory twice, or one inside another it is given, checks each file once.
- A lip file for a sound whose name is not plain ASCII no longer gets a wrong-name error from `check`.
- A pronunciation download longer than the file it should be is reported as such, not as a failed download.
- 32-bit Windows: a damaged lip file whose counts call for more than 4 GiB is reported as truncated; it stopped ipsdoc.

## 0.3.0

- `lip`, `check` and `info`: translated dialog, `--lang` (cs, fr, de, hu, it, pl, pt, ru, es, sv, vi). Pronunciation
  data from eSpeak NG, downloaded once per language.
- Releases: one file per platform, plus `LICENSE`, `THIRD-PARTY-NOTICES.txt` and `SHA256SUMS`.

## 0.2.0

- Rewritten as one self-contained program: no `snd2acm.exe`, Python or Wine.
- New commands: `convert` (ACM, WAVC, WAV, Ogg Vorbis; reads FLAC, MP3, AAC, ALAC, raw PCM), `info`, `check`, `repair`,
  `lip`.
- ACM and WAVC output is lossless. ACM decoding matches the games.

## 0.1 to 0.1.12

- Python wrapper around `snd2acm.exe`.
