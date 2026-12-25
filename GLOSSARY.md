# Star Display

Star Display shows a player's progress through a Super Mario 64 hack while they play it, and can share that progress with other players.

## Language

### Game

**Hack**:
The SM64 ROM being played, identified by its internal name. The unmodified game counts as a hack.
_Avoid_: ROM, game

**Save File**:
One of the in-game slots A to D, holding the player's stars, progress flags and coin scores.
_Avoid_: File, stars, EEPROM

**Session**:
One attachment to one running emulator. It ends when the emulator exits or can no longer be read.
_Avoid_: Process, connection, magic

### Display

**Layout**:
A description of which stars a **Hack** has and how they are arranged on screen.
_Avoid_: Layout description

**Group**:
A titled block of **Courses** placed on one side of a **Layout**. It may have no courses and serve only as a line of text.
_Avoid_: Course description, secret description, column

**Course**:
One labelled row of stars in a **Group**. It need not be a course in the game: "Overworld Stars" is also a Course.
_Avoid_: Line, stars line

**Arrangement**:
How a **Layout** is placed on screen: the way of Parallel Launcher or that of Star Display. Turning the first into the second is called fitting.
_Avoid_: Style, native layout

### Sharing

**Room**:
The players sharing progress through one server under one category name. Joining a Room replaces the player's **Save File** with the Room's progress.
_Avoid_: Category, sync
