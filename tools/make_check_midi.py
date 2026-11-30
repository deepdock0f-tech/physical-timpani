#!/usr/bin/env python3
"""REAPER 確認用の MIDI ファイルを作る（ROADMAP §1.1、手順は docs/REAPER_CHECK.md）。

    python3 tools/make_check_midi.py            -> out/reaper/check.mid

標準ライブラリだけで書く。120 BPM、4/4（1小節 = 2 秒）。音名は C4 = 60（REAPER の初期設定）。
各区間の頭にマーカー（テキスト）を入れてある。Pedal はオートメーションなので MIDI には入らない（手順書を参照）。
"""
import os
import struct

PPQ = 480
BAR = 4 * PPQ
# キースイッチ（CLAUDE.md の操作仕様）
SOFT, MEDIUM, HARD, WOOD, ROLL = 24, 26, 28, 29, 31   # C1 D1 E1 F1 G1
HIT = 48                                               # C3（Pedal モードでは鍵は音程に関係しない）
CC_DYN, CC_SPEED, CC_POS, CC_HAND, CC_ACC = 11, 19, 20, 21, 26

ev = []  # (tick, order, bytes)  order: 0 meta, 1 CC, 2 note off, 3 keyswitch, 4 note on（同じ時刻の処理順に合わせる）


def bar(b, beat=0.0):
    """b = 1 始まりの小節、beat = 0 始まりの拍"""
    return int((b - 1) * BAR + beat * PPQ)


def marker(t, text):
    data = text.encode("utf-8")
    ev.append((t, 0, b"\xff\x06" + vlq(len(data)) + data))


def cc(t, num, val):
    ev.append((t, 1, bytes([0xB0, num, val])))


def note(t, key, vel, length, ks=False):
    ev.append((t, 3 if ks else 4, bytes([0x90, key, vel])))
    ev.append((t + length, 2, bytes([0x80, key, 0])))


def ks(t, key, vel=100, length=PPQ // 4):
    note(t, key, vel, length, ks=True)


def vlq(n):
    out = [n & 0x7F]
    n >>= 7
    while n:
        out.append(0x80 | (n & 0x7F))
        n >>= 7
    return bytes(reversed(out))


# --- 1. 単打と強さ（1〜4 小節）: Medium、ベロシティ 40 / 70 / 100 / 127。鍵を変えても音程は同じ
marker(bar(1), "1 single hits: vel 40/70/100/127, different keys same pitch")
ks(0, MEDIUM)
for i, (key, vel) in enumerate([(36, 40), (48, 70), (60, 100), (72, 127)]):
    note(bar(1 + i, 0.5), key, vel, PPQ)

# --- 2. マレットのキースイッチ（5〜8 小節）: Soft / Medium / Hard / Wood、すべてベロシティ 100
marker(bar(5), "2 mallets: Soft, Medium, Hard, Wood (vel 100)")
for i, m in enumerate([SOFT, MEDIUM, HARD, WOOD]):
    ks(bar(5 + i), m)
    note(bar(5 + i, 0.5), HIT, 100, PPQ)
ks(bar(9) - PPQ // 2, MEDIUM)  # Medium に戻す

# --- 3. 押している間だけのロール（9〜12 小節）
marker(bar(9), "3a momentary roll (G1 vel 30) with CC11 crescendo 40->110")
cc(bar(9) - PPQ // 4, CC_DYN, 40)
ks(bar(9), ROLL, vel=30, length=2 * BAR)        # 9〜10 小節、ノートと同じ長さ -> 締めなし
note(bar(9), HIT, 50, 2 * BAR - PPQ // 4)
for k in range(33):
    cc(bar(9) + k * (2 * BAR) // 32, CC_DYN, 40 + round(70 * k / 32))
marker(bar(11), "3b roll, keyswitch released mid-note -> closing hit with CC26 accent (+)")
cc(bar(11) - PPQ // 4, CC_DYN, 70)
cc(bar(11) - PPQ // 4, CC_ACC, 110)
ks(bar(11), ROLL, vel=30, length=BAR + 2 * PPQ)  # 12 小節の3拍目で離す
note(bar(11), HIT, 70, 2 * BAR - PPQ // 2)       # ノートはまだ続く -> 締めの単打
cc(bar(13) - PPQ // 4, CC_ACC, 64)

# --- 4. トグルのロールと速さ（13〜16 小節）
marker(bar(13), "4 toggle roll (G1 vel 100) + CC19 speed 0->127; note ends first -> no closing hit")
cc(bar(13) - PPQ // 4, CC_DYN, 80)
cc(bar(13) - PPQ // 4, CC_SPEED, 0)
ks(bar(13), ROLL, vel=100)                        # 入
note(bar(13), HIT, 80, 3 * BAR)
for k in range(49):
    cc(bar(13) + k * (3 * BAR) // 48, CC_SPEED, round(127 * k / 48))
ks(bar(16, 2), ROLL, vel=100)                     # ノートが終わった後で切
# 以後 CC19 は 127 のまま残るので、最後に中ほどの値に戻しておく
cc(bar(17) - PPQ // 4, CC_SPEED, 64)

# --- 5. 打点 CC20（17〜18 小節）と左右 CC21（19〜20 小節）
marker(bar(17), "5a strike position CC20: 0 (center), 64 (normal), 127 (edge)")
for i, v in enumerate([0, 64, 127]):
    t = bar(17) + i * (2 * PPQ) + PPQ // 2
    cc(t - PPQ // 8, CC_POS, v)
    note(t, HIT, 90, PPQ)
cc(bar(19) - PPQ // 8, CC_POS, 64)
marker(bar(19), "5b hand CC21: 0 = left x4, 127 = right x4")
for i in range(8):
    t = bar(19) + i * PPQ
    if i == 0:
        cc(t - PPQ // 8, CC_HAND, 0)
    if i == 4:
        cc(t - PPQ // 8, CC_HAND, 127)
    note(t, HIT, 80, PPQ // 2)
cc(bar(21) - PPQ // 8, CC_HAND, 64)

# --- 6. 負荷（21〜24 小節）: 16 分音符の連打（8 打/秒）、強弱を上下
marker(bar(21), "6 load test: 16th-note hits for 4 bars (watch CPU, buffer 64)")
for k in range(64):
    vel = 50 + round(60 * (1 - abs(k - 32) / 32))
    note(bar(21) + k * PPQ // 4, HIT, vel, PPQ // 8)

marker(bar(26), "end")

# --- 書き出し（SMF type 0、1 トラック）
ev.sort(key=lambda e: (e[0], e[1]))
trk = bytearray()
trk += b"\x00\xff\x51\x03" + (500000).to_bytes(3, "big")   # 120 BPM
trk += b"\x00\xff\x58\x04\x04\x02\x18\x08"                  # 4/4
name = b"Physical Timpani check"
trk += b"\x00\xff\x03" + vlq(len(name)) + name
last = 0
for t, _, data in ev:
    trk += vlq(t - last) + data
    last = t
trk += b"\x00\xff\x2f\x00"
os.makedirs("out/reaper", exist_ok=True)
with open("out/reaper/check.mid", "wb") as f:
    f.write(b"MThd" + struct.pack(">IHHH", 6, 0, 1, PPQ))
    f.write(b"MTrk" + struct.pack(">I", len(trk)) + trk)
print("wrote out/reaper/check.mid (%d events, %d bars)" % (len(ev), 26))
