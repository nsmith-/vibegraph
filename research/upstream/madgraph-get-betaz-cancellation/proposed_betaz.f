      double precision function proposed_betaz(pin, pout)
c     The z-boost taking pin to pout, both along the beam axis with one mass m:
c     get_betaz's main branch, (pin(3)*pout(0) - pout(3)*pin(0)) / (pin(0)*pout(0)
c     - pin(3)*pout(3)), rationalised. With E = pin(0), p = pin(3), F = pout(0),
c     q = pout(3) and p**2 = E**2 - m**2, q**2 = F**2 - m**2:
c       E*F - p*q = m**2 (E**2 + F**2 - m**2) / (E*F + p*q)
c       p*F - q*E = m**2 (E**2 - F**2)        / (p*F + q*E)
c     so the m**2 in front cancels and neither difference is formed. m**2 is
c     needed only beside E**2 + F**2, where its own rounding does not matter.
c     At m = 0 this is get_betaz's massless branch, (E**2 - F**2)/(E**2 + F**2).
      implicit none
      double precision pin(0:3), pout(0:3)
      double precision m2
      m2 = (pin(0) - pin(3)) * (pin(0) + pin(3))
      proposed_betaz = (pin(0)**2 - pout(0)**2)
     &     * (pin(0)*pout(0) + pin(3)*pout(3))
     &     / ((pin(3)*pout(0) + pout(3)*pin(0))
     &        * (pin(0)**2 + pout(0)**2 - m2))
      return
      end
