# The core sees whole words at real N64 addresses

Emulators store console memory as little-endian 32-bit words, so a byte at N64 address `A` sits at host offset `A ^ 3`. The C# code uses host offsets everywhere and reverses bytes case by case. Here, `N64Memory` only transfers whole, aligned 32-bit words holding the values the game sees, and every address in the core is a real N64 address that can be looked up in the decomp.

## Consequences

- Byte addresses taken from the C# code must be XORed with 3. Its level address `0x32DDFA` is `0x32DDF9` here. Aligned words keep their address.
- Changing one byte or halfword means reading a word, changing it and writing it back. The game can change the rest of that word in between, so writes should cover the smallest number of words.
