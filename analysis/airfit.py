import numpy as np
from scipy.special import jn_zeros
from scipy.optimize import least_squares
a=0.33; sigma=0.262; rho=1.2
j=np.array([jn_zeros(m,1)[0] for m in range(1,5)])   # (1,1)..(4,1)
target=np.array([1.0,1.5,2.0,2.5])
def ratios(A,p):
    mu=A*j**(-p); f=j/np.sqrt(1+mu); return f/f[0]
A_phys=2*rho*a/sigma
print("ideal ratios", np.round(j/j[0],3))
print("physical (A=%.2f,p=1):"%A_phys, np.round(ratios(A_phys,1),3), " f11 factor", 1/np.sqrt(1+A_phys/j[0]))
r=least_squares(lambda x: ratios(*x)[1:]-target[1:], [3,1], bounds=([0,0],[200,4]))
A,p=r.x; print("fit A=%.3f p=%.3f"%(A,p), np.round(ratios(A,p),3), "f11 factor %.3f"%(1/np.sqrt(1+A/j[0]**p)))
