! Evaluates one-loop integrals with COLLIER, and beside it with the independent
! quadruple-precision sources of module quad_crosscheck, at points read from
! standard input. gen_collier_reference.py writes the points and turns this
! program's raw numbers into the committed tables; nothing is converted here.
!
! Input, one point per line:
!   N R mu2 p10 p21 p32 p30 p20 p31 m0 m1 m2 m3 ntens (p1 p2 p3 components)
! N = 1..4 propagators, R the highest rank, all six invariants in COLLIER's
! box order whatever N is (unused ones 0), squared masses, and ntens = 1 to add
! the tensor components, for which the offset momenta (E,x,y,z) follow.
!
! Output, per point, records of white-space separated fields:
!   POINT i
!   T b k  T(0,0) T(L,0) T(0,L) Tuv   coefficient k of COLLIER branch b
!                                     (1 COLI, 2 DD) in TN_cll's one-dimensional
!                                     order; the arguments are
!                                     (DeltaUV = DeltaIR1, DeltaIR2)
!   E b err(0:R)                      COLLIER's absolute error estimates
!                                     (A0_cll gives none: 0)
!   F b errflag accflag               COLLIER's flags after the branch's calls
!   X b k  T(0,0) T(L,0) T(0,L)       tensor component k, TNten_cll's order
!   O c2 c1 c0                        OneLOop, scalar integral
!   K c2 c1 c0                        closed form, where one exists
!   V n0 n1 n2 n3 c2 c1 c0            quadruple-precision reduction
!   N n0 n1 n2 n3 c2 c1 c0            the same with every scalar integral moved
!                                     by a relative 1e-16
! Complex numbers are pairs. The step L is printed first, as "STEP L".
program collier_reference
  use collier
  use quad_crosscheck
  implicit none
  ! Small on purpose: at 2**20 COLI's expansions around a small Gram determinant
  ! return pole coefficients that are off by 1e-5 with no flag, though the
  ! result at Delta = 0 is right.
  double precision, parameter :: step = 16d0
  double precision :: mu2, inv(6), m2(0:3), mom(0:3, 3)
  double precision, allocatable :: err(:), err0(:)
  double complex, allocatable :: t(:, :), uv(:, :), x(:, :), xuv(:, :)
  double complex :: cinv(6), cm2(0:3), cmom(0:3, 3)
  complex(qp) :: c(3), v(3, 0:nrank/2, 0:nrank, 0:nrank, 0:nrank)
  real(qp) :: p2(0:3, 0:3), qinv(6)
  integer :: n, r, ntens, ios, id, b, nc, nt, k, ni, pass, n0, n1, n2, n3, ef, af
  character(len=1024) :: line
  character(len=*), parameter :: dfmt = '(*(1x,es25.17e3))', qfmt = '(*(1x,es42.33e4))'
  logical :: known

  call Init_cll(4, nrank, '')
  call SetReqAcc_cll(1d-15)
  call SwitchOffErrStop_cll()
  write (*, '(a,es25.17e3)') 'STEP', step

  id = 0
  do
    read (*, '(a)', iostat=ios) line
    if (ios /= 0) exit
    mom = 0
    read (line, *) n, r, mu2, inv, m2, ntens
    if (ntens == 1) read (line, *) n, r, mu2, inv, m2, ntens, mom
    id = id + 1
    write (*, '(a,1x,i0)') 'POINT', id

    ni = n*(n - 1)/2
    if (n == 3) inv(1:3) = [inv(1), inv(2), inv(5)]
    cinv = inv
    cm2 = m2
    cmom = mom
    call SetMuUV2_cll(mu2)
    call SetMuIR2_cll(mu2)

    do b = 1, 2
      call SetMode_cll(b)
      call InitEvent_cll()
      nc = merge(1, GetNc_cll(n, r), n == 1 .or. r == 0)
      nt = GetNt_cll(r)
      allocate (t(nc, 3), uv(nc, 3), x(nt, 3), xuv(nt, 3), err(0:r), err0(0:r))
      do k = 1, 3
        call SetDeltaUV_cll(merge(step, 0d0, k == 2))
        call SetDeltaIR_cll(merge(step, 0d0, k == 2), merge(step, 0d0, k == 3))
        if (n == 1) then
          call A0_cll(t(1, k), cm2(0))
          uv(1, k) = cm2(0)
          err = 0
        else
          call TN_cll(t(:, k), uv(:, k), cinv(1:ni), cm2(0:n - 1), n, r, err)
        end if
        if (k == 1) err0 = err
        if (ntens == 1) then
          call TNten_cll(x(:, k), xuv(:, k), cmom(0:3, 1:n - 1), cinv(1:ni), cm2(0:n - 1), n, r, err)
        end if
      end do
      do k = 1, nc
        write (*, '(a,2(1x,i0))', advance='no') 'T', b, k
        write (*, dfmt) t(k, :), uv(k, 1)
      end do
      write (*, '(a,1x,i0)', advance='no') 'E', b
      write (*, dfmt) err0
      call GetErrFlag_cll(ef)
      call GetAccFlag_cll(af)
      write (*, '(a,3(1x,i0))') 'F', b, ef, af
      if (ntens == 1) then
        do k = 1, nt
          write (*, '(a,2(1x,i0))', advance='no') 'X', b, k
          write (*, dfmt) x(k, :)
        end do
      end if
      deallocate (t, uv, x, xuv, err, err0)
    end do

    call setup(real(mu2, qp))
    qinv = inv
    call olo_scalar(n, qinv, real(m2, qp), c)
    write (*, '(a)', advance='no') 'O'
    write (*, qfmt) c
    if (n > 1 .and. all(m2(0:n - 1) == 0)) then
      call closed_scalar(n, qinv, c, known)
      if (known) then
        write (*, '(a)', advance='no') 'K'
        write (*, qfmt) c
      end if
    end if
    if (n > 1 .and. r > 0) then
      p2 = 0
      p2(1, 0) = inv(1)
      if (n == 3) then
        p2(2, 1) = inv(2)
        p2(2, 0) = inv(3)
      else if (n == 4) then
        p2(2, 1) = inv(2)
        p2(3, 2) = inv(3)
        p2(3, 0) = inv(4)
        p2(2, 0) = inv(5)
        p2(3, 1) = inv(6)
      end if
      p2 = p2 + transpose(p2)
      do pass = 1, 2
        nudge = merge(0.0_qp, 1e-16_qp, pass == 1)
        call pv(n, p2, real(m2, qp), r, v)
        do n0 = 0, r/2
          do n1 = 0, r - 2*n0
            do n2 = 0, merge(r - 2*n0 - n1, 0, n > 2)
              do n3 = 0, merge(r - 2*n0 - n1 - n2, 0, n > 3)
                write (*, '(a,4(1x,i0))', advance='no') merge('V', 'N', pass == 1), n0, n1, n2, n3
                write (*, qfmt) v(:, n0, n1, n2, n3)
              end do
            end do
          end do
        end do
      end do
    end if
  end do
end program collier_reference
