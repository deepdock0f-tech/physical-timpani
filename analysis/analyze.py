import numpy as np, scipy.io.wavfile as wf, scipy.signal as ss, json, sys
O='../out/'
def load(n,d=O):
    sr,x=wf.read(d+n+'.wav'); x=x.astype(np.float64)/2**31; return sr,x[:,0]
res={}
# 1) partials of medium mf (0.3-1.3 s), peaks
sr,x=load('single_medium_mf'); seg=x[int(.3*sr):int(1.8*sr)]
N=1<<19; X=np.abs(np.fft.rfft(seg*np.hanning(len(seg)),N)); f=np.fft.rfftfreq(N,1/sr)
band=(f>30)&(f<600); pk,_=ss.find_peaks(20*np.log10(X+1e-20)*band, prominence=6)
pk=pk[np.argsort(X[pk])[::-1][:10]]; pk=np.sort(pk)
Xd=20*np.log10(X/X.max())
res['partials']=[(round(f[p],1),round(Xd[p],1)) for p in pk]
# 2) decay (T60) of main partials from STFT
fs,ts,Z=ss.stft(x,sr,nperseg=8192,noverlap=8192-480)
A=np.abs(Z)
def t60(freq):
    i=np.argmin(abs(fs-freq)); e=20*np.log10(A[i]+1e-20); t0=np.argmax(e)
    tt=ts[t0:]; ee=e[t0:]; m=(tt-tt[0]>0.1)&(tt-tt[0]<1.5)
    s=np.polyfit(tt[m],ee[m],1)[0]; return round(-60/s,2)
res['t60']={str(fr):t60(fr) for fr,_ in res['partials'][:8]}
# 3) mallet brightness: spectral centroid in first 80 ms & level
br={}
for m in ['soft','medium','hard','wood']:
    for d in ['pp','mf','ff']:
        sr,x=load(f'single_{m}_{d}'); a=x[100:100+int(.08*sr)]
        S=np.abs(np.fft.rfft(a*np.hanning(len(a)),1<<15)); ff=np.fft.rfftfreq(1<<15,1/sr)
        cen=(S**2*ff).sum()/(S**2).sum()
        hf=10*np.log10((S[ff>1000]**2).sum()/(S**2).sum())
        lvl=20*np.log10(np.sqrt((x[:int(.5*sr)]**2).mean()))
        br[f'{m}_{d}']=dict(centroid_hz=round(cen),hf_above_1k_db=round(hf,1),level_db=round(lvl,1))
res['mallets']=br
# 4) pitch glide of (1,1): instantaneous freq via bandpass + hilbert
def track(name,fc=110,bw=12,d=O):
    sr,x=load(name,d); b,a=ss.butter(2,[(fc-bw)/(sr/2),(fc+bw)/(sr/2)],'band'); y=ss.filtfilt(b,a,x)
    h=ss.hilbert(y); ph=np.unwrap(np.angle(h)); fi=np.diff(ph)*sr/(2*np.pi)
    k=int(.01*sr); fi=np.convolve(fi,np.ones(k)/k,'same'); t=np.arange(len(fi))/sr
    return t,fi
g={}
for n in ['single_hard_ff','single_hard_ff_linear','single_hard_pp']:
    t,fi=track(n); g[n]={str(tt):round(float(np.median(fi[(t>tt-.01)&(t<tt+.01)])),2) for tt in [0.05,0.1,0.2,0.4,0.8,1.5,3.0]}
res['glide_11']=g
json.dump(res,open('results.json','w'),indent=1,ensure_ascii=False)
print(json.dumps(res,indent=1))
