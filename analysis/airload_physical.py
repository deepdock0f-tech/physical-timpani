"""
Physical air-loading model (no fitted air parameters).
 Membrane: sigma*w_tt = T*lap(w) - p_ext + p_int,  modes R_i(r)cos(m th), R_i = N J_m(j_i r/a)
 Exterior: baffled half-space, Rayleigh/King integral in Hankel space
     M_ext_ij(k) = rho*Lam*∫_0^∞ Ri^(κ)Rj^(κ) ds, κ=sqrt(k²+s²)      (reactive, mass-like)
     R_ext_ij(k) = rho*w*Lam*∫_0^k Ri^(κ)Rj^(κ) ds, κ=sqrt(k²-s²)  (radiation resistance)
 Interior: rigid cylinder radius a, depth L (volume = kettle volume), duct modes psi_s=J_m(alpha_s r/a), J_m'(alpha_s)=0
     M_int_ij(k) = rho*Lam*Σ_s B_is B_js/N_s * G_s(k),  G_s = coth(γL)/γ (γ=sqrt(κs²-k²)) or -cot(βL)/β (β=sqrt(k²-κs²))
 Frequency-dependent -> solve per m by fixed-point iteration on ω for each tracked mode.
"""
import numpy as np
from scipy.special import jv, jvp, jn_zeros, jnp_zeros
from scipy.linalg import eigh
rho=1.2; c=343.0; sigma=0.262
NB=14   # membrane radial modes per m
def setup(a,m,L):
    j=jn_zeros(m,NB); Lam=2*np.pi if m==0 else np.pi
    N=1/np.sqrt(Lam*a*a/2*jv(m+1,j)**2)
    x,wq=np.polynomial.legendre.leggauss(400); r=(x+1)/2*a; wr=wq*a/2
    R=N[:,None]*jv(m,np.outer(j/a,r))                     # NB x nr
    # interior duct modes
    al=jnp_zeros(m,40) if m>0 else np.r_[0.0,jnp_zeros(0,39)]
    psi=jv(m,np.outer(al/a,r)); Ns=(psi**2*r*wr).sum(1); B=(R*r*wr)@psi.T  # NB x ns
    return dict(a=a,m=m,L=L,j=j,Lam=Lam,R=R,r=r,wr=wr,al=al,B=B,Ns=Ns)
def hankel(S,kap):  # R^_i(κ) for array κ
    return (S['R']*S['r']*S['wr'])@jv(S['m'],np.outer(S['r'],kap))
def air_mass(S,k):
    a=S['a']; Lam=S['Lam']
    s=np.linspace(0,250/a,3000); ds=s[1]-s[0]; w=np.full_like(s,ds); w[0]=w[-1]=ds/2
    H=hankel(S,np.sqrt(k*k+s*s)); Mext=rho*Lam*(H*w)@H.T
    tail=rho*Lam*0  # tail beyond 250/a negligible (R^ ~ κ^-1.5)
    if k>0:
        t=np.linspace(0,k,400); wt=np.full_like(t,t[1]-t[0]); wt[0]=wt[-1]=wt[0]/2
        Hr=hankel(S,np.sqrt(np.maximum(k*k-t*t,0))); Rres=rho*Lam*(Hr*wt)@Hr.T   # times ω later
    else: Rres=np.zeros_like(Mext)
    ks=S['al']/a; G=np.empty_like(ks); L=S['L']
    for i,kk in enumerate(ks):
        if kk>k: g=np.sqrt(kk*kk-k*k); G[i]=1/(np.tanh(g*L)*g)
        else:
            b=np.sqrt(k*k-kk*kk); G[i]=-1/(np.tan(b*L)*b) if b>0 else -1e12
    Gp=np.where(G>0,G,0.0); Gn=np.where(G<0,G,0.0)
    Mint=rho*Lam*(S['B']*(Gp/S['Ns']))@S['B'].T
    Mneg=rho*Lam*(S['B']*(Gn/S['Ns']))@S['B'].T   # negative 'mass' = stiffness-like (cavity spring)
    return Mext+Mint, Rres, Mneg
def solve(a,m,T,L,nmodes=4,iters=12):
    S=setup(a,m,L); K=np.diag(T*(S['j']/a)**2)
    out=[]
    for n in range(nmodes):
        w=np.sqrt(T/sigma)*S['j'][n]/a*0.75
        for _ in range(iters):
            Ma,Rr,Mn=air_mass(S,w/c); M=sigma*np.eye(NB)+Ma
            ev,V=eigh(K-w*w*Mn,M); idx=np.argsort(ev); ev=ev[idx]; V=V[:,idx]
            w_new=np.sqrt(max(ev[n],1e-9))
            if abs(w_new-w)<1e-6*w: w=w_new; break
            w=0.5*w+0.5*w_new
        v=V[:,n]; gam=w*(v@Rr@v)/(2*(v@M@v))
        out.append((w/(2*np.pi),gam))
    return out
def drum(a,T,kettle_factor=2.0,modes=((0,1),(1,1),(2,1),(0,2),(3,1),(1,2),(4,1),(2,2),(5,1),(0,3),(6,1),(3,2),(1,3),(7,1),(4,2))):
    V=kettle_factor*2/3*np.pi*a**3; L=V/(np.pi*a*a)
    res={}
    for m in sorted(set(mm for mm,_ in modes)):
        nmax=max(n for mm,n in modes if mm==m); sol=solve(a,m,T,L,nmax)
        for n in range(1,nmax+1): res[(m,n)]=sol[n-1]
    return res
if __name__=="__main__":
    import json
    cent=lambda x:1200*np.log2(x)
    T_meas={(0,1):145,(1,1):166,(2,1):248,(0,2):274,(3,1):323,(1,2):344,(4,1):403,(2,2):452,(5,1):470,(0,3):490,(6,1):533,(3,2):543,(1,3):554,(7,1):597,(4,2):624}
    F_tab={(0,1):(143,131),(1,1):(228,150),(2,1):(306,227),(3,1):(380,299),(4,1):(452,370),(5,1):(522,434)}
    G_ud={(1,1):178.044,(2,1):238.632,(3,1):296.461,(1,2):325.987,(4,1):352.601,(5,1):407.577}
    G_re={(1,1):110.452,(2,1):165.581,(3,1):219.538,(1,2):236.305,(4,1):271.299,(5,1):323.727}
    out={}
    # Tronchin: find T s.t. f11=166 (two passes)
    a=0.3175; T=2000.0
    for _ in range(3):
        r=drum(a,T,modes=[(1,1)]); T*= (166/r[(1,1)][0])**2
    r=drum(a,T); e=[cent(r[k][0]/r[(1,1)][0]/(v/166)) for k,v in T_meas.items() if k!=(1,1)]
    print(f"Tronchin 25in (ratios): RMS {np.sqrt(np.mean(np.square(e))):.0f} cent, T={T:.0f} N/m")
    for k,ee in zip([k for k in T_meas if k!=(1,1)],e): print(f"   {k}: {ee:+.0f}   T60_rad={6.91/r[k][1] if r[k][1]>0 else float('inf'):.2f}s")
    out['T']={str(k):round(x,1) for k,x in zip([k for k in T_meas if k!=(1,1)],e)}
    print(f"   (1,1) radiation T60 = {6.91/r[(1,1)][1]:.2f} s, (0,1) = {6.91/r[(0,1)][1]:.2f} s")
    # F&R: ideal f11 = 228 at a=0.325
    a=0.325; T=sigma*(2*np.pi*228*a/jn_zeros(1,1)[0])**2
    r=drum(a,T,modes=list(F_tab)); e=[cent(r[k][0]/v[1]) for k,v in F_tab.items()]
    print(f"F&R table 65cm (abs):  RMS {np.sqrt(np.mean(np.square(e))):.0f} cent", {str(k):round(x) for k,x in zip(F_tab,e)})
    # Gallardo 32in, T=3600
    a=0.4015; r=drum(a,3600.0,modes=list(G_re)); e=[cent(r[k][0]/v) for k,v in G_re.items()]
    print(f"Gallardo 32in (abs):   RMS {np.sqrt(np.mean(np.square(e))):.0f} cent", {str(k):round(x) for k,x in zip(G_re,e)})
