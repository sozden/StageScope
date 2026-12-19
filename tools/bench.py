"""Sends StageScope signals through an AD9361 radio and measures them with a tinySA Ultra.

    TX1 -- 30 dB attenuator -- tinySA RF -- USB

    python tools/bench.py HOST COM_PORT OUT_FOLDER cw am fm qpsk pa

The level and the frequency error are taken from a plain carrier sent before every
signal; nothing else is fitted. Needs numpy, matplotlib, pyserial and an ssh key on
the radio. Always into a cable, never into an antenna.
"""
import subprocess
import sys
import time
from pathlib import Path

import matplotlib
import numpy as np
import serial

HOST, PORT, OUT = sys.argv[1], sys.argv[2], Path(sys.argv[3])
FS = 3071999.0
FC = 435e6
GAIN = -20  # dB, AD9361
PEAK = 0.5  # of full scale
OFFSET = 100e3  # keeps leakage and image away from narrow signals
# The step has to stay below the RBW: between wider steps the tinySA keeps the highest
# reading, 2 dB too much for noise-like signals.
# At some strong levels the readings jump by up to 10 dB; another `attenuate` value cures it.
# span, RBW in kHz, points, scans, offset from the radio's LO
CASES = {
    "am": (10e3, 0.2, 401, 3, OFFSET),
    "fm": (24e3, 0.2, 449, 4, OFFSET),
    "qpsk": (1.6e6, 3, 801, 5, 0.0),
    "pa": (1.6e6, 3, 801, 5, 0.0),
}
IIO = "/sys/bus/iio/devices"
OFF = f"""p=$(cat /tmp/bench.pid 2>/dev/null); rm -f /tmp/bench.pid
if [ -n "$p" ]; then
  kill $p 2>/dev/null; n=0
  while kill -0 $p 2>/dev/null && [ $n -lt 20 ]; do sleep 0.1; n=$((n+1)); done
  kill -9 $p 2>/dev/null; sleep 0.3
fi
P=$(grep -l ad9361-phy {IIO}/*/name | xargs dirname); D=$(grep -l dds-core {IIO}/*/name | xargs dirname)
echo -89 > $P/out_voltage0_hardwaregain; echo -89 > $P/out_voltage1_hardwaregain
for f in $D/out_altvoltage*_scale; do echo 0 > $f; done; echo 1 > $D/out_altvoltage0_TX1_I_F1_raw
echo 1 > $P/out_altvoltage1_TX_LO_powerdown
"""


def ssh(cmd, data=None):
    r = subprocess.run(["ssh", "-o", "BatchMode=yes", f"root@{HOST}", cmd], input=data, capture_output=True, timeout=60)
    if r.returncode:
        raise RuntimeError(r.stderr.decode(errors="replace"))
    return r.stdout.decode()


def off():
    ssh("sh /tmp/bench-off.sh")


def send(x, rf_lo):
    """Plays the samples round and round. The radio switches itself off after 100 s."""
    i16 = np.empty(2 * len(x), "<i2")
    i16[0::2], i16[1::2] = np.round(x.real * 32767), np.round(x.imag * 32767)
    ssh("cat > /tmp/bench.iq", i16.tobytes())
    ssh(f"""sh /tmp/bench-off.sh
P=$(grep -l ad9361-phy {IIO}/*/name | xargs dirname)
echo {rf_lo:.0f} > $P/out_altvoltage1_TX_LO_frequency; echo 0 > $P/out_altvoltage1_TX_LO_powerdown
iio_writedev -u local: -c -b {len(x)} cf-ad9361-dds-core-lpc voltage0 voltage1 < /tmp/bench.iq >/tmp/bench.log 2>&1 &
echo $! > /tmp/bench.pid; me=$!
(sleep 100; [ "$(cat /tmp/bench.pid 2>/dev/null)" = $me ] && sh /tmp/bench-off.sh) >/dev/null 2>&1 </dev/null &
sleep 0.7; kill -0 $me || {{ cat /tmp/bench.log >&2; exit 1; }}; echo {GAIN} > $P/out_voltage0_hardwaregain""")
    time.sleep(0.3)


class TinySA:
    def __init__(self):
        self.s = serial.Serial(PORT, 115200, timeout=0.2, write_timeout=3)
        self.cmd("")

    def cmd(self, c, limit=60):
        self.s.reset_input_buffer()
        self.s.write(c.encode() + b"\r")
        b, t = b"", time.time()
        while not b.endswith(b"ch> "):
            b += self.s.read(self.s.in_waiting or 1)
            if time.time() - t > limit:
                raise TimeoutError(c)
        return b.decode(errors="replace").split("\r\n")[1:-1]

    def scan(self, f0, f1, n):
        """The tinySA takes 450 points at most, so a long scan goes in parts."""
        f = np.linspace(f0, f1, n)
        parts = [self.part(p[0], p[-1], len(p)) for p in np.array_split(f, -(-n // 450))]
        return f, np.concatenate(parts)

    def part(self, f0, f1, n):
        def num(s):  # the firmware writes 10.0 as ":.0"
            return float(s.replace(":.", "10."))
        r = [l.split() for l in self.cmd(f"scan {f0:.0f} {f1:.0f} {n} 3")]
        if len(r) != n:
            raise RuntimeError(f"tinySA: {r[:2]}")
        return np.array([num(a[1]) for a in r])


def cyclic(x, fs, offset):
    """The same endless signal at the rate of the radio, moved by about `offset`."""
    t = len(x) / fs
    m = int(round(t * FS / 8)) * 8
    k = int(round(offset * t))
    s, y = np.fft.fft(x), np.zeros(m, complex)
    f = np.fft.fftfreq(len(x), 1 / len(x)).astype(int)
    keep = abs(f + k) < m // 2
    y[(f[keep] + k) % m] = s[keep]
    return np.fft.ifft(y) * m / len(x), k * FS / m


def predict(x, f, rbw, off):
    """Power in a Gaussian filter at the frequencies f from the carrier."""
    p = abs(np.fft.fft(x) / len(x)) ** 2
    line = np.fft.fftfreq(len(x), 1 / FS) - off
    used = p > p.max() * 1e-14
    p, line = p[used], line[used]
    out = np.empty(len(f))
    for i, c in enumerate(f):
        near = abs(line - c) < 4 * rbw
        out[i] = (p[near] * np.exp(-4 * np.log(2) * ((line[near] - c) / rbw) ** 2)).sum()
    return 10 * np.log10(out + 1e-30)


def carrier(sa):
    """Level of full scale at the tinySA, dBm, and the frequency error, Hz."""
    n = 30720
    k = round(OFFSET * n / FS)
    send(PEAK * np.exp(2j * np.pi * k * np.arange(n) / n), FC - OFFSET)
    sa.cmd("rbw 1")
    f, l = sa.scan(FC - 12e3, FC + 12e3, 241)
    c = f[l.argmax()]
    sa.cmd("rbw 0.2")
    f, l = sa.scan(c - 1e3, c + 1e3, 201)
    top = f[l > l.max() - 3].mean()
    return l.max() - 20 * np.log10(PEAK), top - (FC - OFFSET + k * FS / n)


def draw():
    """One picture for every measured signal."""
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    names = {"am": "AM, 1 kHz tone, 70 %", "fm": "FM, 1 kHz tone, 2.4 kHz deviation", "qpsk": "QPSK, 250 kBd",
             "pa": "Overdriven amplifier, 16-QAM"}
    for c, name in names.items():
        if not (OUT / f"{c}.npz").exists():
            continue
        z = np.load(OUT / f"{c}.npz")
        ws = ["in", "out"] if "in_f" in z else ["out"]
        fig, ax = plt.subplots(len(ws), 1, figsize=(9, 4.2 * len(ws)), squeeze=False)
        for a, w in zip(ax[:, 0], ws):
            a.plot(z[f"{w}_f"] / 1e3, z[f"{w}_calc"], color="#8d8d87", lw=3, label="calculated by StageScope")
            a.plot(z[f"{w}_f"] / 1e3, z[f"{w}_real"], color="#cf2418", lw=1.2, label="measured by tinySA")
            top = z[f"{w}_calc"].max()
            a.set(ylim=(min(z[f"{w}_real"].min(), top - 60) - 3, top + 6), xlim=(z[f"{w}_f"][0] / 1e3, z[f"{w}_f"][-1] / 1e3),
                  ylabel="dBm", title=name + {"in": ", modulator output", "out": ", amplifier output"}[w] * (len(ws) > 1))
            a.grid(color="#e4e4df")
            a.legend(loc="upper right", frameon=False)
        ax[-1, 0].set_xlabel("kHz from 435 MHz")
        fig.tight_layout()
        fig.savefig(OUT / f"{c}.png", dpi=110)
        plt.close(fig)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    ssh("cat > /tmp/bench-off.sh", OFF.encode())
    sa = TinySA()
    try:
        sa.cmd("spur off")  # it keeps the lower of two readings, wrong for noise-like signals
        for case in sys.argv[4:]:
            full, err = carrier(sa)
            print(f"{case}: full scale {full:.1f} dBm, carrier {err:+.0f} Hz ({err / FC * 1e6:+.1f} ppm)", flush=True)
            if case == "cw":
                continue
            span, rbw, pts, scans, offset = CASES[case]
            r = subprocess.run(["cargo", "run", "-q", "--release", "--example", "bench_iq", case, str(OUT)], capture_output=True, text=True)
            if r.returncode:
                raise RuntimeError(r.stderr)
            fs = float(r.stdout)
            res = {}
            for w in ["in", "out"] if case == "pa" else ["out"]:
                x, o = cyclic(np.fromfile(OUT / f"{case}-{w}.iq", "<c16"), fs, offset)
                x *= PEAK / max(abs(x.real).max(), abs(x.imag).max())
                send(x, FC - offset)
                sa.cmd(f"rbw {rbw}")
                fc = FC - offset + o + err
                acc = 0
                for _ in range(scans):
                    f, l = sa.scan(fc - span / 2, fc + span / 2, pts)
                    acc = acc + 10 ** (l / 10) / scans
                f = f - fc
                res |= {f"{w}_f": f, f"{w}_real": 10 * np.log10(acc), f"{w}_calc": full + predict(x, f, rbw * 1e3, o)}
                real, calc = res[f"{w}_real"], res[f"{w}_calc"]
                main = calc > calc.max() - 20
                d = 10 * np.log10((10 ** (real[main] / 10)).sum() / (10 ** (calc[main] / 10)).sum())
                print(f"  {w}: power of the signal, measured minus calculated: {d:+.1f} dB", flush=True)
            np.savez(OUT / f"{case}.npz", **res)
    finally:
        off()
        sa.cmd("spur auto")
        sa.cmd("rbw auto")
    draw()


if __name__ == "__main__":
    main()
