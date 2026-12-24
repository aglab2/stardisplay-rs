# Layouts follow the Parallel Launcher model

A **Layout** is held in the shape of Parallel Launcher's advanced format (**Groups** of **Courses**, with stars in any number of save bytes), even though Star Display's own `.jsml` files are two flat lists of lines. Every `.jsml` fits in the advanced model but not the other way round, and full support for advanced layouts is planned.

Only `.jsml` is written, and it must stay readable by the C# version. Advanced layouts are read only.

## Consequences

- Saving an advanced layout as `.jsml` loses the top and bottom groups and all but the first byte of each course.
- The display shows only what the C# version could, although the model holds more.
