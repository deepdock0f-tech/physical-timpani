# Fit air-loading model to Tronchin, Buttazzoni & Tarabusi (2004) Table 1 (Adams 25", tuned (1,1)=166 Hz)
import numpy as np
from scipy.special import jn_zeros, jv
from scipy.linalg import eigh
from scipy.optimize import least_squares
meas = {(0,1):145,(1,1):166,(2,1):248,(0,2):274,(3,1):323,(1,2):344,(4,1):403,(2,2):452,
        (5,1):470,(0,3):490,(6,1):533,(3,2):543,(1,3):554,(7,1):597,(4,2):624}
modes=[k for k in meas if k!=(1,1)]
a=0.3175; sigma=0.262; rho=1.2; c=343.0
J={(m,n):jn_zeros(m,n)[-1] for m in range(9) for n in range(1,31)}
def freqs(A,p,V,beta=0.0):
    mu=lambda m,n: A*J[(m,n)]**(-p)*(1+beta*m)
    M=lambda m,n: sigma*(1+mu(m,n))
    k=lambda m,n: J[(m,n)]/a
    w11=2*np.pi*166; T=M(1,1)*w11**2/k(1,1)**2
    f={}
    for (m,n) in meas:
        if m>0: f[(m,n)]=np.sqrt(T*k(m,n)**2/M(m,n))/(2*np.pi)
    # axisymmetric block with kettle air spring
    ns=range(1,31); kk=np.array([k(0,n) for n in ns]); MM=np.array([M(0,n) for n in ns])
    N=np.array([1/np.sqrt(2*np.pi*a*a/2*jv(1,J[(0,n)])**2) for n in ns])
    S=N*2*np.pi*a*jv(1,np.array([J[(0,n)] for n in ns]))/kk
    K=np.diag(T*kk**2)+rho*c*c/V*np.outer(S,S)
    ev=np.sqrt(eigh(K,np.diag(MM),eigvals_only=True))/(2*np.pi)
    for i,n in enumerate([1,2,3]): f[(0,n)]=ev[i]
    return f
def cents(f): return np.array([1200*np.log2(f[k]/f[(1,1)]/(meas[k]/166)) for k in modes])
def report(name,f):
    e=cents(f); print(f"{name}: RMS {np.sqrt((e**2).mean()):.0f} cent, max |{np.abs(e).max():.0f}|")
    return e
rows={}
# A: current prototype law (A=9.895,p=1.327,V=0.14)
rows['current']=report('current law (fit to 2:3:4:5)',freqs(9.895,1.327,0.14))
rows['physical']=report('plane-wave physical (A=2rho a/sigma,p=1,V=0.14)',freqs(2*rho*a/sigma,1.0,0.14))
r=least_squares(lambda x: cents(freqs(*x)), [9.9,1.33,0.14], bounds=([0,0,0.02],[100,4,1.0]))
print("refit A,p,V:",np.round(r.x,3)); rows['refit']=report('refit (A,p,V)',freqs(*r.x))
r2=least_squares(lambda x: cents(freqs(*x)), [*r.x,0.0], bounds=([0,0,0.02,-0.5],[100,4,1.0,2]))
print("refit A,p,V,beta:",np.round(r2.x,3)); rows['refit_m']=report('refit + m-dependence',freqs(*r2.x))
print("\nmode   meas  current  refit  refit_m   (cents error)")
for i,k in enumerate(modes):
    print(f"{str(k):6} {meas[k]/166:5.3f} {rows['current'][i]:7.0f} {rows['refit'][i]:6.0f} {rows['refit_m'][i]:7.0f}")
np.save('fit_params.npy',np.r_[r.x,r2.x])
