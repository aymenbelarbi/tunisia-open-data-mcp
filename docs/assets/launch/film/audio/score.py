#!/usr/bin/env python3
"""Original soundtrack, pure numpy additive synthesis.
usage: python3 score.py cues.json score.wav
Decay convention: a stated "decay D s" is an exponential envelope with time constant D/3
(about -26 dB at D) unless a time constant is stated explicitly (arp pluck: tau = 0.25 s).
"""
import sys, json, wave
import numpy as np

FS = 48000
N = 2_688_000
MASTER_GAIN = 1.28  # set by measurement against -16 LUFS
LEVELS = dict(pad=0.045, arp=0.075, bass=0.30, kick=0.45, hat=0.020, evt=1.0, drone=0.05)
WET_DB = -14.0

rng = np.random.RandomState(20240601)
NOTE = {'C': 0, 'D': 2, 'E': 4, 'F': 5, 'G': 7, 'A': 9, 'B': 11}


def midi(name):
    return 12 * (int(name[-1]) + 1) + NOTE[name[0]]


def mf(m):
    return 440.0 * 2 ** ((m - 69) / 12.0)


def nf(name):
    return mf(midi(name))


def ramp(x):
    x = np.clip(x, 0, 1)
    return 0.5 - 0.5 * np.cos(np.pi * x)


def taper(sig, att_s=0.004, rel_s=0.02):
    n = len(sig)
    a = min(int(att_s * FS), n // 2)
    r = min(int(rel_s * FS), n // 2)
    sig = sig.copy()
    if a > 0:
        sig[:a] *= ramp(np.arange(a) / a)
    if r > 0:
        sig[n - r:] *= ramp(np.arange(r)[::-1] / r)
    return sig


def fmask(n, lo, hi, w):
    f = np.fft.rfftfreq(n, 1.0 / FS)
    m = np.ones_like(f)
    if lo is not None:
        m *= ramp((f - (lo - w)) / w) if lo > 0 else 1
    if hi is not None:
        m *= 1 - ramp((f - hi) / w)
    return m


def bandnoise(rs, n, lo, hi, w):
    x = rs.randn(n)
    y = np.fft.irfft(np.fft.rfft(x) * fmask(n, lo, hi, w), n)
    return y / (np.sqrt(np.mean(y ** 2)) + 1e-12)


def pan_gains(p):
    a = (np.clip(p, -1, 1) + 1) * np.pi / 4
    return np.cos(a), np.sin(a)


def put(L, R, t, sig, pan=0.0, gain=1.0):
    s = int(round(t * FS))
    n = len(sig)
    if s >= len(L) or s + n <= 0:
        return
    a = max(0, -s)
    b = min(n, len(L) - s)
    gl, gr = pan_gains(pan)
    L[s + a:s + b] += sig[a:b] * gain * gl
    R[s + a:s + b] += sig[a:b] * gain * gr


# ---------------------------------------------------------------- timbres
def pluck(f, tau=0.25, rolloff=1.6, fmax=12000.0, dur=1.4, nmax=24):
    t = np.arange(int(dur * FS)) / FS
    y = np.zeros_like(t)
    n = 1
    while n <= nmax and n * f < fmax:
        y += n ** -rolloff * np.sin(2 * np.pi * f * n * t) * np.exp(-t / (tau / (1 + 0.5 * (n - 1))))
        n += 1
    y *= 1.0 / 1.0
    return taper(y, 0.004, 0.03)


def bell(f, tau, dur, partial=2.76, pamp=10 ** (-18 / 20)):
    t = np.arange(int(dur * FS)) / FS
    y = np.sin(2 * np.pi * f * t) * np.exp(-t / tau)
    y += pamp * np.sin(2 * np.pi * f * partial * t) * np.exp(-t / (tau * 0.6))
    return taper(y, 0.004, 0.03)


def sweep_noise(rs, dur, f0, f1, ends_sharp=True):
    n = int(round(dur * FS))
    x = rs.randn(n)
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(n, 1.0 / FS)
    f[0] = 1.0
    lf = np.log2(f)
    K = 16
    cs = np.geomspace(min(f0, f1) * 0.7, max(f0, f1) * 1.4, K)
    tt = np.arange(n) / max(n - 1, 1)
    cur = f0 * (f1 / f0) ** tt
    out = np.zeros(n)
    for c in cs:
        m = np.exp(-0.5 * ((lf - np.log2(c)) / 0.4) ** 2)
        m[0] = 0
        yk = np.fft.irfft(X * m, n)
        g = np.exp(-0.5 * ((np.log2(c) - np.log2(cur)) / 0.45) ** 2)
        out += yk * g
    return out / (np.sqrt(np.mean(out ** 2)) + 1e-12)


# ---------------------------------------------------------------- pad
VOIC = {
    'Am': (45, [57, 60, 64, 71]),
    'F': (41, [57, 60, 65, 64]),
    'C': (48, [55, 60, 64, 74]),
    'G': (43, [55, 59, 62, 69]),
    'Em': (40, [55, 59, 64, 74]),
}
DET = [-6, -2, 2, 6]
RAW = int(4.0 * FS)
_pad_cache = {}


def pad_voices(m):
    if m in _pad_cache:
        return _pad_cache[m]
    t = (np.arange(RAW) / FS).astype(np.float64)
    f0 = mf(m)
    r = np.random.RandomState(100 + m)
    vs = []
    for c in DET:
        f = f0 * 2 ** (c / 1200.0)
        y = np.zeros(RAW)
        ph = r.uniform(0, 2 * np.pi, 12)
        for n in range(1, 13):
            if n * f > 16000:
                break
            y += n ** -1.8 * np.sin(2 * np.pi * f * n * t + ph[n - 1])
        vs.append(y.astype(np.float32))
    _pad_cache[m] = vs
    return vs


def pad_note(L, R, t0, m, dur_hold, gain, width, env):
    """env(t_array) -> envelope. dur_hold: render length in s."""
    n = int(dur_hold * FS)
    tt = np.arange(n) / FS
    e = env(tt)
    vs = pad_voices(m)
    pans = np.array([-1, -0.35, 0.35, 1.0]) * width
    yl = np.zeros(n)
    yr = np.zeros(n)
    for v, p in zip(vs, pans):
        gl, gr = pan_gains(p)
        yl += v[:n] * gl
        yr += v[:n] * gr
    s = int(round(t0 * FS))
    e2 = min(n, len(L) - s)
    L[s:s + e2] += (yl * e * gain / 2.0)[:e2]
    R[s:s + e2] += (yr * e * gain / 2.0)[:e2]


def bar_section(b):
    if b <= 4: return 1
    if b <= 8: return 2
    if b <= 13: return 3
    if b <= 21: return 4
    if b <= 24: return 5
    return 6


def main(cues_path, out_path):
    cues = json.load(open(cues_path))
    fs = cues.get('sample_rate', FS)
    assert fs == FS
    chords = cues['chords_by_bar']
    BAR = 2.0
    BEAT = 0.5
    ev = cues['events']

    padL = np.zeros(N); padR = np.zeros(N)
    arpL = np.zeros(N); arpR = np.zeros(N)
    wL = np.zeros(N); wR = np.zeros(N)       # other reverb sources
    dL = np.zeros(N); dR = np.zeros(N)       # dry-only (kick, bass, drone)

    # ---------- arrangement tables (bar numbers 1-based)
    kick_bars = list(range(9, 22)) + [25, 26]
    bass_bars = list(range(9, 22)) + [25, 26]
    hat_bars = [7, 8] + list(range(9, 22)) + [25, 26]
    arp_bars = list(range(5, 27))
    pad_gain = {1: 0.70, 2: 0.88, 3: 1.05, 4: 1.20, 5: 1.10, 6: 1.15, 7: 1.15, 8: 1.20}
    for b in range(9, 22): pad_gain[b] = 1.0
    pad_gain.update({22: 1.10, 23: 1.15, 24: 1.20, 25: 1.15, 26: 1.15, 27: 1.8})
    arp_gain = {b: 1.0 for b in range(5, 9)}
    arp_gain.update({b: 1.0 for b in range(9, 14)})
    arp_gain.update({b: 1.0 for b in range(14, 22)})
    arp_gain.update({22: 1.1, 23: 1.1, 24: 1.1, 25: 0.9, 26: 0.9})

    # ---------- pad
    for b in range(1, 28):
        c = chords[b - 1]
        root, ups = VOIC[c]
        t0 = (b - 1) * BAR
        wide = b in (25, 26)
        width = 0.9 if wide else 0.35
        g = pad_gain[b] * LEVELS['pad']
        notes = [(root, 0.5)] + [(m, 1.0) for m in ups]
        if wide:
            notes += [(ups[1] + 12, 0.4), (ups[2] + 12, 0.4), (root + 12, 0.35)]
        if b == 27:
            hold = 55.9 - t0
            env = lambda tt: ramp(tt / 0.6) * np.exp(-np.maximum(tt - 0.6, 0) / 2.2)
        else:
            hold = BAR + 1.0
            env = lambda tt: ramp(tt / 0.6) * (1 - ramp((tt - BAR) / 1.0))
        for m, w in notes:
            pad_note(padL, padR, t0, m, hold, g * w, width, env)

    # ---------- sparse bells in S1 (bars 3-4)
    for t, nm in [(4.5, 'E5'), (5.25, 'G5'), (6.5, 'D5'), (7.5, 'B5')]:
        put(wL, wR, t, bell(nf(nm), 0.5, 2.5), pan=0.3 if nm in ('E5', 'D5') else -0.3, gain=0.05)

    # ---------- sub drone S1 (dry)
    n = int(8.8 * FS)
    tt = np.arange(n) / FS
    dr = np.sin(2 * np.pi * 55 * tt) + 0.25 * np.sin(2 * np.pi * 110 * tt)
    dr *= ramp(tt / 3.0) * (1 - ramp((tt - 8.0) / 0.8))
    put(dL, dR, 0, dr, 0, LEVELS['drone'])

    # ---------- kick
    kt = []
    for b in kick_bars:
        for k in range(4):
            kt.append((b - 1) * BAR + k * BEAT)
    kn = int(0.45 * FS)
    tk = np.arange(kn) / FS
    fk = 48 + 62 * np.exp(-tk / 0.02)
    ph = 2 * np.pi * np.cumsum(fk) / FS
    kick = np.sin(ph) * np.exp(-tk / (0.22 / 3))
    kick = taper(kick, 0.003, 0.05)
    for t in kt:
        put(dL, dR, t, kick, 0, LEVELS['kick'])

    # duck curve
    duck = np.ones(N)
    dn = int(0.14 * FS)
    td = np.arange(dn) / FS
    shape = ramp(td / 0.008) * (1 - ramp((td - 0.04) / 0.09))
    dcurve = 1 - (1 - 10 ** (-2.0 / 20)) * shape
    for t in kt:
        s = int(round(t * FS))
        e = min(N, s + dn)
        duck[s:e] *= dcurve[:e - s]

    # ---------- bass
    for b in bass_bars:
        c = chords[b - 1]
        f = mf(VOIC[c][0])
        t0 = (b - 1) * BAR
        for slot, dur in [(0, 0.70), (3, 0.20), (4, 0.45), (6, 0.42)]:
            nn = int(dur * FS)
            t_ = np.arange(nn) / FS
            y = np.sin(2 * np.pi * f * t_) + 0.18 * np.sin(2 * np.pi * 2 * f * t_)
            y *= np.exp(-t_ / 0.5)
            y = taper(y, 0.010, 0.035)
            put(dL, dR, t0 + slot * 0.25, y, 0, LEVELS['bass'])

    # ---------- arp
    pat_vel = [1, .6, .8, .6, .9, .6, .8, .6]
    for b in arp_bars:
        sec = bar_section(b)
        c = chords[b - 1]
        ups = sorted(VOIC[c][1])
        if sec == 4:
            tones = [m for m in ups] * 2
            tones = [m for m in ups] + [m for m in ups]
            mask = [1, 0, 1, 0, 1, 1, 0, 1]
            gainb = 0.9
        elif sec == 6:
            tones = [m + 24 for m in ups] + [m + 24 for m in ups]
            tones = [m + 24 for m in ups[:4]] + [m + 36 for m in ups[:3]] + [ups[0] + 36 - 0]
            tones = [ups[0] + 24, ups[1] + 24, ups[2] + 24, ups[3] + 24, ups[0] + 36, ups[1] + 36, ups[2] + 36, ups[3] + 24]
            mask = [1] * 8
            gainb = 0.75
        else:
            tones = [m + 12 for m in ups] + [m + 24 for m in ups]
            mask = [1] * 8
            gainb = 1.0
        w = 0.7 if b in (25, 26) else 0.3
        for i in range(8):
            if not mask[i]:
                continue
            t = (b - 1) * BAR + i * 0.25
            m = tones[i]
            sig = pluck(mf(m))
            p = w * (1 if i % 2 == 0 else -1)
            g = LEVELS['arp'] * arp_gain[b] * gainb * pat_vel[i] * (1.0 if m < 84 else 0.8)
            put(arpL, arpR, t, sig, p, g)
            for k in range(1, 4):
                te = t + 0.375 * k
                if b >= 26 and te >= 52.0:
                    break
                put(arpL, arpR, te, sig, -p, g * 10 ** (-7.0 * k / 20))

    padL *= duck; padR *= duck
    arpL *= duck; arpR *= duck

    # ---------- hats
    hats = []
    for i in range(8):
        r = np.random.RandomState(500 + i)
        nn = int(0.1 * FS)
        x = bandnoise(r, nn, 6000, 10000, 1500)
        tt = np.arange(nn) / FS
        x = taper(x * np.exp(-tt / 0.011), 0.003, 0.02)
        hats.append(x)
    for b in hat_bars:
        for i in range(8):
            t = (b - 1) * BAR + i * 0.25
            off = (i % 2 == 1)
            put(wL, wR, t, hats[(b * 8 + i) % 8], 0.15 * (1 if off else -1),
                LEVELS['hat'] * (1.7 if off else 1.0))

    # ---------- music-layer risers (arrangement)
    def swell(t, dur, amp, f0, f1, seed):
        r = np.random.RandomState(seed)
        y = sweep_noise(r, dur, f0, f1)
        e = (np.arange(len(y)) / len(y)) ** 2
        y = taper(y * e, 0.004, 0.015)
        put(wL, wR, t, y, 0, amp)
        # wide: second decorrelated copy
        y2 = taper(sweep_noise(np.random.RandomState(seed + 1), dur, f0, f1) * e, 0.004, 0.015)
        put(wL, wR, t, y2, 0.6, amp * 0.6)
    swell(14.0, 2.0, 0.035, 400, 3500, 31)      # bar 8
    swell(24.0, 2.0, 0.018, 400, 3000, 32)      # bar 13 (small)
    swell(46.0, 2.0, 0.040, 300, 6000, 33)      # bar 24

    # ---------- sound events
    E = LEVELS['evt']
    for idx, e in enumerate(ev):
        t = e['t']
        ty = e['type']
        r = np.random.RandomState(7000 + int(round(t * 1000)) * 13 + sum(map(ord, ty)))
        if ty == 'ping':
            put(wL, wR, t, bell(nf(e['note']), 1.2 / 3, 2.2), 0, 0.20 * E)
        elif ty == 'shimmer':
            dur = e['dur']
            notes = ['A5', 'C6', 'D6', 'E6', 'G6', 'A6']
            cnt = int(round(14 * dur))
            us = np.sort(r.rand(cnt))
            for u in us:
                tg = t + dur * np.sqrt(u)
                nm = notes[r.randint(len(notes))]
                amp = 0.012 * (0.4 + 0.6 * np.sqrt(u))
                put(wL, wR, tg, bell(nf(nm), 0.18, 0.9), r.uniform(-0.9, 0.9), amp * E)
        elif ty == 'tick':
            n8 = int(0.008 * FS)
            x = bandnoise(r, n8, None, 4000, 2000) * np.hanning(n8)
            nb = int(0.012 * FS)
            tb = np.arange(nb) / FS
            bl = np.sin(2 * np.pi * nf('E6') * tb) * np.hanning(nb)
            y = np.zeros(nb)
            y[:n8] += 0.5 * x
            y += 0.7 * bl
            y *= 10 ** (-30 / 20) / np.max(np.abs(y))
            put(wL, wR, t, y, 0, E)
        elif ty == 'pluck':
            sig = pluck(nf(e['note']), tau=0.28, rolloff=1.1, fmax=15000, dur=1.5, nmax=30)
            g = 0.085 * E
            put(wL, wR, t, sig, 0.15, g)
            for k in range(1, 4):
                put(wL, wR, t + 0.375 * k, sig, -0.15 * (1 if k % 2 else -1) if False else -0.5 * (1 if k % 2 else -1),
                    g * 10 ** (-7.0 * k / 20))
        elif ty == 'reveal_soft':
            nn = int(0.8 * FS)
            tt = np.arange(nn) / FS
            th = np.sin(2 * np.pi * 70 * tt) * np.exp(-tt / (0.35 / 3))
            put(wL, wR, t, taper(th, 0.005, 0.03), 0, 0.18 * E)
            dur = 1.3
            nn = int(dur * FS)
            for pan in (-0.5, 0.5):
                x = bandnoise(r, nn, 1500, 9000, 1500)
                tt = np.arange(nn) / FS
                env = np.where(tt < 0.5, ramp(tt / 0.5) ** 1.5, np.exp(-(tt - 0.5) / (0.8 / 3)))
                x = taper(x * env, 0.01, 0.1)
                put(wL, wR, t - 0.5, x, pan, 0.035 * E)
        elif ty == 'impact':
            nn = int(1.3 * FS)
            tt = np.arange(nn) / FS
            fq = 40 + 50 * np.exp(-tt / 0.04)
            ph = 2 * np.pi * np.cumsum(fq) / FS
            y = np.sin(ph) * np.exp(-tt / (0.5 / 3))
            put(wL, wR, t, taper(y, 0.004, 0.05), 0, 0.12 * E)
            nb = int(0.5 * FS)
            x = bandnoise(r, nb, None, 2000, 1000)
            tb = np.arange(nb) / FS
            put(wL, wR, t, taper(x * np.exp(-tb / 0.07), 0.004, 0.05), 0, 0.07 * E)
        elif ty in ('whoosh', 'whoosh_small', 'riser'):
            dur = e['dur']
            amp = 0.075 * E * (0.5 if ty == 'whoosh_small' else 1.0)
            x = sweep_noise(r, dur, 400, 3000)
            env = (np.arange(len(x)) / len(x)) ** 2
            x = taper(x * env, 0.004, 0.015)
            put(wL, wR, t, x, -0.2, amp)
            x2 = taper(sweep_noise(r, dur, 400, 3000) * env, 0.004, 0.015)
            put(wL, wR, t, x2, 0.4, amp * 0.7)
            if ty == 'riser':
                nn = int(round(dur * FS))
                tt = np.arange(nn) / FS
                fq = 440 * 2 ** (tt / dur)
                ph = 2 * np.pi * np.cumsum(fq) / FS
                y = np.sin(ph) * (tt / dur) ** 1.5
                put(wL, wR, t, taper(y, 0.004, 0.015), 0, 0.03 * E)
        elif ty == 'blip':
            for i, nm in enumerate(['E5', 'A5']):
                nn = int(0.08 * FS)
                tt = np.arange(nn) / FS
                f = nf(nm)
                y = np.sin(2 * np.pi * f * tt) + 0.2 * np.sin(2 * np.pi * 2 * f * tt)
                put(wL, wR, t + 0.08 * i, taper(y, 0.005, 0.02), 0.1, 0.07 * E)
        elif ty == 'confirm':
            for i, nm in enumerate(['A5', 'C6', 'E6']):
                put(wL, wR, t + 0.07 * i, bell(nf(nm), 0.14, 0.8), 0.1 * (i - 1), 0.06 * E)
        elif ty == 'typing':
            tc = t
            while tc < t + e['dur']:
                nn = int(0.006 * FS)
                x = bandnoise(r, nn, None, 3000, 1500) * np.hanning(nn)
                x *= 10 ** (-34 / 20) / np.max(np.abs(x))
                put(wL, wR, tc, x, r.uniform(-0.3, 0.3), E)
                tc += r.uniform(0.06, 0.09)
        elif ty == 'points':
            cnt = e['count']
            step = e['dur'] / cnt
            for i in range(cnt):
                tp = t + (i + 0.5) * step + r.uniform(-0.3, 0.3) * step
                nm = ['A5', 'C6', 'D6', 'E6'][r.randint(4)]
                y = pluck(nf(nm), tau=0.07, rolloff=1.3, fmax=15000, dur=0.5)
                y *= 10 ** (-32 / 20) / np.max(np.abs(y))
                put(wL, wR, tp, y, r.uniform(-0.5, 0.5), E)
        elif ty == 'chime':
            put(wL, wR, t, bell(nf('A5'), 0.5, 3.0), -0.15, 0.13 * E)
            put(wL, wR, t, bell(nf('E6'), 0.5, 3.0), 0.15, 0.10 * E)
        else:
            raise ValueError(ty)

    # ---------- reverb
    rl = int(1.6 * FS)
    ir = []
    for seed in (901, 902):
        r = np.random.RandomState(seed)
        x = r.randn(rl)
        x = np.fft.irfft(np.fft.rfft(x) * fmask(rl, 150, 4500, 2500) , rl)
        tt = np.arange(rl) / FS
        x *= np.exp(-6.9 * tt / 1.6)
        x *= ramp(tt / 0.004)
        x = np.roll(x, int(0.012 * FS)); x[:int(0.012 * FS)] = 0
        x /= np.sqrt(np.sum(x ** 2))
        ir.append(x)
    bus = [padL + arpL + wL, padR + arpR + wR]
    nfft = 1 << int(np.ceil(np.log2(N + rl)))
    wet = []
    for ch in range(2):
        y = np.fft.irfft(np.fft.rfft(bus[ch], nfft) * np.fft.rfft(ir[ch], nfft), nfft)[:N]
        wet.append(y)
    wg = 10 ** (WET_DB / 20)
    outL = bus[0] + dL + wg * wet[0]
    outR = bus[1] + dR + wg * wet[1]

    # ---------- master
    t = np.arange(N) / FS
    fade = np.ones(N)
    fi = int(0.02 * FS)
    fade[:fi] = ramp(np.arange(fi) / fi)
    fade *= 1 - ramp((t - 54.9) / (55.85 - 54.9))
    fade[t >= 55.85] = 0.0
    out = np.stack([outL, outR]) * fade
    out = np.tanh(out * 1.5) / 1.5
    out *= MASTER_GAIN
    out -= out.mean(axis=1, keepdims=True) * fade  # remove any residual DC
    out *= fade
    pcm = np.round(np.clip(out, -1, 1) * 32767).astype('<i2')
    inter = np.empty(2 * N, dtype='<i2')
    inter[0::2] = pcm[0]; inter[1::2] = pcm[1]
    with wave.open(out_path, 'wb') as w:
        w.setnchannels(2); w.setsampwidth(2); w.setframerate(FS)
        w.writeframes(inter.tobytes())


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
