c     How far one to eight ulps on ebi(0) move get_betaz's rapidity at
c     small x1 (1e-6 to 1e-5, x2 = 0.31, 6500 GeV proton beams).
      program scan
      implicit none
      double precision get_betaz, ebeam, m, x1, x2, p01, b0, b1, y0, y1, dmax
      double precision ebi(0:3), ebo(0:3), ebi1(0:3), e
      integer i, k
      ebeam = 6500d0
      m = 0.938d0
      x2 = 0.31339d0
      do i = 0, 20
        x1 = 1d-6 * 10d0 ** (dble(i) / 20d0)
        p01 = dsqrt(x1 * x2 * 4d0 * ebeam**2) / 2d0
        ebi(0) = p01 / x1
        ebi(1) = 0d0
        ebi(2) = 0d0
        ebi(3) = dsqrt(ebi(0)**2 - m**2)
        ebo(0) = ebeam
        ebo(1) = 0d0
        ebo(2) = 0d0
        ebo(3) = dsqrt(ebo(0)**2 - m**2)
        b0 = get_betaz(ebi, ebo)
        y0 = 0.5d0 * log((1d0 + b0) / (1d0 - b0))
        dmax = 0d0
        e = ebi(0)
        do k = 1, 8
          e = nearest(e, 1d0)
          ebi1 = ebi
          ebi1(0) = e
          ebi1(3) = dsqrt(e**2 - m**2)
          b1 = get_betaz(ebi1, ebo)
          y1 = 0.5d0 * log((1d0 + b1) / (1d0 - b1))
          dmax = max(dmax, abs(y1 - y0))
        enddo
        write (*, '(a,es10.3,a,f7.3,a,es10.3)') ' x1 ', x1, '  y ', y0,
     &    '  max |dy| over 1..8 ulps ', dmax
      enddo
      end
