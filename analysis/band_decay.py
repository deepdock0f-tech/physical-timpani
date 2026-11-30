"""Band levels of the attack and band T60s (50–400 ms) for fit_loss.py: 80–150, 150–300, 300–600, 600–1000, 1000–2500 Hz."""
import numpy as np
from scipy.signal import butter,sosfiltfilt
B=[(80,150),(150,300),(300,600),(600,1000),(1000,2500)]
def bands(y,sr):
    pk=np.abs(y).max(); on=max(0,int(np.argmax(np.abs(y)>0.1*pk))-2); y=y[on:]
    out=[]
    for lo,hi in B:
        h=sosfiltfilt(butter(4,[lo,hi],'band',fs=sr,output='sos'),y[:int(1.2*sr)])
        L0=10*np.log10(np.mean(h[:int(0.03*sr)]**2)+1e-30)-20*np.log10(pk)
        t=np.arange(len(h))/sr; env=10*np.log10(np.convolve(h**2,np.ones(480)/480,'same')+1e-30)
        m=(t>0.05)&(t<0.4); sl=np.polyfit(t[m],env[m],1)[0]
        out.append((L0,-60/sl if sl<0 else 99))
    return out
