"""MIDI file (format 0/1, one tempo) -> event list for src/bin/render_events.rs.   python3 analysis/midi_events.py in.mid > events.txt"""
import struct, sys
b = open(sys.argv[1], "rb").read()
def vlq(i):
    v = 0
    while True:
        c = b[i]; i += 1; v = (v << 7) | (c & 0x7f)
        if c < 0x80: return v, i
fmt, ntr, div = struct.unpack(">HHH", b[8:14]); i = 14; tempo = 500000; out = []
for _ in range(ntr):
    ln = struct.unpack(">I", b[i + 4:i + 8])[0]; j = i + 8; end = j + ln; tick = 0; rs = None
    while j < end:
        dt, j = vlq(j); tick += dt; s = b[j]
        if s == 0xff:
            ty = b[j + 1]; l, k = vlq(j + 2)
            if ty == 0x51: tempo = int.from_bytes(b[k:k + l], "big")
            j = k + l; continue
        if s >= 0x80: rs = s; j += 1
        st = rs & 0xf0
        if st in (0xc0, 0xd0): j += 1; continue
        a1, a2 = b[j], b[j + 1]; j += 2; t = tick * tempo / 1e6 / div
        if st == 0x90 and a2 > 0: out.append(f"{t:.6f} on {a1} {a2}")
        elif st == 0x80 or (st == 0x90 and a2 == 0): out.append(f"{t:.6f} off {a1}")
        elif st == 0xb0: out.append(f"{t:.6f} cc {a1} {a2}")
    i = end
print("\n".join(out))
