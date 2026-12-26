import base64
import hashlib
import json
import os
import sys
import zipfile

pads, biz, out = sys.argv[1:4]
default_ram = len(sys.argv) < 5 or sys.argv[4] != "zero"
rom = open(os.environ.get("MM2_ROM", "rom/mm2.nes"), "rb").read()
sha1 = hashlib.sha1(rom[16:]).hexdigest().upper()
md5 = base64.b64encode(hashlib.md5(rom[16:]).digest()).decode()
a, b = [bytes.fromhex(x) for x in open(pads).read().split()[:2]]
note = ("Default power-on RAM. " if default_ram else "Power-on RAM all 00. ") + "Inputs up to frame 10009 come from published run 4410M by Shinryuu, with changes from frame 3099 to 5384 in Flash Man's stage. Research file, not a submission."


def bk(p):
    return "".join(c if p >> i & 1 else "." for c, i in zip("UDLRSsBA", (4, 5, 6, 7, 3, 2, 1, 0)))


def fm(p):
    return "".join(c if p >> i & 1 else "." for c, i in zip("RLDUTSBA", (7, 6, 5, 4, 3, 2, 1, 0)))


buttons = ["Up", "Down", "Left", "Right", "Start", "Select", "B", "A"]
keys = "".join("#" + "".join("P%d %s|" % (n, x) for x in buttons) for n in (1, 2))


def bk2(name, core, key, lines):
    sync = {"$type": "BizHawk.Emulation.Cores.Nintendo.NES.NES+NESSyncSettings, BizHawk.Emulation.Cores", "BoardProperties": {}, "RegionOverride": 0, "Controls": {"Famicom": False, "NesLeftPort": "ControllerNES", "NesRightPort": "ControllerNES", "FamicomExpPort": "UnpluggedFam"}, "VSDipswitches": {"Dip_Switch_%d" % i: False for i in range(1, 9)}, "InitialWRamStatePattern": [] if default_ram else [0]}
    head = ["MovieVersion BizHawk v2.0.0", "Author research", "Core " + core, "Platform NES", "emuVersion Version 2.11.1", "OriginalEmuVersion Version 2.11.1", "GameName Rockman 2 - Dr. Wily no Nazo (Japan)", "SHA1 " + sha1, "BoardName SxROM", "rerecordCount 0"]
    with zipfile.ZipFile(name, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("BizState 1.0", "3\r\n")
        z.writestr("BizVersion.txt", "Version 2.11.1")
        z.writestr("Header.txt", "\r\n".join(head) + "\r\n")
        z.writestr("Comments.txt", note + "\r\n")
        z.writestr("Subtitles.txt", "\r\n")
        z.writestr("SyncSettings.json", json.dumps({"o": sync}))
        z.writestr("Input Log.txt", "[Input]\r\nLogKey:" + key + "\r\n" + "\r\n".join(lines) + "\r\n[/Input]\r\n")


tail = 600
sub = [x.strip() for x in open(biz) if x.startswith("|")]
bk2(out + "_subneshawk.bk2", "SubNESHawk", "#Reset Cycle|Power|Reset|" + keys, ["|    0,.." + x[3:] for x in sub] + ["|    0,..|........|........|"] * tail)
frames = list(zip(a, b)) + [(0, 0)] * tail
bk2(out + ".bk2", "NesHawk", "#Power|Reset|" + keys, ["|..|%s|%s|" % (bk(x), bk(y)) for x, y in frames])
head = ["version 3", "emuVersion 20600", "rerecordCount 0", "palFlag 0", "romFilename mm2", "romChecksum base64:" + md5, "guid 5D0C6C5E-0000-4000-8000-%012d" % (len(a) - 1), "fourscore 0", "microphone 0", "port0 1", "port1 1", "port2 0", "FDS 0", "NewPPU 1", "RAMInitOption %d" % (0 if default_ram else 2), "RAMInitSeed 0", "comment note " + note]
with open(out + ".fm2", "w", newline="\n") as f:
    f.write("\n".join(head) + "\n")
    f.write("".join("|0|%s|%s||\n" % (fm(x), fm(y)) for x, y in frames))
print("frames", len(a), "records", len(sub))
