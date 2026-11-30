import numpy as np, json
from airload_physical import drum, sigma
d=json.load(open('samples_ref/modes.json'))['modes']
meas={'1':('1_G1_mf',98.14),'2':('2_C2_mf',129.23),'3':('3_F2_mf',175.0),'4':('4_F2_mf2',188.14)}
sizes={'32"':0.406,'29"':0.368,'26"':0.330,'23"':0.292}
cent=lambda x:1200*np.log2(x)
modes=[(1,1),(2,1),(3,1),(4,1),(5,1)]
res={}
for drum_id,(fname,f11) in meas.items():
    m=np.array([d[fname][k][0] for k in ['(2,1)','(3,1)','(4,1)','(5,1)']])
    for sz,a in sizes.items():
        T=sigma*(2*np.pi*f11/0.62*a/3.8317)**2
        for _ in range(2):
            r=drum(a,T,modes=[(1,1)]); T*=(f11/r[(1,1)][0])**2
        r=drum(a,T,modes=modes); pr=np.array([r[(k,1)][0]/r[(1,1)][0] for k in range(2,6)])
        e=cent(pr/m); res[(drum_id,sz)]=(np.sqrt(np.mean(e**2)),e.round(0).tolist(),T)
        print(f"drum {drum_id} @ {f11:.0f} Hz as {sz}: RMS {np.sqrt(np.mean(e**2)):.0f} cent  errors {e.round(0).tolist()}  T={T:.0f} N/m",flush=True)
