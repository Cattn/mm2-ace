use std::io::Write;

const SHA1: &str = "3E9DC769E1B63E73834786EC7FE9EDE7E706C72F";

struct Zip<W: Write> { w: W, at: u32, dir: Vec<u8>, n: u16 }

impl<W: Write> Zip<W> {
    fn add(&mut self, name: &str, data: &[u8]) {
        let mut c = flate2::Crc::new();
        c.update(data);
        let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        e.write_all(data).unwrap();
        let z = e.finish().unwrap();
        let mut h: Vec<u8> = vec![];
        h.extend(20u16.to_le_bytes());
        h.extend([0, 0, 8, 0, 0, 0, 0x21, 0]);
        h.extend(c.sum().to_le_bytes());
        h.extend((z.len() as u32).to_le_bytes());
        h.extend((data.len() as u32).to_le_bytes());
        h.extend((name.len() as u16).to_le_bytes());
        h.extend([0, 0]);
        self.dir.extend([0x50, 0x4B, 1, 2, 20, 0]);
        self.dir.extend(&h);
        self.dir.extend([0; 10]);
        self.dir.extend(self.at.to_le_bytes());
        self.dir.extend(name.as_bytes());
        self.w.write_all(&[0x50, 0x4B, 3, 4]).unwrap();
        self.w.write_all(&h).unwrap();
        self.w.write_all(name.as_bytes()).unwrap();
        self.w.write_all(&z).unwrap();
        self.at += (4 + h.len() + name.len() + z.len()) as u32;
        self.n += 1;
    }
    fn end(mut self) {
        let mut e = vec![0x50, 0x4B, 5, 6, 0, 0, 0, 0];
        e.extend(self.n.to_le_bytes());
        e.extend(self.n.to_le_bytes());
        e.extend((self.dir.len() as u32).to_le_bytes());
        e.extend(self.at.to_le_bytes());
        e.extend([0, 0]);
        self.w.write_all(&self.dir).unwrap();
        self.w.write_all(&e).unwrap();
    }
}

pub fn write(path: &str, recs: impl Iterator<Item = [u8; 2]>, note: &str) {
    let names = ["Up", "Down", "Left", "Right", "Start", "Select", "B", "A"];
    let mut key = String::from("#Reset Cycle|Power|Reset|");
    for p in 1..3 {
        key.push('#');
        for n in names { key += &format!("P{p} {n}|"); }
    }
    let mut log = format!("[Input]\r\nLogKey:{key}\r\n");
    for r in recs {
        log += "|    0,..|";
        log += &mm2emu::movie::pad_str(r[0]);
        log.push('|');
        log += &mm2emu::movie::pad_str(r[1]);
        log += "|\r\n";
    }
    log += "[/Input]\r\n";
    let head = format!("MovieVersion BizHawk v2.0.0\r\nAuthor research\r\nCore SubNESHawk\r\nPlatform NES\r\nemuVersion Version 2.11.1\r\nOriginalEmuVersion Version 2.11.1\r\nGameName Rockman 2 - Dr. Wily no Nazo (Japan)\r\nSHA1 {SHA1}\r\nBoardName SxROM\r\nrerecordCount 0\r\n");
    let dips: Vec<String> = (1..9).map(|i| format!("\"Dip_Switch_{i}\": false")).collect();
    let sync = format!("{{\"o\": {{\"$type\": \"BizHawk.Emulation.Cores.Nintendo.NES.NES+NESSyncSettings, BizHawk.Emulation.Cores\", \"BoardProperties\": {{}}, \"RegionOverride\": 0, \"Controls\": {{\"Famicom\": false, \"NesLeftPort\": \"ControllerNES\", \"NesRightPort\": \"ControllerNES\", \"FamicomExpPort\": \"UnpluggedFam\"}}, \"VSDipswitches\": {{{}}}, \"InitialWRamStatePattern\": []}}}}", dips.join(", "));
    let mut z = Zip { w: std::io::BufWriter::new(std::fs::File::create(path).unwrap()), at: 0, dir: vec![], n: 0 };
    z.add("BizState 1.0", b"3\r\n");
    z.add("BizVersion.txt", b"Version 2.11.1");
    z.add("Header.txt", head.as_bytes());
    z.add("Comments.txt", format!("{note}\r\n").as_bytes());
    z.add("Subtitles.txt", b"\r\n");
    z.add("SyncSettings.json", sync.as_bytes());
    z.add("Input Log.txt", log.as_bytes());
    z.end();
}
