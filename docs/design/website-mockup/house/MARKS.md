# Laftly marks built into the hero scene — PRIVATE

Keep this file out of anything the website ships. It is the record that lets Laftly show a copied picture or clip is ours.
Source: `src/marks.py` (visible marks), `src/house.py` `CODE` / `PK` (fence code), `SHINGLE_SEED` (roof layout). Added December 22, 2026.

## Visible marks: the logo's two-timber joint, as parts of the home

| # | Name in scene | What it is | Where (metres, scene axes) | Size | Material | Shots that hold it |
|---|---|---|---|---|---|---|
| 1 | `m_garage` | carved ornament over the garage door, between the carriage lamps | x -2.5, garage front, z 2.40 | 0.34 m | oak, 22 mm proud of the siding | W, G (every garage frame), push-in, pull-back, finale |
| 1b | `m_garage_pier` | carved ornament on the garage's left pier, under the carriage lamp | x -4.5, garage front, z 1.22 | 0.32 m | oak | G (every garage frame, plain to see), W |
| 1c | `m_utility` | oak ornament on the utility room's left wall, above the mop | y 2.95, z 1.77 | 0.30 m | oak | heater push-in, W |
| 2 | `m_mailbox` | relief on the mailbox's right side | x -0.2, y -6.67, z 1.125 | 0.19 m | brass | G (centre foreground, in front of the toolbox), W |
| 3 | `m_paving` | the threshold paving at the living room's open edge is cut to the joint (two stones) | x 6.22, y -0.52, ground | 1.05 m | stone | W, lamps push-in, AC push-in, gate push-in, finale |
| 4 | `m_base_front_r`, `m_base_front_l`, `m_base_right` | maker's inlays in the oak base | front edge at x 7.6 and x -3.6; right edge at y 0.4 | 0.42 m | brass, flush | W, G (left one), gate, AC, finale |
| 5 | `m_sidewall` | ornament on the right side wall above the temperature dial | y 1.12, z 2.74 | 0.36 m | oak | AC push-in, W |
| 6 | `m_print_loft` | the framed print in the loft is the joint | x 7.5, back wall, z 4.22 | 0.36 m | evergreen on paper | fan push-in, W, G (loft visible behind) |
| 7 | `m_headboard` | inlay in the bed's headboard, part hidden by the pillows | x 4.3, z 4.23 | 0.30 m | brass | fan push-in, W |
| 8 | `m_island` | raised panel carving on the kitchen island, tone on tone, part hidden by the stools | x 3.6, z 0.65 | 0.26 m | same evergreen paint as the cabinet | heater push-in, lamps push-in, W |
| 9 | `m_print_living` | the middle picture over the sofa is the joint | x 6.85, back wall, z 1.83 | 0.38 m | ochre on paper | lamps push-in, W (once the lamps are on) |
| 10 | `m_gate` + `m_gate_board` | latch board across the gate with a small joint; it sags and swings with the gate | x 6.1, z 0.52 | 0.15 m | brass on painted board | gate push-in, W |

Nothing is on the van, the figure, the toolbox, the stepladder or any quote card. No words anywhere.
The plainest ones to point at: the garage ornament (1), the two prints (6, 9) and the base inlays (4).

## Marks that do not look like marks

- **Fence code.** The 64 front pickets are not random heights: each is 18 mm high or 18 mm low, reading left to right as the bits of the bytes `Laftly` then `La` (most significant bit first; high = 1). `house.PK` holds the sequence when the scene is built. Readable only in close, full-size frames of the fence (gate push-in, stills); it will not survive small or heavily compressed copies.
- **Roof layout.** Shingle tab offsets and lifts come from four fixed seeds (`SHINGLE_SEED` in `house.py`: 171, 843, 479, 917). Any frame can be re-rendered from source and laid over a suspect copy; the tabs will line up only if it is ours.
- **The source itself.** The whole scene is procedural from `src/*.py`; being able to re-render any frame, from any angle, pixel for pixel, is the strongest proof of origin.

## What this does and does not do (honest)

- Cropping cannot remove all of them from any shot: each view holds at least two, on different sides of the frame, and several sit on the subject itself (over the garage door, on the gate, behind the bed, over the sofa).
- Painting them out is possible for a determined editor on a still. In motion it is much harder: the gate mark moves, the island and headboard marks are partly hidden, the garage ornament is crossed by the moving door and the figure.
- None of this is cryptographic. No invisible pixel watermark was added: such marks are usually destroyed by the scaling and re-encoding a copier would do anyway, and I could not test one here.
