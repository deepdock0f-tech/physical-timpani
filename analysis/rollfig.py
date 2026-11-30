import numpy as np, scipy.io.wavfile as wf, matplotlib, scipy.signal as ss
matplotlib.use('Agg'); import matplotlib.pyplot as plt
plt.rcParams.update({'font.size':10,'axes.spines.top':False,'axes.spines.right':False})
def load(p):
    sr,x=wf.read(p); return sr,x[:,0].astype(float)/2**31
fig,ax=plt.subplots(1,2,figsize=(10,3.4),sharey=True)
for a,(d,sfx,title) in zip(ax,[('../out/','','Nonlinear model'),('../out_lin/','_linear','Linear model (contact interaction only)')]):
    for n,c,l in [('roll_superposed_isolated','#b5651d','isolated strokes summed (sample-like)'),('roll_physical','#1b3a57','one membrane, state kept (physical)')]:
        sr,x=load(d+n+sfx+'.wav'); k=int(.05*sr); e=20*np.log10(np.sqrt(np.convolve(x**2,np.ones(k)/k,'same'))+1e-12)
        a.plot(np.arange(len(x))/sr,e,c=c,lw=1,label=l)
    a.set_title(title); a.set_xlabel('s'); a.set_ylim(-75,0)
ax[0].set_ylabel('dB (50 ms RMS)'); ax[0].legend(frameon=False,fontsize=8,loc='lower center')
plt.tight_layout(); plt.savefig('fig_roll.png',dpi=150)
