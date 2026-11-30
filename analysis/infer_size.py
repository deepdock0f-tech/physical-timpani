import numpy as np, json
from scipy.special import jn_zeros
from scipy.optimize import minimize_scalar
d=json.load(open('samples_ref/modes.json'))['modes']
J={(m,1):jn_zeros(m,1)[0] for m in range(1,6)}
def ratios(a,A=6.27,p=1.209):
    mu=lambda m: A*(a/0.3175)*J[(m,1)]**(-p)
    return np.array([J[(m,1)]/J[(1,1)]*np.sqrt((1+mu(1))/(1+mu(m))) for m in range(2,6)])
sizes={'32"':0.406,'29"':0.368,'26"':0.330,'23"':0.292}
print("model ratios by size:",{k:np.round(ratios(a),3).tolist() for k,a in sizes.items()})
groups={}
for n,r in d.items():
    groups.setdefault(n[0],[]).append(n)
for g,names in sorted(groups.items()):
    meas=[]
    for n in names:
        if n.startswith('2_D2') and not n.endswith('_f'): continue   # ambiguous (1,1) doublet
        meas.append([d[n][k][0] for k in ['(2,1)','(3,1)','(4,1)','(5,1)']])
    m=np.mean(meas,0)
    cost=lambda a: np.sum((1200*np.log2(ratios(a)/m))**2)
    a=minimize_scalar(cost,bounds=(0.15,0.8),method='bounded').x
    rms=np.sqrt(cost(a)/4)
    print(f"drum {g}: measured {np.round(m,3)} -> radius a={a:.3f} m (≈{2*a/0.0254:.1f} in), fit RMS {rms:.0f} cent; pitches {[d[n]['f11'] for n in names]}")
