using System.Linq;
using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using BizHawk.Emulation.Common;
using BizHawk.Emulation.Cores.Nintendo.NES;
using BizHawk.Emulation.Cores.Nintendo.SubNESHawk;

class Files : ICoreFileProvider
{
    public string GetRetroSaveRAMDirectory(string c) { return "."; }
    public string GetRetroSystemPath(string c) { return "."; }
    public string GetUserPath(string s, bool t) { return "."; }
    public byte[] GetFirmware(FirmwareID id, string msg) { return null; }
    public byte[] GetFirmwareOrThrow(FirmwareID id, string msg) { throw new Exception("fw"); }
    public ValueTuple<byte[], GameInfo> GetFirmwareWithGameInfoOrThrow(FirmwareID id, string msg) { throw new Exception("fw"); }
}

class Pad : IController
{
    public HashSet<string> Down = new HashSet<string>();
    public ControllerDefinition Def;
    public ControllerDefinition Definition { get { return Def; } }
    public IReadOnlyCollection<ValueTuple<string, int>> GetHapticsSnapshot() { return new ValueTuple<string, int>[0]; }
    public bool IsPressed(string b) { return Down.Contains(b); }
    public int AxisValue(string n) { return 0; }
    public void SetHapticChannelStrength(string n, int s) { }
}

class Sink : ITraceSink
{
    public StreamWriter W;
    public object Ppu, Status, Cpu;
    public MemoryDomain Oam;
    public bool LowOnly;
    static object F(object o, string n)
    {
        for (var t = o.GetType(); t != null; t = t.BaseType)
        {
            var f = t.GetField(n, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.DeclaredOnly);
            if (f != null) return f.GetValue(o);
        }
        throw new Exception("no field " + n);
    }
    public void Hook(object core)
    {
        var nes = F(core, "_nesCore");
        Ppu = F(nes, "ppu");
        Cpu = F(nes, "cpu");
        Status = F(F(Ppu, "ppur"), "status");
    }
    public void Put(TraceInfo i)
    {
        string d = i.Disassembly;
        if (LowOnly && (d.Length < 5 || d[4] != ':' || string.CompareOrdinal(d.Substring(0, 4), "4000") >= 0)) return;
        W.WriteLine("{0} | {1} | line {2} dot {3} seen {4:X2} bus {5:X2} buf {7:X2} v {8:X4} cyc {6}", d.Trim(), i.RegisterInfo.Trim(), (int)F(Status, "sl"), (int)F(Status, "cycle"), (byte)F(Ppu, "read_value"), Convert.ToInt32(F(Ppu, "ppu_open_bus")), F(Cpu, "TotalExecutedCycles"), (byte)F(Ppu, "VRAMBuffer"), Convert.ToInt32(F(Ppu, "ppur").GetType().GetMethod("get_2007access").Invoke(F(Ppu, "ppur"), null)));
    }
}

static class Program
{
    static readonly string[] Names = { "Up", "Down", "Left", "Right", "Start", "Select", "B", "A" };

    static StreamReader Movie(string f)
    {
        if (!f.EndsWith(".bk2")) return new StreamReader(f);
        var z = new System.IO.Compression.ZipArchive(File.OpenRead(f), System.IO.Compression.ZipArchiveMode.Read);
        return new StreamReader(z.GetEntry("Input Log.txt").Open());
    }

    static string Opt(string[] a, string n, string d)
    {
        int i = Array.IndexOf(a, n);
        return i >= 0 ? a[i + 1] : d;
    }

    static int Main(string[] a)
    {
        string dll = Path.GetFullPath(Path.Combine(Opt(a, "--third", Environment.GetEnvironmentVariable("MM2_THIRD_PARTY") ?? "third_party"), "bizhawk/dll"));
        AppDomain.CurrentDomain.AssemblyResolve += (s, e) =>
        {
            string p = Path.Combine(dll, new AssemblyName(e.Name).Name + ".dll");
            return File.Exists(p) ? Assembly.LoadFrom(p) : null;
        };
        Environment.SetEnvironmentVariable("PATH", dll + ";" + Environment.GetEnvironmentVariable("PATH"));
        return Run(a);
    }

    static void Shot(IVideoProvider v, string path)
    {
        int w = v.BufferWidth, h = v.BufferHeight;
        int[] b = v.GetVideoBuffer();
        using (var bmp = new System.Drawing.Bitmap(w, h))
        {
            for (int y = 0; y < h; y++)
                for (int x = 0; x < w; x++)
                    bmp.SetPixel(x, y, System.Drawing.Color.FromArgb(255, System.Drawing.Color.FromArgb(b[y * w + x])));
            bmp.Save(path);
        }
    }

    static int Run(string[] a)
    {
        string data = Path.GetFullPath(Path.Combine(Opt(a, "--third", Environment.GetEnvironmentVariable("MM2_THIRD_PARTY") ?? "third_party"), "bizhawk/gamedb"));
        string outDir = Path.GetFullPath(Opt(a, "--out", "work/player"));
        Directory.CreateDirectory(outDir);
        typeof(NES).Assembly.GetType("BizHawk.Emulation.Cores.Nintendo.NES.BootGodDb").GetMethod("Initialize").Invoke(null, new object[] { data });
        Database.InitializeDatabase(data, outDir, true);
        byte[] rom = File.ReadAllBytes(Opt(a, "--rom", Environment.GetEnvironmentVariable("MM2_ROM") ?? "rom/mm2.nes"));
        var comm = new CoreComm(delegate(string m) { Console.WriteLine("msg " + m); }, delegate(string m, int? d) { }, new Files(), CoreComm.CorePreferencesFlags.None, null);
        var ss = new NES.NESSyncSettings();
        ss.Controls.NesRightPort = "ControllerNES";
        if (Opt(a, "--pads", "2") == "4") { ss.Controls.Famicom = true; ss.Controls.FamicomExpPort = "Famicom4P"; }
        var gi = new GameInfo();
        gi.Name = "rm2";
        gi.System = "NES";
        gi.Hash = "";
        var core = new SubNESHawk(comm, gi, rom, new NES.NESSettings(), ss);
        var pad = new Pad();
        pad.Def = core.ControllerDefinition;
        var sp = core.ServiceProvider;
        var ct = sp.GetService<ICycleTiming>();
        var vid = sp.GetService<IVideoProvider>();
        var snd = sp.GetService<ISoundProvider>();
        var tr = sp.GetService<ITraceable>();
        var mem = sp.GetService<IMemoryDomains>()["RAM"];
        int extra = int.Parse(Opt(a, "--extra", "0")), every = int.Parse(Opt(a, "--every", "0")), avFrom = int.Parse(Opt(a, "--av-from", "-1"));
        int t0 = int.Parse(Opt(a, "--trace-from", "-1")), t1 = int.Parse(Opt(a, "--trace-to", "-1"));
        int hashFrom = int.Parse(Opt(a, "--hash-from", "-1"));
        bool hash = hashFrom >= 0;
        var sink = new Sink();
        sink.Hook(core);
        sink.LowOnly = Opt(a, "--low", "0") == "1";
        if (t0 >= 0) sink.W = new StreamWriter(Path.Combine(outDir, "trace.txt"));
        var log = hash ? new StreamWriter(Path.Combine(outDir, "hash.txt")) : null;
        BinaryWriter rv = null, rs = null, ramOut = null;
        if (avFrom >= 0) snd.SetSyncMode(SyncSoundMode.Sync);
        int rec = 0, vbl = 0, tail = 0;
        int saveAt = int.Parse(Opt(a, "--save-at", "-1"));
        string state = Opt(a, "--state", "");
        var st = sp.GetService<IStatable>();
        using (var rd = Movie(Opt(a, "--movie", "")))
        {
            string line = rd.ReadLine();
            while (line != null && !line.StartsWith("|")) line = rd.ReadLine();
            if ((saveAt < 0 || a.Contains("--save-to")) && state != "")
            {
                using (var br = new BinaryReader(File.OpenRead(state)))
                {
                    int at = br.ReadInt32();
                    vbl = br.ReadInt32();
                    st.LoadStateBinary(br);
                    for (rec = 0; rec < at; rec++) line = rd.ReadLine();
                }
            }
            while (true)
            {
                if (rec == saveAt)
                {
                    using (var bw = new BinaryWriter(File.Create(Opt(a, "--save-to", state)))) { bw.Write(rec); bw.Write(vbl); st.SaveStateBinary(bw); }
                    Console.WriteLine("saved at {0}", rec);
                    return 0;
                }
                pad.Down.Clear();
                while (line != null && !line.StartsWith("|")) line = rd.ReadLine();
                if (line != null)
                {
                    var f = line.Split('|');
                    for (int p = 0; p < f.Length - 3; p++)
                        for (int i = 0; i < 8 && i < f[2 + p].Length; i++)
                            if (f[2 + p][i] != '.') pad.Down.Add("P" + (p + 1) + " " + Names[i]);
                    line = rd.ReadLine();
                }
                else tail = 1;
                if (tail == 1 && extra-- <= 0) break;
                tr.Sink = rec >= t0 && rec < t1 ? sink : null;
                bool av = avFrom >= 0;
                bool v = core.FrameAdvance(pad, av || every > 0 || line == null, av);
                if (av)
                {
                    short[] sm; int ns;
                    snd.GetSamplesSync(out sm, out ns);
                    if (vbl >= avFrom)
                    {
                        if (rs == null) { rs = new BinaryWriter(File.Create(Path.Combine(outDir, "audio.s16"))); rv = new BinaryWriter(File.Create(Path.Combine(outDir, "video.bgra"))); }
                        for (int i = 0; i < ns * 2; i++) rs.Write(sm[i]);
                        if (v)
                        {
                            byte[] raw = new byte[vid.BufferWidth * vid.BufferHeight * 4];
                            Buffer.BlockCopy(vid.GetVideoBuffer(), 0, raw, 0, raw.Length);
                            rv.Write(raw);
                        }
                    }
                }
                if (v)
                {
                    vbl++;
                    if (every > 0 && vbl % every == 0) Shot(vid, Path.Combine(outDir, "v" + vbl.ToString("D6") + ".png"));
                }
                if (hash && rec >= hashFrom)
                {
                    uint h = 2166136261;
                    for (int i = 0; i < 0x800; i++) h = (h ^ mem.PeekByte(i)) * 16777619;
                    log.WriteLine("{0} {1:X8} {2} {3} {4:X2}", rec, h, ct.CycleCount, vbl, mem.PeekByte(0x23));
                    if (ramOut == null) ramOut = new BinaryWriter(File.Create(Path.Combine(outDir, "ram.bin")));
                    for (int i = 0; i < 0x800; i++) ramOut.Write(mem.PeekByte(i));
                }
                rec++;
            }
        }
        if (log != null) log.Close();
        if (ramOut != null) ramOut.Close();
        if (sink.W != null) sink.W.Close();
        if (rv != null) { rv.Close(); rs.Close(); }
        Shot(vid, Path.Combine(outDir, "last.png"));
        var sb = new System.Text.StringBuilder();
        for (int i = 0; i < 0x800; i++) sb.Append(mem.PeekByte(i).ToString("X2")).Append(i % 16 == 15 ? "\n" : " ");
        File.WriteAllText(Path.Combine(outDir, "ram.txt"), sb.ToString());
        Console.WriteLine("records {0} vblanks {1} size {2}x{3}", rec, vbl, vid.BufferWidth, vid.BufferHeight);
        return 0;
    }
}
