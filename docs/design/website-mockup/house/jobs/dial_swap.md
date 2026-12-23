# Dial swap: apply ONLY after dialfix.py has patched every story frame and still

In `src/house.py`, function `thermometer`, replace the line

    for (f0, f1, col) in ((0.0, 0.42, '#245849'), (0.44, 0.64, '#C8A24E'), (0.66, 1.0, '#B8402E')):

with

    for (f0, f1, col) in ((0.0, 0.34, '#B8402E'), (0.36, 0.56, '#C8A24E'), (0.58, 1.0, '#245849')):

and add, at module level just above `def thermometer`:

    DIAL_SWAPPED = True        # red is now on the side the needle rests on when the unit is dead

Nothing else. `stage.PAIR` reads `house.DIAL_SWAPPED` and drops its still-only needle override by itself, so `ac_broken` / `ac_fixed` come out
right before and after the swap. `dialfix.py` only swaps the colours of the two outer arcs (their extents stay 42% and 34%), so a frame patched by
dialfix and a frame drawn after this change differ slightly in arc lengths: use the line above only if every frame is redrawn; to match patched
frames exactly keep the extents and swap just the colours:

    for (f0, f1, col) in ((0.0, 0.42, '#B8402E'), (0.44, 0.64, '#C8A24E'), (0.66, 1.0, '#245849')):

(this second form is the one that matches dialfix pixel for pixel; prefer it.)
After the swap, never run dialfix.py again on new frames (it would swap them back): its markers in `wip/dial_done/` protect old frames only.
