local path = os.getenv("MESEN_RUN")
local l = {}
for x in io.lines(path .. "pads.txt") do l[#l + 1] = x end
local shift = tonumber(l[3] or "0")
local len = #l[1] // 2
local total = tonumber(l[4] or len + 12000)
local names = { "a", "b", "select", "start", "up", "down", "left", "right" }
local out = io.open(path .. "log.txt", "w")
local cram = emu.memType.nesInternalRam
local ending = false
local function pad(s, i)
  local t = {}
  local h = s:sub(2 * i + 1, 2 * i + 2)
  local v = #h == 2 and tonumber(h, 16) or 0
  for k = 0, 7 do t[names[k + 1]] = (v >> k) & 1 == 1 end
  return t
end
local f = 0
local fill = l[5] or "00000000FFFFFFFF"
local filled = false
if fill and fill ~= "" then
  local id
  id = emu.addMemoryCallback(function()
    if filled then return end
    filled = true
    local n = #fill // 2
    for i = 0, 0x7FF do
      local k = i % n
      emu.write(i, tonumber(fill:sub(2 * k + 1, 2 * k + 2), 16), cram)
    end
    out:write(string.format("filled at frame %d, $67 is %02X\n", f, emu.read(0x67, cram)))
  end, emu.callbackType.exec, 0x8000, 0xFFFF)
end
emu.addEventCallback(function()
  local i = f + shift
  if i >= 0 then
    local a, b = pcall(function()
      emu.setInput(pad(l[1], i), 0)
      emu.setInput(pad(l[2], i), 0, 1)
    end)
    if not a and f < 5 then out:write("error " .. tostring(b) .. "\n") end
  end
end, emu.eventType.inputPolled)
emu.addMemoryCallback(function()
  if f > len - 100 then out:write(string.format("crash frame %d bytes %02X %02X %02X\n", f, emu.read(0x23, cram), emu.read(0x24, cram), emu.read(0x25, cram))) end
end, emu.callbackType.exec, 0x36A0)
emu.addMemoryCallback(function()
  if f > len - 100 and not ending then ending = true out:write("ENDING jump frame " .. f .. "\n") end
end, emu.callbackType.exec, 0xC269)
emu.addEventCallback(function()
  f = f + 1
  if f % 500 == 0 or f == total then
    out:write(string.format("%d "..string.format("%02X", emu.read(0x23, cram)).." %02X %02X %02X %02X.%02X,%02X limit %02X hp %02X\n", f, emu.read(0x1C, cram), emu.read(0x2A, cram), emu.read(0x20, cram), emu.read(0x440, cram), emu.read(0x460, cram), emu.read(0x4A0, cram), emu.read(0x14, cram), emu.read(0x6C0, cram)))
    out:flush()
  end
  if ending and f % 1000 == 0 then
    local s = io.open(path .. "shot_" .. f .. ".png", "wb")
    s:write(emu.takeScreenshot())
    s:close()
  end
  if f >= total then out:close() emu.stop(0) end
end, emu.eventType.endFrame)
