import numpy as np
from airload_physical import solve, sigma
from scipy.special import jn_zeros
cent=lambda x:1200*np.log2(x)
# F&R 65cm: ideal f01 = 143 -> kettle 131 ; (1,1) ideal 228
a=0.325; T=sigma*(2*np.pi*228*a/jn_zeros(1,1)[0])**2
for kf in [1.03, 2.0, 4.0]:
    for depth_ratio in [None]:
        V=kf*2/3*np.pi*a**3; L=V/(np.pi*a*a)
        f01=solve(a,0,T,L,1)[0][0]
        print(f"kettle V = {kf:.2f} x hemisphere (L={L/a:.2f}a): (0,1) {f01:.1f} Hz vs F&R 131 -> {cent(f01/131):+.0f} cent")
# limiting cases: no interior at all (L huge, open) and exterior only
V=1e3; L=V/(np.pi*a*a); print("no cavity stiffness (very deep):", round(solve(a,0,T,L,1)[0][0],1),"Hz")
