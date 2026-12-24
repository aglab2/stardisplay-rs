using System;
using System.Drawing;
using System.IO;

namespace StarDisplay
{
    static class Resource
    {
        public static string Root;
        public static Bitmap gold_star { get { return new Bitmap(Path.Combine(Root, "StarManager/images/gold_star.png")); } }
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
