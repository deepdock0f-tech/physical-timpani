# Joint fit of the air-loading law to three datasets.
#  T: Tronchin et al. 2004, Adams 25" (a=0.3175), measured, ratios to (1,1) only
#  F: Fletcher & Rossing table (as quoted in J. Li 2022 thesis, Table 1): ideal vs kettle frequencies, calculation, 65 cm drum
#  G: Gallardo et al. 2020 "reality" (as tabulated in J. Li 2022, App. E), Adams Renaissance 32" (a=0.4015),
#     ideal frequencies from c = 117.22 m/s (T=3600 N/m, sigma=0.262) -> absolute factors
import numpy as np
from scipy.special import jn_zeros, jv
from scipy.linalg import eigh
from scipy.optimize import least_squares
sigma=0.262; rho=1.2; c=343.0
J={(m,n):jn_zeros(m,n)[-1] for m in range(9) for n in range(1,31)}
T_meas={(0,1):145,(1,1):166,(2,1):248,(0,2):274,(3,1):323,(1,2):344,(4,1):403,(2,2):452,(5,1):470,(0,3):490,(6,1):533,(3,2):543,(1,3):554,(7,1):597,(4,2):624}
F_tab={(0,1):(143,131),(1,1):(228,150),(2,1):(306,227),(3,1):(380,299),(4,1):(452,370),(5,1):(522,434)}
G_ud={(1,1):178.044,(2,1):238.632,(3,1):296.461,(1,2):325.987,(4,1):352.601,(5,1):407.577}
G_re={(1,1):110.452,(2,1):165.581,(3,1):219.538,(1,2):236.305,(4,1):271.299,(5,1):323.727}
def model(a,A,p,kV,scale_a=True):
    """returns factor f_loaded/f_ideal for each mode (same tension)."""
    V=kV*2/3*np.pi*a**3
    mu=lambda m,n: A*(a/0.3175 if scale_a else 1.0)*J[(m,n)]**(-p)
    fac={}
    for m in range(1,9):
        for n in range(1,5): fac[(m,n)]=1/np.sqrt(1+mu(m,n))
    ns=range(1,31); kk=np.array([J[(0,n)]/a for n in ns]); MM=np.array([sigma*(1+mu(0,n)) for n in ns])
    N=np.array([1/np.sqrt(2*np.pi*a*a/2*jv(1,J[(0,n)])**2) for n in ns])
    S=N*2*np.pi*a*jv(1,np.array([J[(0,n)] for n in ns]))/kk
    T=1.0  # factor is independent of T only for m>0; for m=0 use realistic T: c_ideal^2*sigma
    return fac,(kk,MM,S,V)
def factors(a,A,p,kV,Tens,scale_a=True):
    fac,(kk,MM,S,V)=model(a,A,p,kV,scale_a)
    K=np.diag(Tens*kk**2)+rho*c*c/V*np.outer(S,S)
    ev=np.sqrt(eigh(K,np.diag(MM),eigvals_only=True))
    ideal=np.sqrt(Tens/sigma)*kk[:3]
    for i in range(3): fac[(0,i+1)]=ev[i]/ideal[i]
    return fac
cent=lambda x: 1200*np.log2(x)
# tensions: T dataset tuned so f11=166 (computed inside), F: ideal f11=228 at a=0.325, G: 3600 N/m
def res_T(x,sa):
    A,p,kV=x; a=0.3175
    f11u=166/ factors(a,A,p,kV,1000,sa)[(1,1)]  # ideal f11 needed
    Tens=sigma*(2*np.pi*f11u*a/J[(1,1)])**2
    fac=factors(a,A,p,kV,Tens,sa); u=lambda k: J[k]/J[(1,1)]
    return [cent(fac[k]*u(k)/fac[(1,1)]/(T_meas[k]/166)) for k in T_meas if k!=(1,1)]
def res_F(x,sa):
    A,p,kV=x; a=0.325; Tens=sigma*(2*np.pi*228*a/J[(1,1)])**2
    fac=factors(a,A,p,kV,Tens,sa); return [cent(fac[k]/(v[1]/v[0])) for k,v in F_tab.items()]
def res_G(x,sa):
    A,p,kV=x; a=0.4015; fac=factors(a,A,p,kV,3600,sa)
    return [cent(fac[k]/(G_re[k]/G_ud[k])) for k in G_re]
rms=lambda r: np.sqrt(np.mean(np.square(r)))
for sa in [False,True]:
    r=least_squares(lambda x: np.r_[res_T(x,sa),res_F(x,sa),res_G(x,sa)],[6.6,1.37,1.0],bounds=([0,0,0.2],[100,4,5]))
    x=r.x
    print(f"\n=== size scaling {'ON (mu ∝ a)' if sa else 'OFF'}: A={x[0]:.2f} p={x[1]:.3f} V/hemisphere={x[2]:.2f}")
    for nm,f in [('Tronchin 25in (ratios)',res_T),('F&R table 65cm (abs)',res_F),('Gallardo 32in (abs)',res_G)]:
        rr=f(x,sa); print(f"  {nm:24s} RMS {rms(rr):5.0f} cent  max {np.max(np.abs(rr)):4.0f}")
    print("  F&R per mode:", {str(k):round(v) for k,v in zip(F_tab,res_F(x,sa))})
    print("  Gallardo per mode:", {str(k):round(v) for k,v in zip(G_re,res_G(x,sa))})
# previous Tronchin-only parameters evaluated on other datasets
x0=[6.63,1.37,0.066/(2/3*np.pi*0.3175**3)]
print("\nTronchin-only fit, no size scaling, on F:",round(rms(res_F(x0,False))),"cent; on G:",round(rms(res_G(x0,False))),"cent")
