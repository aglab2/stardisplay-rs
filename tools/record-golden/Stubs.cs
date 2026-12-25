using System;
using System.Drawing;
using System.IO;
using System.Linq;

namespace StarDisplay
{
    static class Resource
    {
        public static string Root;
        public static Bitmap gold_star { get { return new Bitmap(Path.Combine(Root, "StarManager/images/gold_star.png")); } }
    }

    // Host memory of an emulator: every console word is little-endian
    public class FakeProcess
    {
        public byte[] Ram = Enumerable.Repeat((byte)0x11, 0x400000).ToArray();
        public bool WriteBytes(IntPtr addr, byte[] data) { data.CopyTo(Ram, (int)addr); return true; }
    }

    // run.sh adds the writing functions of MemoryManager to this class
    public partial class SaveWriter
    {
        public FakeProcess Process = new FakeProcess();
        public int FileLength = 0x70;
        public byte[] Stars;
        public bool isDecomp, isStarsInvalidated, isInvalidated;
        IntPtr filePtr = new IntPtr(0x207700), starsCountPtr = new IntPtr(0x33B218);
        IntPtr areaPtr = new IntPtr(0x33B249), spawnPointPtr = new IntPtr(0x33B248), levelSpawnPtr = new IntPtr(0x33B24A);
        IntPtr hpPtr = new IntPtr(0x33B21C), menuModifierPtr = new IntPtr(0x33B23A), spawnStatusPtr = new IntPtr(0x33B24B), igtigtPtr = new IntPtr(0x33B26A);

        public uint Word(int addr) { return BitConverter.ToUInt32(Process.Ram, addr); }
        public byte[] File()
        {
            var file = new byte[FileLength];
            for (int i = 0; i < FileLength; i++) file[i] = Process.Ram[0x207700 + (i ^ 3)];
            return file;
        }
    }

    public class GraphicsManager
    {
        public Graphics graphics;
        public FontFamily FontFamily;
        public float DrawFontSize, Width, SWidth, SHeight, HalfWidth;
        public void DrawByte(byte stars, int line, bool secret, byte mask, bool extra) { }
    }

    static class GraphicsExtensions
    {
        public static void DrawStringWithOutline(this Graphics g, string s, FontFamily f, float size, Brush b, Pen p, RectangleF r, StringFormat fmt) { }
    }

    static class MemoryManager
    {
        static public int countStars(byte stars, int maxStar)
        {
            int answer = 0;
            for (int i = 0; i < maxStar; i++)
                answer += ((stars & (1 << i)) == 0) ? 0 : 1;
            return answer;
        }

        public static Bitmap FromRGBA16(byte[] data)
        {
            Bitmap picture = new Bitmap(16, 16);
            for (int i = 0; i < 16; i++)
            {
                for (int j = 0; j < 16; j++)
                {
                    int offset = (16 * j + i) * 2;
                    int colorARGB = (data[offset + 1] & 0x01) * 255 << 24
                        | (data[offset] & 0xF8) << 16 | (data[offset] & 0xE0) << 11
                        | (data[offset] & 0x07) << 13 | (data[offset] & 0x07) << 8
                        | (data[offset + 1] & 0xC0) << 5
                        | (data[offset + 1] & 0x3E) << 2 | (data[offset + 1] & 0x38) >> 3;

                    Color c = Color.FromArgb(colorARGB);
                    picture.SetPixel(i, j, c);
                }
            }
            return picture;
        }
    }
}
