"""Measure one audio file in depth and write the result as JSON.

    python tools/analysis/deep.py track.wav out.json

Behind docs/RESEARCH2.md. Beyond measure.py and repeat.py it gives octave
bands and spectrum slope, stereo width per band, the noise floor, spectral
flux, and "pump" (how far the harmonic part's level moves across the beat).
Onsets and tempo are found with plain numpy: librosa's own peak picker
crashed here (numba). Run one process per file (xargs -P), not a Pool.
"""
import sys, json, os, numpy as np, soundfile as sf, librosa, pyloudnorm as pyln, warnings
from scipy.signal import welch, butter, sosfiltfilt
warnings.filterwarnings("ignore")
OCT = [31.5, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]
def db(x): return 10*np.log10(x+1e-20)
def measure(path):
    info = sf.info(path); sr = info.samplerate
    y, sr = sf.read(path, frames=int(600*sr), dtype='float32', always_2d=True)
    if y.shape[1] == 1: y = np.repeat(y, 2, 1)
    # trim leading/trailing silence
    a = np.abs(y).max(1); nz = np.where(a > 1e-3)[0]
    y = y[nz[0]:nz[-1]+1]
    L, R = y[:,0], y[:,1]; mid = (L+R)/2; side = (L-R)/2
    o = {'file': os.path.basename(path), 'dur': len(y)/sr}
    meter = pyln.Meter(sr); o['lufs'] = meter.integrated_loudness(y)
    # short-term loudness (3 s, 1 s hop) -> LRA-like p95-p10 of gated values
    w, h = 3*sr, sr
    st = np.array([db(np.mean(mid[i:i+w]**2)) for i in range(0, len(mid)-w, h)])
    g = st[st > st.max()-30]
    o['lra'] = float(np.percentile(g,95)-np.percentile(g,10)); o['lvl_std'] = float(g.std())
    rms = np.sqrt(np.mean(mid**2)); o['crest'] = float(20*np.log10(np.abs(mid).max()/rms))
    o['peak_db'] = float(20*np.log10(np.abs(y).max()))
    # LTAS
    f, P = welch(mid, sr, nperseg=16384); tot = P[(f>=20)].sum()
    for c in OCT:
        o[f'o{c:g}'] = float(db(P[(f>=c/2**.5)&(f<c*2**.5)].sum()/tot))
    sel = (f>=100)&(f<=6000)
    # slope of octave-band-normalised (per-octave energy) spectrum: fit 1/3-oct band levels vs log2 f
    cs = 100*2**(np.arange(0, 18)/3); lv = [db(P[(f>=c/2**(1/6))&(f<c*2**(1/6))].sum()) for c in cs]
    o['slope_db_oct'] = float(np.polyfit(np.log2(cs), lv, 1)[0])
    c = np.cumsum(P)/P.sum()
    for q in (85, 95, 99): o[f'roll{q}'] = float(f[np.searchsorted(c, q/100)])
    o['centroid'] = float((f*P).sum()/P.sum())
    o['sub_lt45'] = float(db(P[(f>=20)&(f<45)].sum()/tot)); o['pres_2k5'] = float(db(P[(f>=2000)&(f<5000)].sum()/tot))
    o['air_gt8k'] = float(db(P[f>=8000].sum()/tot))
    lowf = f[(f>=30)&(f<150)]; o['low_peak_hz'] = float(lowf[np.argmax(P[(f>=30)&(f<150)])])
    fs, Ps = welch(side, sr, nperseg=16384)
    o['side_mid'] = float(db(np.mean(side**2)/np.mean(mid**2)))
    for a_, b_, n in [(20,200,'lo'),(200,2000,'mid'),(2000,16000,'hi')]:
        o[f'w_{n}'] = float(db(Ps[(fs>=a_)&(fs<b_)].sum()/(P[(f>=a_)&(f<b_)].sum()+1e-20)))
    o['lr_corr'] = float(np.corrcoef(L, R)[0,1])
    # noise floor: quietest 50 ms frames vs median, and their brightness
    fr = librosa.util.frame(mid, frame_length=2048, hop_length=2048); e = db((fr**2).mean(0))
    e2 = e[e > e.max()-70]
    o['floor_p2_rel'] = float(np.percentile(e2, 2)-np.median(e2))
    o['floor_p2_dbfs'] = float(np.percentile(e2, 2))
    # librosa section on <= 200 s at 22.05k
    m = librosa.resample(mid[:sr*200], orig_sr=sr, target_sr=22050); s2 = 22050
    H, Pc = librosa.effects.hpss(m)
    o['perc_harm'] = float(db(np.mean(Pc**2)/np.mean(H**2)))
    env = librosa.feature.rms(y=m, frame_length=512, hop_length=256)[0]
    o['env_p95_p50'] = float(20*np.log10(np.percentile(env,95)/np.percentile(env,50)))
    oenv = librosa.onset.onset_strength(y=m, sr=s2, hop_length=256)
    from scipy.signal import find_peaks
    fps = s2/256
    oe = oenv - np.minimum.accumulate(oenv)*0; oe = oe/ (oe.max()+1e-9)
    # local-mean threshold peak picking (librosa's own picker crashes here)
    k = int(0.1*fps); lm = np.convolve(oe, np.ones(2*k+1)/(2*k+1), 'same')
    pk, _ = find_peaks(oe - lm, height=0.03, distance=max(1, int(0.03*fps)))
    on = pk/fps
    o['onsets_s'] = len(on)/(len(m)/s2)
    # tempo: autocorrelation of the onset envelope, weighted toward 80 bpm
    x = oe - oe.mean(); ac = np.correlate(x, x, 'full')[len(x)-1:]
    lags = np.arange(int(fps*60/200), int(fps*60/40)); bp = 60*fps/lags
    wgt = np.exp(-0.5*(np.log2(bp/80)/0.9)**2)
    lag = lags[np.argmax(ac[lags]*wgt)]
    # refine the period, then find the phase that collects the most onset energy
    best = (-1, lag, 0)
    for per in np.linspace(lag*0.985, lag*1.015, 61):
        nb = int(len(oe)/per) - 1
        for ph_ in np.linspace(0, per, 24, endpoint=False):
            idx = (ph_ + per*np.arange(nb)).astype(int); sc = oe[idx].sum()
            if sc > best[0]: best = (sc, per, ph_)
    per, ph0 = best[1], best[2]
    beats = (ph0 + per*np.arange(int(len(oe)/per)-1))/fps
    tempo = 60*fps/per; t = tempo
    while t > 112: t /= 2
    while t < 52: t *= 2
    o['bpm'] = t; o['bpm_raw'] = tempo
    # swing: phase of onsets between consecutive beats (beat grid at raw tempo; fold to the 8th of the felt tempo)
    if len(beats) > 8:
        ph = []
        for x in on:
            i = np.searchsorted(beats, x) - 1
            if 0 <= i < len(beats)-1: ph.append((x-beats[i])/(beats[i+1]-beats[i]))
        ph = np.array(ph)
        if tempo > 112: ph = ph  # raw beat = felt 8th: swing shows in 16ths; skip
        mid8 = ph[(ph > 0.40) & (ph < 0.75)]
        o['swing8'] = float(np.median(mid8)) if len(mid8) > 10 and tempo <= 112 else None
        o['on_grid_frac'] = float(np.mean((ph < 0.06) | (ph > 0.94)))
    # pump: beat-synchronous envelope of the harmonic part (dB swing within the beat)
    he = librosa.feature.rms(y=H, frame_length=512, hop_length=128)[0]; ht = np.arange(len(he))*128/s2
    if len(beats) > 8:
        grid = np.linspace(0, 1, 17)[:-1]; acc = []
        for i in range(len(beats)-1):
            acc.append(np.interp(beats[i]+grid*(beats[i+1]-beats[i]), ht, he))
        prof = db(np.mean(np.array(acc)**2, 0)); o['pump_db'] = float(prof.max()-prof.min())
    S = np.abs(librosa.stft(m, n_fft=2048, hop_length=512))
    o['flatness'] = float(librosa.feature.spectral_flatness(S=S).mean())
    Sn = S/(S.sum(0, keepdims=True)+1e-9); o['flux'] = float(np.sqrt((np.diff(Sn, axis=1)**2).sum(0)).mean())
    # loop self-similarity (repeat.py)
    yl = librosa.resample(mid[sr*20:sr*170], orig_sr=sr, target_sr=11025)
    if len(yl) > 11025*60:
        M = librosa.power_to_db(librosa.feature.melspectrogram(y=yl, sr=11025, n_fft=2048, hop_length=1024, n_mels=48))
        M = M - M.mean(1, keepdims=True); M /= (np.linalg.norm(M, axis=0, keepdims=True)+1e-9); fps = 11025/1024; best = (0, 0)
        for lag in range(int(4*fps), min(int(40*fps), M.shape[1]-10)):
            cc = float(np.mean(np.sum(M[:, :-lag]*M[:, lag:], 0)))
            if cc > best[0]: best = (cc, lag/fps)
        o['loop_corr'], o['loop_lag'] = best
    # harmony: chroma concentration and how often the strongest chroma changes
    C = librosa.feature.chroma_cqt(y=H, sr=s2, hop_length=2048)
    cm = C.mean(1); cm /= cm.sum(); o['chroma_entropy'] = float(-(cm*np.log2(cm+1e-9)).sum())
    # pitch register of the harmonic part: energy-weighted mean of CQT bins (MIDI)
    Q = np.abs(librosa.cqt(H, sr=s2, hop_length=2048, fmin=librosa.note_to_hz('C1'), n_bins=84))**2
    mm = Q.mean(1); o['reg_midi'] = float((np.arange(84)+24) @ mm / mm.sum())
    return o
if __name__ == '__main__':
    o = measure(sys.argv[1])
    json.dump(o, open(sys.argv[2], 'w'))
