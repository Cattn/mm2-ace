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

class Probe : ITraceSink
{
    public string Low = "", End = "";
    public int N;
    public List<string> Tail = new List<string>();
    public void Put(TraceInfo i)
    {
        N++;
        string d = i.Disassembly;
        if (d.Length < 5 || d[4] != ':') return;
        int pc;
        if (!int.TryParse(d.Substring(0, 4), System.Globalization.NumberStyles.HexNumber, null, out pc)) return;
        if (pc < 0x6000 && Low == "") Low = pc.ToString("X4");
        if (pc < 0x6000 && Tail.Count < 12) Tail.Add(d.Trim() + " | " + i.RegisterInfo.Trim());
        if (pc == 0xFFE0 && End == "") End = "reset";
        if (pc == 0xC269) End = "ENDING";
    }
}

class Sink : ITraceSink
{
    public StreamWriter W;
    public object Ppu;
    public Func<string> Extra;
    public void Put(TraceInfo i)
    {
        string d = i.Disassembly;
        bool low = d.Length > 4 && d[4] == ':' && string.CompareOrdinal(d.Substring(0, 4), "4000") < 0;
        W.WriteLine(d + " | " + i.RegisterInfo + (low && Extra != null ? " | " + Extra() : ""));
    }
}

static class Program
{
    static readonly string[] Names = { "Up", "Down", "Left", "Right", "Start", "Select", "B", "A" };

    static readonly string ThirdParty = Environment.GetEnvironmentVariable("MM2_THIRD_PARTY") ?? "third_party";

    static string Opt(string[] a, string n, string d)
    {
        int i = Array.IndexOf(a, n);
        return i >= 0 ? a[i + 1] : d;
    }

    static int Main(string[] a)
    {
        string dll = Opt(a, "--dll", ThirdParty + "/bizhawk/dll");
        dll = Path.GetFullPath(dll);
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

    static object Field(object o, string n)
    {
        for (var t = o.GetType(); t != null; t = t.BaseType)
        {
            var f = t.GetField(n, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.DeclaredOnly);
            if (f != null) return f.GetValue(o);
        }
        throw new Exception("no field " + n);
    }

    static void SetField(object o, string n, object v)
    {
        o.GetType().GetField(n, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).SetValue(o, v);
    }

    class Forcer : ITraceSink
    {
        public MemoryDomain Ram;
        public IDebuggable Dbg;
        public object Cpu, Mmc;
        public int Idle, V, Frame, Crash = -1, Phase, Scroll = -1;
        public long Nmi;
        public string Log = "";
        public bool Force = true;
        public string End = "";
        int Bank() { return ((int[])Field(Mmc, "prg_banks_16k"))[0]; }
        public void Put(TraceInfo i)
        {
            string d = i.Disassembly;
            if (d.Length < 9 || d[4] != ':' || End != "") return;
            int pc;
            if (!int.TryParse(d.Substring(0, 4), System.Globalization.NumberStyles.HexNumber, null, out pc)) return;
            if (pc == 0xCFED) Nmi = Convert.ToInt64(Field(Cpu, "TotalExecutedCycles"));
            if ((pc == 0x8196 || pc == 0x8248) && Nmi > 0 && Bank() == 14 && d.Substring(7, 2) == "A5") Log += string.Format(" f{0}:{1}/{2:X}/{3:X2},{4:X2}", Frame, Convert.ToInt64(Field(Cpu, "TotalExecutedCycles")) - Nmi, Ram.PeekByte(0x37), Ram.PeekByte(0x460), Ram.PeekByte(0x4A0));
            if (pc == 0x82A9 && Scroll < 0 && d.Substring(7, 2) == "20" && Bank() == 14) Scroll = Frame;
            if (Force && Frame >= Idle && (pc == 0x8196 || pc == 0x8248 || pc == 0x82A2 || pc == 0x82A9) && Bank() == 14)
            {
                string op = d.Substring(7, 2);
                if ((pc == 0x8196 || pc == 0x8248) && op == "A5") Ram.PokeByte(0x37, 2);
                if (pc == 0x82A2 && op == "A4") Dbg.SetCpuRegister("A", 0xFF);
                if (pc == 0x82A9 && op == "20") Force = false;
            }
            if (pc == 0x910A && Crash < 0 && Bank() == 12) { Crash = Frame; Ram.PokeByte(1, (byte)V); }
            if (pc == 0xCFED && Crash >= 0 && Phase == 0)
            {
                int s = (byte)Field(Cpu, "S");
                Phase = Ram.PeekByte(0x100 + (s + 2 & 255)) | Ram.PeekByte(0x100 + (s + 3 & 255)) << 8;
            }
            if (pc == 0xFFE0) End = "reset";
            else if (Crash >= 0 && pc < 0x2000) End = "ram";
        }
    }

    class Heat : ITraceSink
    {
        public MemoryDomain Ram;
        public MemoryDomain Oam;
        public object Ppu;
        public int Frame, Crash = -1, Ending = -1, Force = -1;
        public bool Reset;
        public string Log = "";
        public int Low;
        public void Put(TraceInfo i)
        {
            string d = i.Disassembly;
            if (d.Length < 9 || d[4] != ':') return;
            int pc;
            if (!int.TryParse(d.Substring(0, 4), System.Globalization.NumberStyles.HexNumber, null, out pc)) return;
            if (pc == 0x36A0 && Crash < 0)
            {
                Crash = Frame;
                if (Force >= 0) Oam.PokeByte(0, (byte)Force);
                Log += string.Format(" crash f{0} first sprite {1:X2} bytes", Frame, Oam.PeekByte(0));
                for (int k = 0x20; k < 0x27; k++) Log += string.Format(" {0:X2}", Ram.PeekByte(k));
            }
            if (Crash >= 0 && Ending < 0 && pc < 0x8000 && Low++ < 14) Log += "\n    " + d.Trim() + " | " + i.RegisterInfo.Trim();
            if (Crash >= 0 && Ending < 0 && pc == 0xC269) { Ending = Frame; Log += string.Format("\n    ENDING jump f{0}", Frame); }
            if (Crash >= 0 && pc == 0xFFE0 && !Reset) { Reset = true; Log += string.Format("\n    reset f{0}", Frame); }
        }
    }

    class Chain : ITraceSink
    {
        public MemoryDomain Ram;
        public IDebuggable Dbg;
        public object Cpu, Mmc, Ppu;
        public int Frame, Len, Entry = -1, Crash = -1, Stage = -1;
        public bool Out, Natural;
        public string[] AtCrash = new string[0];
        public long Nmi;
        public string Log = "", End = "";
        int Bank() { return ((int[])Field(Mmc, "prg_banks_16k"))[0]; }
        public void Put(TraceInfo i)
        {
            string d = i.Disassembly;
            if (d.Length < 9 || d[4] != ':' || End != "") return;
            int pc;
            if (!int.TryParse(d.Substring(0, 4), System.Globalization.NumberStyles.HexNumber, null, out pc)) return;
            string op = d.Substring(7, 2);
            if (pc == 0xCFED) Nmi = Convert.ToInt64(Field(Cpu, "TotalExecutedCycles"));
            if (Natural && !Out && (pc == 0x8196 || pc == 0x8248) && op == "A5" && Bank() == 14 && Frame + 3 >= Len) Log += string.Format(" check f{0} {1} cyc y{2:X2} count{3:X2} charge{4:X2} edge{5}", Frame, Convert.ToInt64(Field(Cpu, "TotalExecutedCycles")) - Nmi, Ram.PeekByte(0x4A0), Ram.PeekByte(0x1C), Ram.PeekByte(0xAC), Ram.PeekByte(0x37));
            if (!Natural && !Out && Frame + 6 >= Len && pc == 0x82A2 && op == "A4" && Bank() == 14 && Ram.PeekByte(0x37) == 2 && Ram.PeekByte(0x4A0) == 0x67 && (Ram.PeekByte(0x1C) & 1) == 0)
            {
                Dbg.SetCpuRegister("A", 0xFF);
                Log += string.Format(" forced f{0} y{1:X2} count{2:X2}", Frame, Ram.PeekByte(0x4A0), Ram.PeekByte(0x1C));
            }
            if (!Out && pc == 0x82A9 && op == "20" && Bank() == 14) { Out = true; if (!Natural) Ram.PokeByte(0xAC, 0x6C); else Log += " SCROLL"; }
            if (Out && Crash < 0 && pc == 0x910A && Bank() == 12) {
                Crash = Frame;
                Log += string.Format(" crash f{0} $01={1:X2}", Frame, Ram.PeekByte(1));
                foreach (var t in AtCrash)
                {
                    var pv = t.Split('=');
                    if (pv.Length == 2) Ram.PokeByte(Convert.ToInt32(pv[0], 16), Convert.ToByte(pv[1], 16));
                }
            }
            if (Crash >= 0 && Entry < 0 && pc < 0x800)
            {
                Entry = Frame;
                Log += string.Format(" RAM {0:X4} f{1} S{2:X2} {3} cycles after interrupt", pc, Frame, (byte)Field(Cpu, "S"), Convert.ToInt64(Field(Cpu, "TotalExecutedCycles")) - Nmi);
            }
            if (Entry >= 0 && Stage < 0 && Ram.PeekByte(0x2A) != 0x0A) { Stage = Frame; Log += string.Format(" stage {0:X2} f{1} S{2:X2}", Ram.PeekByte(0x2A), Frame, (byte)Field(Cpu, "S")); }
            if (Crash >= 0 && pc == 0xFFE0) End = "reset";
        }
    }

    static int States(string[] a, SubNESHawk core, Pad pad, ITraceable tr, IEmulatorServiceProvider sp)
    {
        byte[] d = File.ReadAllBytes(Opt(a, "--states", ""));
        int sz = 0x800 + 0x800 + 0x2000 + 32 + 256 + 14, rec = Opt(a, "--heat", "0") == "1" ? sz + 2 + 2 * (d[sz] | d[sz + 1] << 8) : Opt(a, "--chain", "0") == "1" ? sz + 1602 : Opt(a, "--long", "0") == "1" ? sz + 1402 : sz + 402;
        int frames = int.Parse(Opt(a, "--frames", "120")), step = int.Parse(Opt(a, "--step", "1"));
        var mem = sp.GetService<IMemoryDomains>();
        var nes = Field(core, "_nesCore");
        var cpu = Field(nes, "cpu");
        var ppu = Field(nes, "ppu");
        for (int v = 0; v < 30; ) if (core.FrameAdvance(pad, true, false)) v++;
        var st = sp.GetService<IStatable>();
        var ms = new MemoryStream();
        st.SaveStateBinary(new BinaryWriter(ms));
        string[] bn = { "A", "B", "Select", "Start", "Up", "Down", "Left", "Right" };
        var only = new HashSet<string>(Opt(a, "--only", "").Split(','));
        for (int r = int.Parse(Opt(a, "--first", "0")); r * rec < d.Length; r += step)
        {
            if (Opt(a, "--only", "") != "" && !only.Contains(r.ToString())) continue;
            ms.Position = 0;
            st.LoadStateBinary(new BinaryReader(ms));
            int o = r * rec;
            for (int i = 0; i < 0x800; i++) mem["RAM"].PokeByte(i, d[o + i]);
            for (int i = 0; i < 0x800; i++) mem["CIRAM (nametables)"].PokeByte(i, d[o + 0x800 + i]);
            for (int i = 0; i < 0x2000; i++) mem["VRAM"].PokeByte(i, d[o + 0x1000 + i]);
            for (int i = 0; i < 32; i++) mem["PALRAM"].PokeByte(i, d[o + 0x3000 + i]);
            for (int i = 0; i < 256; i++) mem["OAM"].PokeByte(i, d[o + 0x3020 + i]);
            int q = o + 0x3120;
            var dbg = sp.GetService<IDebuggable>();
            string[] rn = { "A", "X", "Y", "S" };
            for (int i = 0; i < 4; i++) dbg.SetCpuRegister(rn[i], d[q + i]);
            SetField(cpu, "P", d[q + 4]);
            dbg.SetCpuRegister("PC", d[q + 5] | d[q + 6] << 8);
            SetField(cpu, "opcode", 256);
            SetField(cpu, "mi", 0);
            var mmc = Field(Field(nes, "Board"), "mmc1");
            SetField(mmc, "chr_mode", 0);
            SetField(mmc, "prg_mode", 1);
            SetField(mmc, "prg_slot", 1);
            Invoke(mmc, "SerialWriteRegister", 0, 0x0E);
            Invoke(mmc, "SerialWriteRegister", 1, 0);
            Invoke(mmc, "SerialWriteRegister", 3, (int)d[q + 9]);
            Invoke(mmc, "SyncCHR");
            Invoke(mmc, "SyncPRG");
            Invoke(Field(mmc, "scnt"), "ResetShift");
            mem["System Bus"].PokeByte(0x2000, d[q + 7]);
            mem["System Bus"].PokeByte(0x2001, d[q + 8]);
            if (Opt(a, "--force", "0") == "1")
            {
                var fo = new Forcer { Ram = mem["RAM"], Dbg = dbg, Cpu = cpu, Mmc = mmc, Idle = d[o + sz], V = d[o + sz + 1] };
                tr.Sink = fo;
                string lastPc = "";
                int same = 0;
                while (fo.Frame < 400 && fo.End == "")
                {
                    pad.Down.Clear();
                    byte b = d[o + sz + 2 + Math.Min(fo.Frame, 399)];
                    for (int i = 0; i < 8; i++) if ((b >> i & 1) != 0) pad.Down.Add("P1 " + bn[i]);
                    int guard = 0;
                    while (!core.FrameAdvance(pad, true, false) && guard++ < 50) { }
                    fo.Frame++;
                    if (fo.Crash >= 0 && fo.Frame > fo.Crash + 3) tr.Sink = null;
                    string pcs = dbg.GetCpuFlagsAndRegisters()["PC"].Value.ToString();
                    same = pcs == lastPc ? same + 1 : 0;
                    lastPc = pcs;
                    if (fo.Crash >= 0 && same > 40) fo.End = "jam";
                }
                Console.WriteLine("{0} v{1:X2} crash {2} phase {3:X4} {4} 2A {5:X2} 9A {6:X2} scr {7:X2} hi {8:X2} F9 {9:X2}", r, fo.V, fo.Crash, fo.Phase, fo.End == "" ? "alive" : fo.End, mem["RAM"].PeekByte(0x2A), mem["RAM"].PeekByte(0x9A), mem["RAM"].PeekByte(0x20), mem["RAM"].PeekByte(0x15), mem["RAM"].PeekByte(0xF9));
                continue;
            }
            if (Opt(a, "--heat", "0") == "1")
            {
                int len = d[o + sz] | d[o + sz + 1] << 8, sh = int.Parse(Opt(a, "--shift", "1")), tail = int.Parse(Opt(a, "--tail", "600")), every = int.Parse(Opt(a, "--every", "0"));
                string dir = Opt(a, "--out", "work/biz");
                Directory.CreateDirectory(dir);
                var he = new Heat { Ram = mem["RAM"], Oam = mem["OAM"], Ppu = ppu, Force = Convert.ToInt32(Opt(a, "--sprite", "-1") == "-1" ? "FFFF" : Opt(a, "--sprite", ""), 16) };
                if (he.Force > 255) he.Force = -1;
                var vid = sp.GetService<IVideoProvider>();
                var snd = sp.GetService<ISoundProvider>();
                BinaryWriter rv = null, rs = null;
                if (Opt(a, "--dump", "0") == "1")
                {
                    rv = new BinaryWriter(File.Create(Path.Combine(dir, "video.bgra")));
                    rs = new BinaryWriter(File.Create(Path.Combine(dir, "audio.s16")));
                    snd.SetSyncMode(SyncSoundMode.Sync);
                    snd.DiscardSamples();
                }
                bool rst = false;
                if (Opt(a, "--odd", "") != "") SetField(ppu, "idleSynch", Opt(a, "--odd", "") == "1");
                if (Opt(a, "--dot", "") != "")
                {
                    object st0 = Field(Field(ppu, "ppur"), "status");
                    SetField(st0, "sl", 241);
                    SetField(st0, "cycle", int.Parse(Opt(a, "--dot", "")));
                    SetField(ppu, "do_vbl", false);
                    SetField(ppu, "do_active_sl", false);
                    SetField(ppu, "do_pre_vbl", true);
                    SetField(ppu, "Reg2002_vblank_active", Activator.CreateInstance(Field(ppu, "Reg2002_vblank_active").GetType()));
                    SetField(cpu, "NMI", false);
                }
                if (Opt(a, "--parity", "0") == "1") SetField(cpu, "TotalExecutedCycles", Convert.ToInt64(Field(cpu, "TotalExecutedCycles")) + 1);
                while (he.Frame < len + tail && !rst)
                {
                    tr.Sink = he.Frame >= len - 5 && (he.Ending < 0 && he.Frame < len + 10 || he.Ending >= 0 && Opt(a, "--watch", "0") == "1") ? he : null;
                    if (he.Crash < 0 && Opt(a, "--clean", "0") != "1")
                    {
                        mem["RAM"].PokeByte(0x6C0, 0x1C);
                        if (mem["RAM"].PeekByte(0x20) < 0xE0) mem["RAM"].PokeByte(0x4B, 0x20);
                    }
                    int k = he.Frame + sh;
                    pad.Down.Clear();
                    for (int c = 0; c < 2; c++)
                    {
                        byte b = k < len ? d[o + sz + 2 + 2 * k + c] : (byte)0;
                        for (int i = 0; i < 8; i++) if ((b >> i & 1) != 0) pad.Down.Add("P" + (c + 1) + " " + bn[i]);
                    }
                    int guard = 0;
                    bool vb;
                    do
                    {
                        vb = core.FrameAdvance(pad, true, rs != null);
                        if (rs != null)
                        {
                            short[] sm; int ns;
                            snd.GetSamplesSync(out sm, out ns);
                            for (int i = 0; i < ns * 2; i++) rs.Write(sm[i]);
                        }
                    } while (!vb && guard++ < 50);
                    if (rv != null)
                    {
                        byte[] raw = new byte[vid.BufferWidth * vid.BufferHeight * 4];
                        Buffer.BlockCopy(vid.GetVideoBuffer(), 0, raw, 0, raw.Length);
                        rv.Write(raw);
                    }
                    if (every > 0 && he.Crash >= 0 && (he.Frame - he.Crash) % every == 0) Shot(vid, Path.Combine(dir, "heat_" + (he.Frame - he.Crash).ToString("D5") + ".png"));
                    he.Frame++;
                    rst = he.Reset && he.Frame > he.Crash + 30 && Opt(a, "--watch", "0") != "1";
                }
                if (rv != null) { rv.Close(); rs.Close(); }
                Console.WriteLine("limit {0:X2} right {1:X2} room {2:X2} health {3:X2}", mem["RAM"].PeekByte(0x14), mem["RAM"].PeekByte(0x15), mem["RAM"].PeekByte(0x38), mem["RAM"].PeekByte(0x6C0));
                Console.WriteLine("{0} inputs {1} player {2:X2}.{3:X2},{4:X2} edge {5:X2}{6}", r, len, mem["RAM"].PeekByte(0x440), mem["RAM"].PeekByte(0x460), mem["RAM"].PeekByte(0x4A0), mem["RAM"].PeekByte(0x20), he.Log);
                break;
            }
            if (Opt(a, "--chain", "0") == "1")
            {
                int len = d[o + sz] | d[o + sz + 1] << 8, sh = int.Parse(Opt(a, "--shift", "1"));
                var ch = new Chain { Ram = mem["RAM"], Dbg = dbg, Cpu = cpu, Mmc = mmc, Ppu = ppu, Len = len, Natural = Opt(a, "--natural", "0") == "1", AtCrash = Opt(a, "--pokecrash", "").Split(',') };
                string[] poke = Opt(a, "--poke", "").Split(',');
                string dir = Opt(a, "--out", "work/biz");
                Directory.CreateDirectory(dir);
                var vid = sp.GetService<IVideoProvider>();
                int tail = int.Parse(Opt(a, "--tail", "3400")), max = 0;
                BinaryWriter rv = null, rs = null;
                var snd = sp.GetService<ISoundProvider>();
                if (Opt(a, "--dump", "0") == "1")
                {
                    rv = new BinaryWriter(File.Create(Path.Combine(dir, "video.bgra")));
                    rs = new BinaryWriter(File.Create(Path.Combine(dir, "audio.s16")));
                    snd.SetSyncMode(SyncSoundMode.Sync);
                    snd.DiscardSamples();
                }
                while (ch.Frame < len + tail && ch.End == "")
                {
                    tr.Sink = ch.Frame >= len - 7 && ch.Stage < 0 && ch.Frame < len + 200 ? ch : null;
                    pad.Down.Clear();
                    if (poke.Length > 1 && ch.Frame == int.Parse(poke[0]))
                        for (int i = 1; i < poke.Length; i++)
                        {
                            var pv = poke[i].Split('=');
                            mem["RAM"].PokeByte(Convert.ToInt32(pv[0], 16), Convert.ToByte(pv[1], 16));
                        }
                    int k = ch.Frame + sh, w = ch.Stage < 0 ? 0 : ch.Frame - ch.Stage;
                    byte b = k < len ? d[o + sz + 2 + k] : w > 500 ? (byte)(ch.Frame % 70 < 40 ? 128 : 129) : (byte)0;
                    for (int i = 0; i < 8; i++) if ((b >> i & 1) != 0) pad.Down.Add("P1 " + bn[i]);
                    int guard = 0;
                    bool vb;
                    do
                    {
                        vb = core.FrameAdvance(pad, true, rs != null);
                        if (rs != null)
                        {
                            short[] sm; int ns;
                            snd.GetSamplesSync(out sm, out ns);
                            for (int i = 0; i < ns * 2; i++) rs.Write(sm[i]);
                        }
                    } while (!vb && guard++ < 50);
                    if (rv != null)
                    {
                        int[] px = vid.GetVideoBuffer();
                        byte[] raw = new byte[vid.BufferWidth * vid.BufferHeight * 4];
                        Buffer.BlockCopy(px, 0, raw, 0, raw.Length);
                        rv.Write(raw);
                        if (ch.Frame == 0) Console.WriteLine("dump {0}x{1}", vid.BufferWidth, vid.BufferHeight);
                    }
                    ch.Frame++;
                    if (w == 420 || w == 1500 || w == 3000) Shot(vid, Path.Combine(dir, "chain" + r + "_" + w + ".png"));
                    if (ch.Stage >= 0) max = Math.Max(max, mem["RAM"].PeekByte(0x20));
                }
                if (rv != null) { rv.Close(); rs.Close(); }
                Console.WriteLine("{0} len {1}{2} | {3} stage {4:X2} room {5:X2} screen {6:X2} furthest {7:X2} bubble {8:X2} lives {9} y {10:X2}", r, len, ch.Log, ch.End == "" ? "running" : ch.End, mem["RAM"].PeekByte(0x2A), mem["RAM"].PeekByte(0x38), mem["RAM"].PeekByte(0x20), max, mem["RAM"].PeekByte(0x9F), mem["RAM"].PeekByte(0xA8), mem["RAM"].PeekByte(0x4A0));
                continue;
            }
            if (Opt(a, "--long", "0") == "1")
            {
                int len = d[o + sz] | d[o + sz + 1] << 8, sh = int.Parse(Opt(a, "--shift", "1")), max = 0;
                tr.Sink = null;
                for (int fr = 0; fr < len + 420; fr++)
                {
                    pad.Down.Clear();
                    byte b = fr + sh < len ? d[o + sz + 2 + fr + sh] : (byte)0;
                    for (int i = 0; i < 8; i++) if ((b >> i & 1) != 0) pad.Down.Add("P1 " + bn[i]);
                    int guard = 0;
                    while (!core.FrameAdvance(pad, true, false) && guard++ < 50) { }
                    int sc = mem["RAM"].PeekByte(0x440);
                    if (sc < 0x30) max = Math.Max(max, sc);
                }
                Console.WriteLine("{0} long {1} max screen {2:X2} end room {3:X2} screen {4:X2} stage {5:X2} boss {6:X2} hp {7:X2} lives {8}", r, len, max, mem["RAM"].PeekByte(0x38), mem["RAM"].PeekByte(0x20), mem["RAM"].PeekByte(0x2A), mem["RAM"].PeekByte(0xB1), mem["RAM"].PeekByte(0x6C0), mem["RAM"].PeekByte(0xA8));
                continue;
            }
            if (Opt(a, "--real", "0") == "1")
            {
                var fo = new Forcer { Ram = mem["RAM"], Dbg = dbg, Cpu = cpu, Mmc = mmc, Force = false };
                int near = d[o + sz], shift = int.Parse(Opt(a, "--shift", "1"));
                while (fo.Frame < near + 200 && (fo.Scroll < 0 || fo.Frame < fo.Scroll + 200))
                {
                    tr.Sink = fo.Frame >= near - 4 && fo.Frame <= near + 4 && fo.Scroll < 0 ? fo : null;
                    pad.Down.Clear();
                    byte b = d[o + sz + 2 + Math.Max(0, fo.Frame + shift)];
                    for (int i = 0; i < 8; i++) if ((b >> i & 1) != 0) pad.Down.Add("P1 " + bn[i]);
                    int guard = 0;
                    while (!core.FrameAdvance(pad, true, false) && guard++ < 50) { }
                    fo.Frame++;
                }
                Console.WriteLine("{0} expected {1} scroll {2} room {3:X2} boss {4:X}/{5:X} x {6:X2} y {7:X2} hp {8:X2}{9}", r, d[o + sz], fo.Scroll, mem["RAM"].PeekByte(0x38), mem["RAM"].PeekByte(0xB1), mem["RAM"].PeekByte(0x6A1), mem["RAM"].PeekByte(0x460), mem["RAM"].PeekByte(0x4A0), mem["RAM"].PeekByte(0x6C0), fo.Log);
                continue;
            }
            var probe = new Probe();
            tr.Sink = probe;
            int f = 0;
            while (f < frames && probe.End == "")
            {
                pad.Down.Clear();
                byte b = f < 400 ? d[o + sz + 2 + f] : (byte)0;
                for (int i = 0; i < 8; i++) if ((b >> i & 1) != 0) pad.Down.Add("P1 " + bn[i]);
                if (core.FrameAdvance(pad, true, false)) f++;
            }
            Console.WriteLine("{0} {1} low {2} frame {3} instructions {4}", r, probe.End == "" ? "alive" : probe.End, probe.Low == "" ? "none" : probe.Low, f, probe.N);
            if (r == 0) foreach (var t in probe.Tail) Console.WriteLine("    " + t);
        }
        return 0;
    }

    static void Keys(Pad pad, string line)
    {
        pad.Down.Clear();
        var f = line.Split('|');
        for (int p = 0; p < 2; p++)
            for (int i = 0; i < 8 && i < f[2 + p].Length; i++)
                if (f[2 + p][i] != '.') pad.Down.Add("P" + (p + 1) + " " + Names[i]);
    }

    static int Cands(string[] a, SubNESHawk core, Pad pad, ITraceable tr, IEmulatorServiceProvider sp, string[] lines, byte ram)
    {
        int cut = int.Parse(Opt(a, "--cut", "0"));
        string save = Opt(a, "--save", "");
        var st = sp.GetService<IStatable>();
        var mem = sp.GetService<IMemoryDomains>();
        var ms = new MemoryStream();
        if (save != "" && File.Exists(save))
        {
            byte[] b = File.ReadAllBytes(save);
            ms.Write(b, 0, b.Length);
        }
        else
        {
            for (int i = 0; i < cut; i++) { Keys(pad, lines[i]); core.FrameAdvance(pad, false, false); }
            st.SaveStateBinary(new BinaryWriter(ms));
            if (save != "") File.WriteAllBytes(save, ms.ToArray());
        }
        Console.WriteLine("ready");
        int step = int.Parse(Opt(a, "--step", "1")), first = int.Parse(Opt(a, "--first", "0")), k = -1;
        foreach (var line in File.ReadLines(Opt(a, "--cands", "")))
        {
            k++;
            if (k % step != first) continue;
            var w = line.Split(' ');
            ms.Position = 0;
            st.LoadStateBinary(new BinaryReader(ms));
            var he = new Heat { Ram = mem["RAM"], Oam = mem["OAM"] };
            for (int i = 1; i < w.Length + 40 && !he.Reset && he.Ending < 0; i++)
            {
                tr.Sink = i >= w.Length - 8 ? he : null;
                Keys(pad, i < w.Length ? w[i] : "|..|........|........|");
                core.FrameAdvance(pad, false, false);
                he.Frame++;
            }
            tr.Sink = null;
            Console.WriteLine("{0} {1} {2}", w[0], he.Ending >= 0 ? "ENDING" : he.Crash >= 0 ? "crash" : "none", he.Log.Replace("\n", " ").Replace("    ", " "));
        }
        return 0;
    }

    static void Invoke(object o, string m, params object[] p)
    {
        o.GetType().GetMethod(m, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).Invoke(o, p);
    }

    static byte[] Pattern(string h)
    {
        var b = new byte[h.Length / 2];
        for (int i = 0; i < b.Length; i++) b[i] = Convert.ToByte(h.Substring(2 * i, 2), 16);
        return b;
    }

    static int Run(string[] a)
    {
        typeof(NES).Assembly.GetType("BizHawk.Emulation.Cores.Nintendo.NES.BootGodDb").GetMethod("Initialize").Invoke(null, new object[] { Path.GetFullPath(ThirdParty + "/bizhawk/gamedb") });
        Database.InitializeDatabase(Path.GetFullPath(ThirdParty + "/bizhawk/gamedb"), Path.GetFullPath("work"), true);
        byte[] rom = File.ReadAllBytes(Opt(a, "--rom", Environment.GetEnvironmentVariable("MM2_ROM") ?? "rom/mm2.nes"));
        string outDir = Opt(a, "--out", "work/biz");
        Directory.CreateDirectory(outDir);
        int extra = int.Parse(Opt(a, "--extra", "0"));
        int t0 = int.Parse(Opt(a, "--trace-from", "-1"));
        int t1 = int.Parse(Opt(a, "--trace-to", "-1"));
        int every = int.Parse(Opt(a, "--every", "0"));
        string fill = Opt(a, "--ram", "default");
        byte ram = fill == "default" || fill.StartsWith("@") ? (byte)0 : Convert.ToByte(fill.Substring(0, 2), 16);
        byte[] pattern = fill == "default" ? new byte[0] : fill.StartsWith("@") ? File.ReadAllBytes(fill.Substring(1)) : Pattern(fill);
        var shots = new HashSet<string>(Opt(a, "--shots", "").Split(','));
        var comm = new CoreComm(delegate(string m) { Console.WriteLine("msg " + m); }, delegate(string m, int? d) { }, new Files(), CoreComm.CorePreferencesFlags.None, null);
        var ss = new NES.NESSyncSettings();
        var pat = typeof(NES.NESSyncSettings).GetProperty("InitialWRamStatePattern");
        if (pat != null) pat.SetValue(ss, pattern, null);
        else typeof(NES.NESSyncSettings).GetField("InitialWRamStatePattern").SetValue(ss, pattern);
        ss.Controls.NesRightPort = "ControllerNES";
        var gi = new GameInfo();
        gi.Name = "mm2";
        gi.System = "NES";
        gi.Hash = "";
        var core = new SubNESHawk(comm, gi, rom, new NES.NESSettings(), ss);
        var pad = new Pad();
        pad.Def = core.ControllerDefinition;
        var sp = core.ServiceProvider;
        var tr = sp.GetService<ITraceable>();
        var ct = sp.GetService<ICycleTiming>();
        var vid = sp.GetService<IVideoProvider>();
        var mem = sp.GetService<IMemoryDomains>()["RAM"];
        var sink = new Sink();
        var ppuo = Field(Field(core, "_nesCore"), "ppu");
        var sto = Field(Field(ppuo, "ppur"), "status");
        sink.Extra = () => string.Format("line {0} dot {1} seen {2:X2} bus {3:X2}", (int)Field(sto, "sl") - 1, (int)Field(sto, "cycle") - 1, (byte)Field(ppuo, "read_value"), Convert.ToInt32(Field(ppuo, "ppu_open_bus")));
        if (t0 >= 0) sink.W = new StreamWriter(Path.Combine(outDir, "trace.txt"));
        if (Opt(a, "--states", "") != "") return States(a, core, pad, tr, sp);
        var log = new StreamWriter(Path.Combine(outDir, "records.txt"));
        int rec = 0, vbl = 0, tail = 0;
        string[] lines = File.ReadAllLines(Opt(a, "--movie", ""));
        int li = 0;
        if (Opt(a, "--cands", "") != "") return Cands(a, core, pad, tr, sp, lines, ram);
        while (true)
        {
            pad.Down.Clear();
            while (li < lines.Length && !lines[li].StartsWith("|")) li++;
            if (li < lines.Length)
            {
                var f = lines[li++].Split('|');
                for (int p = 0; p < 2; p++)
                    for (int i = 0; i < 8 && i < f[2 + p].Length; i++)
                        if (f[2 + p][i] != '.') pad.Down.Add("P" + (p + 1) + " " + Names[i]);
            }
            else if (tail == 0)
            {
                Console.WriteLine("end of movie: records {0} vblanks {1} cycles {2}", rec, vbl, ct.CycleCount);
                tail = 1;
            }
            if (tail == 1 && vbl >= extra) break;
            tr.Sink = rec >= t0 && rec < t1 ? sink : null;
            bool v = core.FrameAdvance(pad, true, false);
            if (v)
            {
                vbl++;
                if (shots.Contains(vbl.ToString()) || (every > 0 && vbl % every == 0)) Shot(vid, Path.Combine(outDir, "v" + vbl.ToString("D6") + ".png"));
            }
            uint h = 2166136261;
            for (int i = 0; i < 0x800; i++) h = (h ^ mem.PeekByte(i)) * 16777619;
            if (tail == 0 || v) log.WriteLine("{0} {1} {2} {3:X8} {4:X2} {5:X2}", rec, vbl, ct.CycleCount, h, mem.PeekByte(0x100), mem.PeekByte(0x6f3));
            rec++;
        }
        log.Close();
        if (sink.W != null) sink.W.Close();
        Console.WriteLine("done records {0} vblanks {1} cycles {2} milestone {3:X2} s100 {4:X2}", rec, vbl, ct.CycleCount, mem.PeekByte(0x6f3), mem.PeekByte(0x100));
        return 0;
    }
}
