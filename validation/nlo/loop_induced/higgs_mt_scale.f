      double precision function user_dynamical_scale(P)
c     The transverse mass of the Higgs, sqrt(mH**2 + pT(H)**2). It is the
c     first outgoing leg of p p > h j in every subprocess.
      implicit none
      include 'nexternal.inc'
      double precision P(0:3, nexternal)
      user_dynamical_scale = dsqrt((P(0,3)+P(3,3))*(P(0,3)-P(3,3)))
      return
      end
