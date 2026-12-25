# Layouts follow the Parallel Launcher model

A **Layout** is held in the shape of Parallel Launcher's advanced format (**Groups** of **Courses**, with stars in any number of save bytes), even though Star Display's own `.jsml` files are two flat lists of lines. Every `.jsml` fits in the advanced model but not the other way round.

A Layout from Parallel Launcher can be shown in two **Arrangements**, and the user picks one in the Layout menu. The default is that of Parallel Launcher, copied from its `star-display-widget.cpp`: stars without gaps, labels to the left of them, titles centered, top and bottom Groups across both columns. The other one fits it into the rows of Star Display.

## Consequences

- Fitting keeps every star, but takes more rows: each further byte gets its own, and so does a label of more than two characters. Top and bottom Groups go into the left column.
- Only fitted Layouts can be edited line by line. Editing a line makes the fitting permanent; looking at the editor does not.
- A Layout is saved as it is shown: in the advanced format, or as `.jsml`, which must stay readable by the C# version. Both go into a `.jsml` file, because the content tells them apart. Icons are written as PNG, reduced if they exceed the limit of the format.
- The `format` of a Layout is kept but not used. The save buffer is found in the memory of the game, so `slots_start`, `slot_size` and `active_bit` have no effect, and stars past the end of the file found there are never collected.
