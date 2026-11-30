# Parameter extraction from reference recordings (analysis only; audio is never copied into the engine)
import numpy as np, scipy.io.wavfile as wf, scipy.signal as ss, glob, re, json, warnings
warnings.filterwarnings('ignore')
import os, sys
# Reference recordings live OUTSIDE the repo (never commit them). Pass the folder as an argument or TIMPANI_REF_DIR.
REF_DIR = sys.argv[1] if len(sys.argv) > 1 else os.environ.get('TIMPANI_REF_DIR', '')
if not REF_DIR: sys.exit('usage: python3 %s <folder with reference WAVs like 1_G1_mf.wav>' % sys.argv[0])
files=sorted(glob.glob(os.path.join(REF_DIR, '**', '*_[A-G]*_*.wav'), recursive=True), key=lambda f: os.path.basename(f).split('-',1)[-1])
lit={(0,1):.873,(1,1):1,(2,1):1.494,(0,2):1.651,(3,1):1.946,(1,2):2.072,(4,1):2.428,(2,2):2.723,(5,1):2.831,(0,3):2.952,(6,1):3.211,(3,2):3.271}
out={}
for f in files:
    name=os.path.basename(f).split('-',1)[-1][:-4]
    sr,x=wf.read(f); x=x.astype(float).mean(1)/32768
    env=np.abs(ss.hilbert(ss.sosfilt(ss.butter(2,40,'hp',fs=sr,output='sos'),x)))
    on=np.argmax(env>0.2*env.max()); on=max(on-int(.005*sr),0)
    seg=x[on+int(.08*sr):on+int(1.2*sr)]
    N=1<<20; X=np.abs(np.fft.rfft(seg*np.hanning(len(seg)),N)); fr=np.fft.rfftfreq(N,1/sr)
    band=(fr>35)&(fr<900); Xd=20*np.log10(X+1e-12); Xd-=Xd[band].max()
    pk,_=ss.find_peaks(np.where(band,Xd,-200),prominence=8,height=-45,distance=int(3/(fr[1])))
    # principal = strongest peak below 250 Hz
    low=[p for p in pk if fr[p]<250]; p11=max(low,key=lambda p:Xd[p]); f11=fr[p11]
    peaks=[(round(fr[p],1),round(fr[p]/f11,3),round(Xd[p],1)) for p in pk]
    # T60 per main peak via STFT
    nper=16384; fs_,ts,Z=ss.stft(x[on:],sr,nperseg=nper,noverlap=nper-480)
    A=20*np.log10(np.abs(Z)+1e-12)
    def t60(fq):
        i=np.argmin(abs(fs_-fq)); e=A[i]; t0=np.argmax(e[:int(0.5/(480/sr))]+0)
        m=(ts>ts[t0]+0.15)&(ts<ts[t0]+1.8)&(e>e[t0]-50)
        if m.sum()<10: return None
        s=np.polyfit(ts[m],e[m],1)[0]; return round(-60/s,2) if s<0 else None
    # (1,1) pitch glide: early vs late
    sos=ss.butter(2,[f11*0.9,f11*1.1],'bp',fs=sr,output='sos'); y=ss.sosfiltfilt(sos,x[on:on+int(2.5*sr)])
    ph=np.unwrap(np.angle(ss.hilbert(y))); fi=np.diff(ph)*sr/2/np.pi
    k=int(.03*sr); fi=np.convolve(fi,np.ones(k)/k,'same')
    early=np.median(fi[int(.06*sr):int(.12*sr)]); late=np.median(fi[int(1.5*sr):int(2.2*sr)]) if len(fi)>2.2*sr else np.median(fi[-int(.5*sr):])
    a=x[on:on+int(.08*sr)]; S=np.abs(np.fft.rfft(a*np.hanning(len(a)),1<<15)); ff=np.fft.rfftfreq(1<<15,1/sr)
    hf=10*np.log10((S[ff>1000]**2).sum()/(S**2).sum())
    rms=20*np.log10(np.sqrt((x[on:on+int(.5*sr)]**2).mean()))
    midi=69+12*np.log2(f11/440)
    out[name]=dict(f11=round(f11,2),midi=round(midi,2),peaks=peaks,t60_11=t60(f11),t60_21=t60(f11*1.5),t60_31=t60(f11*1.95),
                   glide_cents=round(1200*np.log2(early/late),1),hf_db=round(hf,1),level_db=round(rms,1),dur=round(len(x)/sr,2))
json.dump(out,open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'samples_ref','analysis.json'),'w'),indent=1)
names=['C','C#','D','D#','E','F','F#','G','G#','A','A#','B']
for n,d in out.items():
    m=round(d['midi']); print(f"{n:10s} f11={d['f11']:7.2f} Hz ({names[m%12]}{m//12-1} {100*(d['midi']-m):+.0f}c)  T60(1,1)={d['t60_11']} (2,1)={d['t60_21']} (3,1)={d['t60_31']}  glide={d['glide_cents']:+}c  HF={d['hf_db']}dB  lvl={d['level_db']}dB")
