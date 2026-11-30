import numpy as np, scipy.io.wavfile as wf, scipy.signal as ss, matplotlib
matplotlib.use('Agg'); import matplotlib.pyplot as plt, json
plt.rcParams.update({'font.size':10,'axes.spines.top':False,'axes.spines.right':False})
O='../out/'
def load(n,d=O):
    sr,x=wf.read(d+n+'.wav'); return sr,x[:,0].astype(float)/2**31
def env(x,sr,w=0.02):
    k=int(w*sr); e=np.sqrt(np.convolve(x**2,np.ones(k)/k,'same')); return np.arange(len(x))/sr,20*np.log10(e+1e-12)
res={}
# Fig 1: mallet spectra (first 80 ms), mf
fig,ax=plt.subplots(1,2,figsize=(10,3.6))
for m,c in zip(['soft','medium','hard','wood'],['#7aa6c2','#3d7ea6','#1b3a57','#b5651d']):
    sr,x=load(f'single_{m}_mf'); a=x[100:100+int(.08*sr)]
    S=np.abs(np.fft.rfft(a*np.hanning(len(a)),1<<15)); f=np.fft.rfftfreq(1<<15,1/sr)
    Sd=20*np.log10(ss.savgol_filter(S,61,2).clip(1e-9)); ax[0].semilogx(f[1:],Sd[1:]-Sd.max(),c=c,label=m,lw=1.2)
ax[0].set_xlim(40,8000); ax[0].set_ylim(-90,3); ax[0].set_xlabel('Hz'); ax[0].set_ylabel('dB'); ax[0].set_title('Attack spectrum by mallet (mf, first 80 ms)'); ax[0].legend(frameon=False)
for d,c in zip(['pp','mf','ff'],['#9bbbd4','#3d7ea6','#1b3a57']):
    sr,x=load(f'single_medium_{d}'); a=x[100:100+int(.08*sr)]
    S=np.abs(np.fft.rfft(a*np.hanning(len(a)),1<<15)); f=np.fft.rfftfreq(1<<15,1/sr)
    Sd=20*np.log10(ss.savgol_filter(S,61,2).clip(1e-9)); ax[1].semilogx(f[1:],Sd[1:],c=c,label=d,lw=1.2)
ax[1].set_xlim(40,8000); ax[1].set_xlabel('Hz'); ax[1].set_title('Medium mallet pp / mf / ff (absolute level)'); ax[1].legend(frameon=False)
top=max(l.get_ydata().max() for l in ax[1].lines); ax[1].set_ylim(top-100,top+3)
plt.tight_layout(); plt.savefig('fig_mallets.png',dpi=150)
# Fig 2: gliss pitch track + pitch glide ff
def track(name,fc,bw,d=O,lo=None,hi=None):
    sr,x=load(name,d); b,a=ss.butter(2,[(lo or fc-bw)/(sr/2),(hi or fc+bw)/(sr/2)],'band'); y=ss.filtfilt(b,a,x)
    ph=np.unwrap(np.angle(ss.hilbert(y))); fi=np.diff(ph)*sr/(2*np.pi); k=int(.02*sr)
    fi=np.convolve(fi,np.ones(k)/k,'same'); return np.arange(len(fi))/sr,fi
fig,ax=plt.subplots(1,2,figsize=(10,3.4))
t,fi=track('gliss_down_up',0,0,lo=70,hi=135); m=(t>0.05)&(t<4.8)
ax[0].plot(t[m],fi[m],c='#1b3a57',lw=1.2); ax[0].set_xlabel('s'); ax[0].set_ylabel('Hz'); ax[0].set_title('(1,1) frequency during pedal glissando A2→E2→B♭2')
for y,l in [(110,'A2'),(82.41,'E2'),(116.54,'B♭2')]: ax[0].axhline(y,c='#bbb',lw=.6,ls='--'); ax[0].text(4.85,y,l,va='center',fontsize=8)
for n,c,l in [('single_hard_ff','#b5651d','ff (nonlinear)'),('single_hard_pp','#3d7ea6','pp'),('single_hard_ff_linear','#999','ff (linear model)')]:
    t,fi=track(n,110,12); m=(t>0.03)&(t<2.5); ax[1].plot(t[m],1200*np.log2(fi[m]/110),c=c,label=l,lw=1.2)
ax[1].set_xlabel('s'); ax[1].set_ylabel('cents re 110 Hz'); ax[1].set_title('Tension-modulation pitch glide, hard mallet'); ax[1].legend(frameon=False)
plt.tight_layout(); plt.savefig('fig_pitch.png',dpi=150)
# gliss accuracy
t,fi=track('gliss_down_up',0,0,lo=70,hi=135)
res['gliss']={str(tt):round(float(np.median(fi[(t>tt-.02)&(t<tt+.02)])),2) for tt in [0.5,2.2,3.6,4.5]}
# Fig 3: mutes envelopes
fig,ax=plt.subplots(1,2,figsize=(10,3.4))
for n,c,l in [('mute_cloth_0.0','#1b3a57','no cloth'),('mute_cloth_0.5','#3d7ea6','cloth 0.5'),('mute_cloth_1.0','#9bbbd4','cloth 1.0')]:
    sr,x=load(n); t,e=env(x,sr); ax[0].plot(t,e,c=c,label=l,lw=1)
ax[0].set_ylim(-110,-10); ax[0].set_xlabel('s'); ax[0].set_ylabel('dB'); ax[0].set_title('Cloth mute: RMS envelope'); ax[0].legend(frameon=False)
for n,c,l in [('single_medium_mf','#999','no mute'),('mute_hand_light','#3d7ea6','hand 0.15 at 1 s'),('mute_hand','#1b3a57','hand 1.0 at 1 s')]:
    sr,x=load(n); t,e=env(x,sr); m=t<3; ax[1].plot(t[m],e[m],c=c,label=l,lw=1)
ax[1].set_ylim(-140,-10); ax[1].set_xlabel('s'); ax[1].set_title('Hand mute: RMS envelope'); ax[1].legend(frameon=False)
plt.tight_layout(); plt.savefig('fig_mutes.png',dpi=150)
# cloth partial shifts
for n in ['mute_cloth_0.0','mute_cloth_0.5','mute_cloth_1.0']:
    sr,x=load(n); seg=x[int(.2*sr):int(1.2*sr)]; N=1<<19
    X=np.abs(np.fft.rfft(seg*np.hanning(len(seg)),N)); f=np.fft.rfftfreq(N,1/sr)
    out=[]
    for fc in [110,165,220,275]:
        b=(f>fc*0.9)&(f<fc*1.06); out.append(round(float(f[b][np.argmax(X[b])]),1))
    sr,x=load(n); t,e=env(x,sr); i0=np.argmax(e); i1=i0+np.argmax(e[i0:]<e[i0]-40)
    res[n]={'peaks':out,'t_minus40dB_s':round(float(t[i1]-t[i0]),2)}
for n in ['mute_hand','mute_hand_light']:
    sr,x=load(n); t,e=env(x,sr); i0=int(1.0*sr); j=i0+np.argmax(e[i0:]<e[i0]-40); res[n]={'t_minus40dB_after_touch_s':round(float(t[j]-1.0),3)}
json.dump(res,open('results2.json','w'),indent=1); print(json.dumps(res,indent=1))
