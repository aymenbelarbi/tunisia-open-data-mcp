# Launch film

This record says what the launch film of version 1.0.0 shows, which of its content is real
output of the programs, where each asset came from and how to render the film again. The film
runs 56 seconds and was made on 2026-12-21, the date of the release.

![The closing card of the film: the name Tunisia Open Data MCP beside a red point, the positioning line, the words Now available, version 1.0.0, the date 21 December 2026 and the repository address.](../assets/launch/tunisia-open-data-mcp-launch-poster.jpg)

## Contents

- [The files](#the-files)
- [What the film shows](#what-the-film-shows)
- [What is real in it](#what-is-real-in-it)
- [The positioning line](#the-positioning-line)
- [Design, sound and licences](#design-sound-and-licences)
- [Render it again](#render-it-again)
- [How the README shows it](#how-the-readme-shows-it)
- [What was checked, and what was not](#what-was-checked-and-what-was-not)

## The files

Everything is under `docs/assets/launch/`.

| File | What it is |
|---|---|
| [`tunisia-open-data-mcp-launch.mp4`](../assets/launch/tunisia-open-data-mcp-launch.mp4) | The film: H.264 High, 1920×1080, 30 frames a second, 1,680 frames, 56 seconds, with AAC stereo sound at 48 kHz. It is 6,551,269 bytes, and its index comes first, so it plays while it downloads. |
| [`tunisia-open-data-mcp-launch-poster.jpg`](../assets/launch/tunisia-open-data-mcp-launch-poster.jpg) | The poster: the closing card, which is also the first frame of the file. |
| [`tunisia-open-data-mcp-launch-poster-play.jpg`](../assets/launch/tunisia-open-data-mcp-launch-poster-play.jpg) | The cover the README shows: the announcement frame with a play control drawn on it. |
| [`stills/seven-portals.jpg`](../assets/launch/stills/seven-portals.jpg) | The frame at 14.6 seconds. It opens "The portals" in the README. |
| [`stills/one-interface.jpg`](../assets/launch/stills/one-interface.jpg) | The frame at 22.5 seconds. It opens "Connect it to your assistant". |
| [`stills/read-an-answer.jpg`](../assets/launch/stills/read-an-answer.jpg) | The frame at 32.6 seconds. It opens "How to read an answer". |
| [`stills/ask-a-question.jpg`](../assets/launch/stills/ask-a-question.jpg) | The frame at 40.2 seconds. It opens "Ask a first question". |
| `docs/assets/launch/film/film.html` | The whole film as one page. Every frame is a function of time. |
| `docs/assets/launch/film/render.cjs` | Takes the frames, 30 for each second. |
| `docs/assets/launch/film/encode.sh` | Encodes the frames and the score into the file. |
| `docs/assets/launch/film/poster.cjs` | Makes the README cover from one frame. |
| `docs/assets/launch/film/widget-host.js` | Stands in for an MCP Apps client, so the project's table preview draws inside the film. |
| `docs/assets/launch/film/data/` | The outline of the map and the captured replies the film shows. |
| `docs/assets/launch/film/capture/` | The scripts that captured the replies and cut the outline. |
| `docs/assets/launch/film/audio/` | The score, written as code, and its cue sheet. |
| `docs/assets/launch/film/fonts/` | Geist and Geist Mono, with their licence. `scripts/render-diagrams.sh` draws the documentation's diagrams from the same files. |
| `docs/assets/launch/film/copy-deck.txt` | Every line of text on screen. |

## What the film shows

One idea runs through it: one point of access. A red point appears at Tunis, and the map of
Tunisia grows from it in dots. The point then becomes the hub between an assistant and seven
portals, the status light of the server in a client, and the mark beside the name.

| Time | Scene | On screen |
|---|---|---|
| 0 to 8 s | The announcement | "Tunisia's open data. One point of access.", then the name and the positioning line |
| 8 to 16 s | The opportunity | "Seven public portals. Thousands of datasets.", the seven portals by name and address, then "Your AI assistant could read them all." |
| 16 to 26 s | The solution | The point joins an assistant to the seven portals, one sentence says what MCP is, and three counts appear: 7 portals, 8 servers, 35 tools |
| 26 to 42 s | The demonstration | Two questions, the tool calls they lead to and the results: 19 museums on the map, then a table of olive oil exports |
| 42 to 48 s | Who it is for | Developers, assistants that name their sources and researchers, then "Read-only. Open source, Apache-2.0. No account, no key." |
| 48 to 56 s | The launch | The name, the positioning line, "Now available", v1.0.0, 21 December 2026 and the repository address |

The closing card says "Now available: v1.0.0". Version 1.0.0 was built and handed to the owner
on 2026-12-21. Its tag and its release page are the owner's step, item OA-01 of the
[owner page](../01-program/OWNER-ACTIONS.md), so the card is true once that step is done.

## What is real in it

The demonstration shows replies of `tn-opendata-mcp` 1.0.0, the x86_64 program of the release
build of commit `bf4a9ff`. `docs/assets/launch/film/capture/capture_demo.py` started the
program, sent it the calls below over stdio on 2026-12-21 and saved each reply. The portals
answered live. `build_demo_data.py`, beside it, then cut the replies down to what fits on
screen: it copies values and adds none.

| On screen | The call | What the reply held |
|---|---|---|
| "Where are Tunisia's museums?" | `find_cultural_sites` with `query: "musee"`, at 18:04 UTC | 19 places with coordinates, from two datasets of openculture.gov.tn, and three caveats, one of them that the portal serves plain HTTP |
| "Show olive oil exports by year." | `search_tunisian_open_data` with `query: "huile d'olive"` | 32 datasets matched on data.gov.tn. The first is `tn-exportation-huile-olive-conditionnee` |
| | `get_dataset_metadata` for that dataset | Its title, its publisher `ministere-industrie` and the licence identifier the publisher states |
| | `read_tabular_resource` for its spreadsheet, at 18:04 UTC | Three columns and ten rows, 2005 to 2014 |

Three things on screen are drawn for the film and are not output:

- **The assistant panel.** It is not a screenshot of any assistant, and no assistant was run.
  The questions are the film's wording. The calls under them are the calls that were sent.
- **The map.** The 19 points sit at the coordinates the reply gave, on an outline drawn for the
  film.
- **The spinner and the tick beside each call.** They show order, not measured time.

The table is not drawn for the film. It is the project's own preview page,
`crates/tn-ckan-server/widget/table.html`, given the captured reply by `widget-host.js`, which
stands in for the client such a page talks to. The film's colours reach it the way a client's
theme would.

The three counts in the solution scene are the tree's. The film names seven portals, and on
the day it was made two of them could not be read: the transport catalogue accepted no
connection, and INS refused every request
([`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md#portals-that-are-unavailable)).
The demonstration calls only portals that answered.

## The positioning line

"The first all-in-one MCP for Tunisia's open data" is the owner's positioning for the release.
What backs "all-in-one": one project reads seven portals through one protocol, and one of its
programs, `tn-opendata-mcp`, reads four of them through one interface.

"First" was not established. On 2026-12-21 GitHub's repository search was asked for
`tunisia mcp`, `tunisie mcp`, `data.gov.tn mcp`, `tunisian open data mcp`, `agridata mcp` and
`ins tunisia mcp`. It returned nine other public repositories whose description offers
Tunisian public or official data through MCP. The earliest was created on 2026-04-05. By
their descriptions, six serve one source, two serve more than one, and one serves business
reference data for three countries. None describes seven portals. Their code was not read.
This repository was created on 2026-07-31 and became public on 2026-12-21.

The line also opens the README, by the owner's choice.

A cut without the word renders from the same source: `--tagline plain` writes "The all-in-one
MCP for Tunisia's open data." in its place.

## Design, sound and licences

- **Colour.** A near-black ground (`#0A0B0D`), off-white text (`#F2F1EE`), grey second text
  (`#A7ACB5`) and one accent, the red of the Tunisian flag (`#E70013`). Against the ground the
  two text colours measure 17.4 to 1 and 8.6 to 1. The red carries no text except the white
  version number on its chip, at 4.8 to 1.
- **Type.** Geist and Geist Mono, under the SIL Open Font License 1.1. The files are the Latin
  variable fonts of the Fontsource packages, and the licence text is beside them.
- **Map.** The outline of Tunisia comes from Natural Earth's 1:10m countries, which are in the
  public domain, through the `world-atlas` package. The film draws it as 1,473 dots.
- **Motion.** Text and cards enter on one spring of half a second and leave in 0.35 seconds.
  The map, the lines and the dots take from 0.35 seconds to one second. Cuts fall on the bar
  lines of the score.
- **Sound.** The score is code: `score.py` synthesises it with numpy and uses no recording and
  no sample. It runs at 120 beats a minute for 28 bars in A minor, and measures −16.1 LUFS
  integrated with a peak of −2.8 dBFS. Running the script again gives the same file, byte for
  byte.
- **Words.** The film has no narration, so it has no subtitle file. Its text is in
  `copy-deck.txt`.

## Render it again

The renderer needs Node.js with Playwright and its Chromium, `ffmpeg`, and Python 3 with
numpy. From `docs/assets/launch/film/`:

```sh
python3 audio/score.py audio/cues.json /tmp/score.wav    # the score
node render.cjs --out /tmp/frames --workers 4            # all 1,680 frames
./encode.sh /tmp/frames /tmp/score.wav /tmp/film.mp4     # the file
node render.cjs --stills 5.5,31.5,54 --out /tmp/stills   # single frames, by second
node poster.cjs /tmp/frames/f_00165.png /tmp/cover.jpg   # the README cover
node render.cjs --stills 14.6,22.5,32.6,40.2 --out /tmp/stills   # the four README stills
ffmpeg -i /tmp/stills/s_00_14_6.png -q:v 2 -pix_fmt yuvj444p seven-portals.jpg   # one of them as JPEG
```

On the machine that made the film, the frames took 48 seconds with four workers. The delivered
file has one more step: frame 0 is replaced by frame 1620, the closing card, so that a player
shows the poster before it plays. `--tagline plain` renders the cut without the word "first".

To capture the replies again, unpack a release archive and run the two scripts in
`capture/`. The portals answer with what they hold that day, so the figures can change:

```sh
mkdir -p /tmp/replies
python3 capture/capture_demo.py /path/to/tn-opendata-mcp /tmp/replies
python3 capture/build_demo_data.py /tmp/replies data
```

The outline in `data/tunisia.json` came from `capture/tunisia.mjs`, which needs the npm
packages `world-atlas` and `topojson-client`.

## How the README shows it

The README shows the cover as a picture between two `launch-film` markers, after the
positioning line and before the quick links. Selecting the cover opens the film in the
browser's own player.

The cover links to a copy of the committed file that the jsDelivr CDN serves from this
repository, pinned to the commit that put the film on `main`:

```text
https://cdn.jsdelivr.net/gh/aymenbelarbi/tunisia-open-data-mcp@5e47778cbbeefe0c8e0a2f842ab7cd36f2a4303a/docs/assets/launch/tunisia-open-data-mcp-launch.mp4
```

jsDelivr mirrors the files of public GitHub repositories, so nothing was uploaded to it. A
link to the file's own page on GitHub would not play the film. On 2026-12-21 that page said
the file was too big to show and offered it as a download, and GitHub's raw address sent it
as a download as well.

The film does not play inside the README. GitHub's documentation says an MP4 of up to 10 MB
can be attached to an issue, a pull request or a comment in the browser, and recommends
H.264; the film is 6.6 MB of H.264. An attached file gets an address under
`github.com/user-attachments/`, and a README that carries such an address on a line of its
own is reported to show a player. That was not tried here: it takes a browser signed in to
GitHub, which the session that made the film did not have. It is item OA-44 of the
[owner page](../01-program/OWNER-ACTIONS.md).

The CDN belongs to a third party. If it stops serving the file, the cover still shows and its
link fails; the film stays in the repository under [The files](#the-files).

Four frames of the film also open the README sections they illustrate: the portals, connecting
an assistant, a first question and reading an answer. Each is a still under
`docs/assets/launch/stills/`, rendered from the film project by the command above, and each
has alt text that says what the frame shows. The 46.9-second frame, which names who the
project is built for, was left out: the README has no section on that.

The archive README carries no film and no still. `scripts/readme-for-archive.sh` drops what
stands between the markers and every line that shows a picture from `docs/assets/launch/`,
because an archive holds no picture but the diagrams, and the test
`the_archive_readme_carries_no_launch_film` holds that.

## What was checked, and what was not

Checked on 2026-12-21:

- 36 stills, covering every scene and every transition, were looked at. What they showed
  wrong was fixed before the final render.
- The file was read with `ffprobe`, which gave the figures under [The files](#the-files).
  Frames pulled from it at 0, 5.5, 31.5 and 39.6 seconds showed what the plan puts there.
- Every line of text went through a copy checker and a claims scan. The one flag was fixed,
  and the scan marked the positioning line as a claim that needs evidence
  ([above](#the-positioning-line)).
- Four stills were rendered from this folder and compared with the delivered frames. Two were
  identical byte for byte, and two differed in fewer than 200 of about two million pixels.
- The score was generated again from this folder and matched, byte for byte, the WAV that went
  into the film. The WAV is not kept in the repository; `score.py` writes it.
- The capture scripts were run again at 20:38 UTC. Of the 167 values they produce, 163 matched
  the film's data. The 4 that differed were the times of the calls.
- The address the cover links to answered with the type `video/mp4`, accepted a request for a
  byte range, and served the committed file byte for byte.
- A headless Chromium 158 opened that address the way a click on the cover does. Its player
  loaded the film as 56 seconds of 1920×1080 video and played it: the position moved from
  3.5 to 6.5 seconds in three seconds, and a screenshot showed the announcement frame.
- The README was read back from GitHub on `main`: the title, the positioning line, the cover,
  the quick links and the description, in that order.

Not checked:

- Nobody listened to the score. Its loudness and its peak were measured.
- No person watched the film play from start to end, in a browser or on a phone. It was
  reviewed as stills, and a browser with no one watching played three seconds of it.
- The cover was not selected on GitHub's own page, which the session that made the film
  cannot open. The link it carries was opened directly.
- Nobody outside the session that made it reviewed it.
