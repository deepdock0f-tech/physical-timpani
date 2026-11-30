import numpy as np, scipy.io.wavfile as wf, scipy.signal as ss, glob, json, warnings
warnings.filterwarnings('ignore')
import os, sys
# Reference recordings live OUTSIDE the repo (never commit them). Pass the folder as an argument or TIMPANI_REF_DIR.
REF_DIR = sys.argv[1] if len(sys.argv) > 1 else os.environ.get('TIMPANI_REF_DIR', '')
if not REF_DIR: sys.exit('usage: python3 %s <folder with reference WAVs like 1_G1_mf.wav>' % sys.argv[0])
files=sorted(glob.glob(os.path.join(REF_DIR, '**', '*_[A-G]*_*.wav'), recursive=True), key=lambda f: os.path.basename(f).split('-',1)[-1])
spec={}
for f in files:
    import os; name=os.path.basename(f).split('-',1)[-1][:-4]; sr,x=wf.read(f); x=x.astype(float).mean(1)/32768
    env=np.abs(x); on=max(np.argmax(env>0.2*env.max())-int(.005*sr),0)
    seg=x[on+int(.08*sr):on+int(1.5*sr)]; N=1<<20
    X=np.abs(np.fft.rfft(seg*np.hanning(len(seg)),N)); fr=np.fft.rfftfreq(N,1/sr)
    Xd=20*np.log10(X+1e-12); Xd-=Xd[(fr>40)&(fr<1200)].max()
    spec[name]=(fr,Xd,x,on,sr)
# sympathetic/common peaks: peaks present in >= 10 files within ±0.4 Hz
allpk=[]
for n,(fr,Xd,*_) in spec.items():
    pk,_=ss.find_peaks(np.where((fr>40)&(fr<600),Xd,-200),prominence=6,height=-40); allpk.append(fr[pk])
cand=np.concatenate(allpk); common=[]
for c0 in np.unique(np.round(cand*2)/2):
    cnt=sum(np.any(abs(p-c0)<0.35) for p in allpk)
    if cnt>=12: common.append(c0)
common=sorted(set(common)); print("peaks common to >=12 of 18 files (Hz):",common)
targets={'(2,1)':1.5,'(3,1)':1.96,'(4,1)':2.44,'(5,1)':2.90}
res={}
f11guess={'1_E1':81,'1_G1':98,'2_C2':129.2,'2_D2':None,'3_F2':175,'4_F2':189}
for n,(fr,Xd,x,on,sr) in spec.items():
    key=n[:4]; g=f11guess[key]
    if g is None:  # D2: decide between 149.6/153.6 by harmonic support
        best=None
        for cand in [149.6,153.6]:
            s=sum(Xd[(fr>cand*r*0.98)&(fr<cand*r*1.02)].max() for r in targets.values())
            best=cand if best is None or s>bs else best; bs=max(s,bs) if best!=cand else s
        g=best
    b=(fr>g*0.98)&(fr<g*1.02); f11=fr[b][np.argmax(Xd[b])]
    row={'f11':round(f11,2)}
    for mname,r in targets.items():
        b=(fr>f11*r*0.965)&(fr<f11*r*1.035)
        i=np.argmax(Xd[b]); fp=fr[b][i]; lv=Xd[b][i]
        sym=any(abs(fp-c)<0.8 for c in common)
        row[mname]=(round(fp/f11,4),round(lv,1),sym)
    res[n]=row
for n,r in res.items():
    print(f"{n:9s} f11={r['f11']:7.2f}", "  ".join(f"{k}:{v[0]:.3f}({v[1]:+.0f}dB{' SYM' if v[2] else ''})" for k,v in r.items() if k!='f11'))
json.dump({'common_peaks_hz':common,'modes':res},open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'samples_ref','modes.json'),'w'),indent=1,default=str)
