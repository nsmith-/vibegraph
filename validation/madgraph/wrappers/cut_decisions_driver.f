      program cut_decisions
c**********************************************************************
c     Accept or reject given momenta with MadEvent's own cuts.
c
c     Linked in place of driver.o, with the rest of a MadEvent process
c     directory unchanged, so the decision is that of setcuts.f and
c     cuts.f compiled from the run card. Reads from standard input
c
c         number of points
c         then per point and final-state leg:  px py pz
c
c     and prints `DECISION <index> <T|F>` per point. Energies are
c     sqrt(m**2+p**2) on the masses of pmass.inc, the incoming partons
c     carry half the energy each along +z and -z, and the partonic frame
c     is the laboratory (cm_rap = 0). Prints `LEG` lines with each leg's
c     PDG code, mass and the class flags setcuts.f gave it.
c**********************************************************************
      implicit none
      include 'genps.inc'
      include 'maxconfigs.inc'
      include 'nexternal.inc'
      include 'vector.inc'
      include 'run.inc'
      include 'maxamps.inc'
      include 'coupl.inc'
      double precision zero
      parameter (zero=0d0)
      integer idup(nexternal,maxproc,maxsproc)
      integer mothup(2,nexternal)
      integer icolup(2,nexternal,maxflow,maxsproc)
      include 'leshouche.inc'

      character*30 param_card_name
      common/to_param_card_name/param_card_name
      double precision pmass(nexternal)
      common/to_mass/  pmass
      integer            mapconfig(0:lmaxconfigs), this_config
      common/to_mconfigs/mapconfig, this_config
      logical cutsdone,cutspassed
      common/to_cutsdone/cutsdone,cutspassed
      double precision cm_rap
      logical set_cm_rap
      common/to_cm_rap/set_cm_rap,cm_rap
      logical  is_a_j(nexternal),is_a_l(nexternal)
      logical  is_a_b(nexternal),is_a_a(nexternal),is_a_onium(nexternal)
      logical  is_a_nu(nexternal),is_heavy(nexternal)
      logical  do_cuts(nexternal)
      common /to_specisa/is_a_j,is_a_a,is_a_l,is_a_b,is_a_nu,is_heavy,
     & is_a_onium, do_cuts

      double precision p(0:3,nexternal),etot
      integer i,j,n,npoints
      logical passcuts,ok
      external passcuts

      param_card_name = 'param_card.dat'
      call setrun
      call setpara(param_card_name)
      include 'pmass.inc'
      call setcuts
      this_config = 1
      set_cm_rap = .true.
      cm_rap = 0d0
      do i=nincoming+1,nexternal
         write(*,'(a,i3,i10,e24.16,6l2)') 'LEG',i,idup(i,1,1),pmass(i),
     &        is_a_j(i),is_a_b(i),is_a_a(i),is_a_l(i),is_a_nu(i),
     &        do_cuts(i)
      enddo

      read(*,*) npoints
      do n=1,npoints
         etot = 0d0
         do i=nincoming+1,nexternal
            read(*,*) (p(j,i),j=1,3)
            p(0,i) = dsqrt(pmass(i)**2+p(1,i)**2+p(2,i)**2+p(3,i)**2)
            etot = etot+p(0,i)
         enddo
         do i=1,2
            p(0,i) = etot/2d0
            p(1,i) = 0d0
            p(2,i) = 0d0
            p(3,i) = (3-2*i)*etot/2d0
         enddo
         cutsdone = .false.
         cutspassed = .false.
         ok = passcuts(p,1)
         write(*,'(a,i8,l2)') 'DECISION',n,ok
      enddo
      end
