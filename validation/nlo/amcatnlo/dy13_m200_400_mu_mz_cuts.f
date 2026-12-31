c Upper edge of the lepton-pair mass window, 400 GeV. The run card carries
c the lower edge, 200 GeV, as mll_sf; it has no field for an upper one.
c The cut reads the leptons only, so it is infrared safe.
      logical function dummy_cuts(p,istatus,ipdg)
      implicit none
      include 'nexternal.inc'
      integer istatus(nexternal)
      integer ipdg(nexternal)
      double precision p(0:4,nexternal)
      double precision invm2_04
      external invm2_04
      integer i,j
      dummy_cuts=.true.
      do i=1,nexternal
         if (istatus(i).ne.1 .or. ipdg(i).ne.-11) cycle
         do j=1,nexternal
            if (istatus(j).ne.1 .or. ipdg(j).ne.11) cycle
            if (invm2_04(p(0,i),p(0,j),1d0).gt.400d0**2) then
               dummy_cuts=.false.
               return
            endif
         enddo
      enddo
      return
      end
