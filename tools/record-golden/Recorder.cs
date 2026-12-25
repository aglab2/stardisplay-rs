using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using MIPSInterpreter;
using Newtonsoft.Json;

namespace StarDisplay
{
    static class Recorder
    {
        static string Hash(byte[] b)
        {
            using (var sha = SHA256.Create())
                return string.Concat(sha.ComputeHash(b).Select(x => x.ToString("x2")));
        }

        static byte[] Rgba(Bitmap b)
        {
            var o = new List<byte>();
            for (int y = 0; y < b.Height; y++)
                for (int x = 0; x < b.Width; x++)
                {
                    Color c = b.GetPixel(x, y);
                    // Colour under full transparency is meaningless and GDI+ versions differ on it
                    if (c.A == 0) o.AddRange(new byte[] { 0, 0, 0, 0 });
                    else o.AddRange(new[] { c.R, c.G, c.B, c.A });
                }
            return o.ToArray();
        }

        static string Rows(IEnumerable<LineDescriptionEx> rows)
        {
            var sb = new StringBuilder();
            foreach (var r in rows)
            {
                if (r is StarsLineDescription s)
                    sb.Append("S|" + s.text + "|" + s.offset + "|" + s.starMask + "|" + s.highlightOffset + "|" + s.highlightStarMask + "|" + (s.useExtraIcon ? 1 : 0) + "\n");
                else if (r is TextOnlyLineDescription t)
                    sb.Append("T|" + t.text + "\n");
                else
                    sb.Append("T|\n");
            }
            return sb.ToString();
        }

        static void Dump(string file)
        {
            byte[] raw = File.ReadAllBytes(file);
            var mem = new uint[0x100000];
            for (int i = 0; i < mem.Length; i++)
                mem[i] = (uint)(raw[4 * i] << 24 | raw[4 * i + 1] << 16 | raw[4 * i + 2] << 8 | raw[4 * i + 3]);
            var d = new DecompManager(mem);
            string res = d.gSaveBuffer.HasValue
                ? string.Format("{0:x}\t{1:x}\t{2:x}\t{3:x}", (uint)d.gSaveBuffer.Value, d.gSaveBufferSize, d.gSaveFileSize, d.VerificationOffset)
                : "none";
            Console.WriteLine("dump\t" + Path.GetFileName(file) + "\t" + res);
        }

        static string Try(Func<int> f)
        {
            try { return f().ToString(); } catch (Exception) { return "x"; }
        }

        static void Rom(string file)
        {
            string id = Hash(File.ReadAllBytes(file)).Substring(0, 16);
            var rm = new ROMManager(file);
            Func<List<uint>, string> hex = l => string.Join(",", l.Select(x => x.ToString("x")));
            var console = Console.Out;
            console.WriteLine("rom\t" + id + "\tname\t" + rm.GetROMName());
            console.WriteLine("rom\t" + id + "\tbehaviours\t" + hex(rm.GetRedsBehavAddresses()) + ";" + hex(rm.GetSecretsBehavAddresses()) + ";" + hex(rm.GetPanelsBehavAddresses()));
            var sb = new StringBuilder();
            for (int level = 0; level < 0x28; level++)
                for (int area = 0; area < 5; area++)
                    for (int star = 0; star < 8; star++)
                    {
                        string t = Try(() => rm.ParseReds(level, star, area)) + "/" + Try(() => rm.ParseSecrets(level, star, area)) + "/" + Try(() => rm.ParseFlipswitches(level, star, area));
                        if (t != "0/0/0") sb.Append(level + ":" + area + ":" + star + "=" + t + " ");
                    }
            console.WriteLine("rom\t" + id + "\tcollectables\t" + sb.ToString().Trim());

            var ld = LayoutDescriptionEx.GenerateDefault();
            Console.SetOut(TextWriter.Null);
            string masks;
            try { rm.ParseStars(ld); masks = string.Join(",", ld.courseDescription.Concat(ld.secretDescription).OfType<StarsLineDescription>().Select(s => s.starMask)); }
            catch (Exception) { masks = "x"; }
            Console.SetOut(console);
            console.WriteLine("rom\t" + id + "\tmasks\t" + masks);

            string icon;
            try { icon = Hash(Rgba(rm.GetStarImage())); } catch (Exception) { icon = "x"; }
            console.WriteLine("rom\t" + id + "\ticon\t" + icon);
        }

        static void Layout(string file)
        {
            string res;
            try
            {
                var json = File.ReadAllText(file);
                LayoutDescriptionEx ld = json.Contains("https://parallel-launcher.ca/layout/")
                    ? new LayoutDescriptionEx(JsonConvert.DeserializeObject<LayoutAdvanced>(json))
                    : JsonConvert.DeserializeObject<LayoutDescriptionEx>(json);
                ld.RecountStars();
                ld.Trim();
                string rows = Rows(ld.courseDescription) + "--\n" + Rows(ld.secretDescription);
                Save(Path.GetFileName(file), ld);
                res = ld.starsShown + "\t" + ld.starAmount + "\t" + (ld.useEmptyStars ? 1 : 0) + "\t"
                    + ld.goldStar.Width + "x" + ld.goldStar.Height + "\t" + Hash(Encoding.UTF8.GetBytes(rows)).Substring(0, 16);
            }
            catch (Exception e) { res = "error"; Console.Error.WriteLine(file + ": " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
            Console.WriteLine("layout\t" + Path.GetFileName(file) + "\t" + res);
        }

        static string Edited(LayoutDescriptionEx ld, Action<SaveWriter> edit)
        {
            var w = new SaveWriter { Stars = Enumerable.Range(0, 0x70).Select(i => (byte)(i * 37)).ToArray() };
            try { edit(w); } catch (Exception) { return "x"; }
            return Hash(w.File()).Substring(0, 16) + ":" + (w.Word(0x33B218) & 0xFFFF);
        }

        static void Save(string name, LayoutDescriptionEx ld)
        {
            var rows = ld.courseDescription.Concat(ld.secretDescription).OfType<StarsLineDescription>().ToList();
            string complete = Edited(ld, w => w.CompleteFile(ld));
            // As a click on every label does in MainWindow.EditFile
            string toggled = Edited(ld, w =>
            {
                foreach (var sld in rows)
                    for (int i = 0; i < ld.starsShown; i++)
                        if ((sld.starMask & (byte)(1 << i)) != 0) w.WriteToFile(sld.offset, i, ld);
            });
            var eeprom = new SaveWriter { Stars = Enumerable.Range(0, 0x70).Select(i => (byte)(i * 37 + int.Parse(ld.starAmount))).ToArray() };
            Console.WriteLine("save\t" + name + "\t" + complete + "\t" + toggled + "\t" + Hash(eeprom.GetEEPROMFileData()).Substring(0, 16));
        }

        static void Warp()
        {
            var w = new SaveWriter();
            w.WriteWarp(0x0A, 0x18, 0x02);
            var changes = Enumerable.Range(0, w.Process.Ram.Length / 4).Select(i => i * 4).Where(a => w.Word(a) != 0x11111111);
            Console.WriteLine("warp\t" + string.Join(",", changes.Select(a => a.ToString("x") + "=" + w.Word(a).ToString("x8"))));
        }

        // The loops of ColorPicker, which is a form and cannot be compiled here
        static Bitmap Recolor(Bitmap img, double expectedHue)
        {
            int r = 0, g = 0, b = 0;
            for (int i = 0; i < img.Width; i++)
                for (int j = 0; j < img.Height; j++)
                {
                    Color c = img.GetPixel(i, j);
                    r += c.R; g += c.G; b += c.B;
                }
            r /= img.Width * img.Height; g /= img.Width * img.Height; b /= img.Width * img.Height;
            ColorRGB.RGB2HSL(new ColorRGB(Color.FromArgb(r, g, b)), out double midHue, out double _, out double __);
            var newImg = new Bitmap(img);
            for (int i = 0; i < img.Width; i++)
                for (int j = 0; j < img.Height; j++)
                {
                    Color c = img.GetPixel(i, j);
                    ColorRGB.RGB2HSL(new ColorRGB(c), out double h, out double s, out double v);
                    h += expectedHue - midHue;
                    if (h < 0) h += 1;
                    if (h > 1) h -= 1;
                    Color o = ColorRGB.HSL2RGB(h, s, v);
                    newImg.SetPixel(i, j, Color.FromArgb(c.A, o.R, o.G, o.B));
                }
            return newImg;
        }

        static void Icons(string testIcon)
        {
            var ld = LayoutDescriptionEx.GenerateDefault();
            Console.WriteLine("default\t" + ld.starAmount + "\t" + Hash(Encoding.UTF8.GetBytes(Rows(ld.courseDescription) + "--\n" + Rows(ld.secretDescription))).Substring(0, 16));
            Save("default", ld);
            Warp();
            ld.goldStar = new Bitmap(testIcon);
            ld.GenerateDarkStar(); ld.GenerateInvertedStar(); ld.GenerateOutline();
            Console.WriteLine("icon\tsource\t" + Hash(Rgba(ld.goldStar)));
            Console.WriteLine("icon\tdark\t" + Hash(Rgba(ld.darkStar)));
            Console.WriteLine("icon\tinverted\t" + Hash(Rgba(ld.invertedStar)));
            Console.WriteLine("icon\toutline\t" + Hash(Rgba(ld.redOutline)));
            ld.useEmptyStars = true; ld.GenerateDarkStar();
            Console.WriteLine("icon\tempty alpha\t" + Hash(Rgba(ld.darkStar).Where((_, i) => i % 4 == 3).ToArray()));
            ld.SaturateStar();
            Console.WriteLine("icon\tsaturated\t" + Hash(Rgba(ld.goldStar)));

            var gold = new Bitmap(testIcon);
            foreach (double hue in new[] { 0.0, 0.3, 0.55, 0.95 })
                Console.WriteLine("icon\thue " + hue.ToString("0.00", System.Globalization.CultureInfo.InvariantCulture) + "\t" + Hash(Rgba(Recolor(gold, hue))));

            var back = JsonConvert.DeserializeObject<LayoutDescriptionEx>("{\"courseDescription\":[],\"secretDescription\":[],\"redOutline\":null}");
            Console.Error.WriteLine("null redOutline loads as: " + (back.redOutline == null ? "null" : "an icon, equal to gold star: " + (Hash(Rgba(back.redOutline)) == Hash(Rgba(Resource.gold_star)))));
        }

        static void Main(string[] a)
        {
            Console.OutputEncoding = new UTF8Encoding(false);
            Resource.Root = a[0];
            foreach (var f in a.Skip(2))
                switch (a[1])
                {
                    case "dump": Dump(f); break;
                    case "rom": Rom(f); break;
                    case "layout": Layout(f); break;
                    case "icons": Icons(f); break;
                }
        }
    }
}
