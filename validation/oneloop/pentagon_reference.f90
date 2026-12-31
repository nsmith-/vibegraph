! Evaluates the tensors of massless five-point integrals with COLLIER, at points
! read from standard input. gen_pentagon_reference.py writes the points and turns
! this program's raw numbers into the committed table; nothing is converted here.
!
! Input, one point per line:
!   mu2 p10 p21 p32 p43 p40 p20 p31 p42 p30 p41 (p1 p2 p3 p4 components, E x y z)
!
! Output, per point, records of white-space separated fields:
!   POINT i
!   F b errflag accflag               COLLIER's flags after the branch's calls
!                                     (1 COLI, 2 DD)
!   X b k  T(0,0) T(L,0) T(0,L)       tensor component k up to rank five, in
!                                     TNten_cll's order, the scalar first; the
!                                     arguments are (DeltaUV = DeltaIR1, DeltaIR2)
! Complex numbers are pairs. The step L is printed first, as "STEP L".
program pentagon_reference
  use collier
  implicit none
  integer, parameter :: n = 5, r = 5
  ! As in collier_reference.f90, small on purpose.
  double precision, parameter :: step = 16d0
  double precision :: mu2, inv(10), mom(0:3, 4), err(0:r)
  double complex :: cinv(10), cm2(0:4), cmom(0:3, 4)
  double complex, allocatable :: x(:, :), xuv(:)
  integer :: ios, id, b, k, nt, ef, af

  call Init_cll(n, r, '')
  call SetReqAcc_cll(1d-15)
  call SwitchOffErrStop_cll()
  write (*, '(a,es25.17e3)') 'STEP', step
  nt = GetNt_cll(r)
  allocate (x(nt, 3), xuv(nt))
  cm2 = 0

  id = 0
  do
    read (*, *, iostat=ios) mu2, inv, mom
    if (ios /= 0) exit
    id = id + 1
    write (*, '(a,1x,i0)') 'POINT', id
    cinv = inv
    cmom = mom
    call SetMuUV2_cll(mu2)
    call SetMuIR2_cll(mu2)
    do b = 1, 2
      call SetMode_cll(b)
      call InitEvent_cll()
      do k = 1, 3
        call SetDeltaUV_cll(merge(step, 0d0, k == 2))
        call SetDeltaIR_cll(merge(step, 0d0, k == 2), merge(step, 0d0, k == 3))
        call TNten_cll(x(:, k), xuv, cmom, cinv, cm2, n, r, err)
      end do
      call GetErrFlag_cll(ef)
      call GetAccFlag_cll(af)
      write (*, '(a,3(1x,i0))') 'F', b, ef, af
      do k = 1, nt
        write (*, '(a,2(1x,i0))', advance='no') 'X', b, k
        write (*, '(*(1x,es25.17e3))') x(k, :)
      end do
    end do
  end do
end program pentagon_reference
