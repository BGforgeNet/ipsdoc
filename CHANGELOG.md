# Changelog

## Unreleased

- `lip`: speech the text lacks inside a line (a laugh, a stutter, a drawn-out vowel) moves the mouth; a breath does not.
  A word that runs on into a pause keeps its shape.
- `lip --msg` takes several files and directories; the first naming a sound gives its line, so transcripts override the
  dialog.
- Russian: bracketed noises (`(вздыхает)`), emphasis in capitals and `$` amounts read as said. Drawn-out words ("Нууу")
  in every translation.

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
