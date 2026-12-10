import sys, numpy as np, librosa
# How loop-like is the music? Correlate the mel spectrogram with itself at lags of 4..40 s
# and report the strongest lag: high = an identifiable loop returns; low = material keeps changing.
for p in sys.argv[1:]:
    y, sr = librosa.load(p, sr=11025, mono=True, offset=20, duration=150)
    S = librosa.power_to_db(librosa.feature.melspectrogram(y=y, sr=sr, n_fft=2048, hop_length=1024, n_mels=48))
    S = S - S.mean(axis=1, keepdims=True); S /= (np.linalg.norm(S, axis=0, keepdims=True)+1e-9)
    fps = sr/1024; best=(0,0)
    for lag in range(int(4*fps), int(40*fps)):
        c = float(np.mean(np.sum(S[:, :-lag]*S[:, lag:], axis=0)))
        if c > best[0]: best=(c, lag/fps)
    base = float(np.mean(np.sum(S[:, :-int(53.7*fps)]*S[:, int(53.7*fps):], axis=0)))
    print(f"{p.split('/')[-1][:44]:44s} best loop corr {best[0]:.2f} at {best[1]:5.1f}s   unrelated-lag corr {base:.2f}")
