import sys, numpy as np, soundfile as sf, librosa, pyloudnorm as pyln
from scipy.signal import welch
def measure(path, start=0, dur=600):
    info = sf.info(path); sr = info.samplerate
    y, sr = sf.read(path, start=int(start*sr), frames=int(dur*sr), dtype='float32', always_2d=True)
    if y.shape[1] == 1: y = np.repeat(y, 2, 1)
    L, R = y[:,0], y[:,1]; mid = (L+R)/2; side = (L-R)/2
    out = {}
    out['lufs'] = pyln.Meter(sr).integrated_loudness(y)
    rms = np.sqrt(np.mean(mid**2)); out['crest_dB'] = 20*np.log10(np.max(np.abs(mid))/rms)
    out['side/mid_dB'] = 10*np.log10(np.mean(side**2)/np.mean(mid**2)+1e-12)
    out['LR_corr'] = float(np.corrcoef(L, R)[0,1])
    f, P = welch(mid, sr, nperseg=8192)
    tot = P.sum()
    bands = [(20,60),(60,120),(120,250),(250,500),(500,1000),(1000,2000),(2000,4000),(4000,8000),(8000,16000)]
    out['bands_dB'] = ' '.join(f"{10*np.log10(P[(f>=a)&(f<b)].sum()/tot+1e-12):6.1f}" for a,b in bands)
    c = np.cumsum(P)/tot
    out['rolloff85_Hz'] = float(f[np.searchsorted(c, .85)]); out['rolloff99_Hz'] = float(f[np.searchsorted(c, .99)])
    out['centroid_Hz'] = float((f*P).sum()/tot)
    # side energy by region (stereo width of lows vs highs)
    fs, Ps = welch(side, sr, nperseg=8192)
    for a,b,n in [(20,200,'lo'),(200,2000,'mid'),(2000,16000,'hi')]:
        out[f'width_{n}_dB'] = 10*np.log10(Ps[(fs>=a)&(fs<b)].sum()/(P[(f>=a)&(f<b)].sum()+1e-20)+1e-12)
    m22 = librosa.resample(mid, orig_sr=sr, target_sr=22050)
    H, Pc = librosa.effects.hpss(m22[:22050*120])
    out['perc/harm_dB'] = 10*np.log10(np.mean(Pc**2)/np.mean(H**2))
    oenv = librosa.onset.onset_strength(y=m22, sr=22050)
    on = librosa.onset.onset_detect(onset_envelope=oenv, sr=22050)
    out['onsets/s'] = len(on)/(len(m22)/22050)
    # short-term loudness variation (3 s windows)
    w = 3*sr; st = np.array([10*np.log10(np.mean(mid[i:i+w]**2)+1e-12) for i in range(0, len(mid)-w, w)])
    out['st_level_std_dB'] = float(st.std()); out['st_p10-p90_dB'] = float(np.percentile(st,90)-np.percentile(st,10))
    # spectral flatness / flux of harmonic content
    S = np.abs(librosa.stft(m22[:22050*120], n_fft=2048))
    out['flatness'] = float(librosa.feature.spectral_flatness(S=S).mean())
    # envelope modulation depth at beat rate: ratio of 10ms-RMS p95 to p50 (punch)
    e = librosa.feature.rms(y=m22, frame_length=512, hop_length=256)[0]
    out['env_p95/p50_dB'] = 20*np.log10(np.percentile(e,95)/np.percentile(e,50))
    return out
if __name__ == '__main__':
    for p in sys.argv[1:]:
        m = measure(p)
        print('==', p.split('/')[-1])
        for k,v in m.items(): print(f"  {k:18s} {v if isinstance(v,str) else round(float(v),2)}")
