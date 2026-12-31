! Quadruple-precision one-loop integrals, independent of COLLIER.
!
! Every value is the three Laurent coefficients (eps**-2, eps**-1, eps**0) of
!   mu^(2 eps) / (i pi^(D/2) r_Gamma) * Int d^D q  q..q / (D_0 ... D_(N-1)),
!   D = 4 - 2 eps,  r_Gamma = Gamma(1-eps)^2 Gamma(1+eps) / Gamma(1-2 eps),
! with one eps for ultraviolet and infrared poles, so a scaleless integral is
! zero. Three sources, in order of independence:
!   * olo_scalar: OneLOop's quadruple-precision scalar integrals;
!   * closed_scalar: the closed forms of Ellis and Zanderighi, arXiv:0712.1851,
!     for massless internal lines, continued by p^2 -> p^2 + i0 with their
!     section 2.2;
!   * pv: Passarino-Veltman reduction in D dimensions on top of olo_scalar.
module quad_crosscheck
  use avh_olo_qp, only: olo_kind, olo_a0, olo_b0, olo_c0, olo_d0, olo_scale_prec, &
                        olo_unit, olo_onshell
  implicit none
  private
  integer, parameter, public :: qp = selected_real_kind(30)
  integer, parameter, public :: nrank = 4
  real(qp), parameter, public :: pi = 3.14159265358979323846264338327950288419716939937510_qp
  public :: setup, olo_scalar, closed_scalar, pv

  real(qp) :: mu2
  ! Relative change pv applies to every scalar integral it is given, with
  ! alternating signs: a probe of how far the reduction amplifies their error.
  real(qp), public :: nudge = 0

contains

  subroutine setup(scale2)
    real(qp), intent(in) :: scale2
    logical, save :: first = .true.
    mu2 = scale2
    if (first) then
      call olo_unit(0, 'warning')
      call olo_unit(0, 'error')
      ! Arguments are exact: nothing non-zero may be treated as on shell.
      call olo_onshell(0d0)
      first = .false.
    end if
    call olo_scale_prec(sqrt(mu2))
  end subroutine setup

  ! `inv` in COLLIER's order: B (p10); C (p10,p21,p20); D (p10,p21,p32,p30,p20,p31).
  ! c(1:3) are the coefficients of eps**-2, eps**-1, eps**0.
  subroutine olo_scalar(n, inv, m2, c)
    integer, intent(in) :: n
    real(qp), intent(in) :: inv(:), m2(0:)
    complex(qp), intent(out) :: c(3)
    complex(qp) :: r(0:2)
    r = 0
    select case (n)
    case (1)
      call olo_a0(r, m2(0))
    case (2)
      call olo_b0(r, inv(1), m2(0), m2(1))
    case (3)
      call olo_c0(r, inv(1), inv(2), inv(3), m2(0), m2(1), m2(2))
    case (4)
      call olo_d0(r, inv(1), inv(2), inv(3), inv(4), inv(5), inv(6), &
                  m2(0), m2(1), m2(2), m2(3))
    end select
    c = [r(2), r(1), r(0)]
  end subroutine olo_scalar

  ! ---------------------------------------------------------------- closed forms

  ! ln((-x - i0)/mu^2)
  function lneg(x) result(l)
    real(qp), intent(in) :: x
    complex(qp) :: l
    l = cmplx(log(abs(x)/mu2), merge(-pi, 0.0_qp, x > 0), qp)
  end function lneg

  ! (e^l)^(-eps) / eps^2 as a Laurent series.
  function dpole(l) result(c)
    complex(qp), intent(in) :: l
    complex(qp) :: c(3)
    c = [cmplx(1, 0, qp), -l, l*l/2]
  end function dpole

  recursive function li2(x) result(v)
    real(qp), intent(in) :: x
    real(qp) :: v, p
    integer :: k
    if (x == 1) then
      v = pi*pi/6
    else if (x > 0.5_qp) then
      v = pi*pi/6 - log(x)*log(1 - x) - li2(1 - x)
    else if (x < -0.5_qp) then
      v = -li2(x/(x - 1)) - log(1 - x)**2/2
    else
      v = 0
      p = 1
      do k = 1, 130
        p = p*x
        v = v + p/(real(k, qp)*k)
      end do
    end if
  end function li2

  ! Li2(1 - r) for r = exp(l) on the sheet that l selects; r is its real value.
  recursive function li2_1m(r, l) result(v)
    real(qp), intent(in) :: r
    complex(qp), intent(in) :: l
    complex(qp) :: v
    if (r == 1) then
      v = 0
    else if (abs(r) <= 1) then
      v = pi*pi/6 - li2(r) - log(1 - r)*l
    else
      v = -li2_1m(1/r, -l) - l*l/2
    end if
  end function li2_1m

  function ratio(x, y) result(v)
    real(qp), intent(in) :: x, y
    complex(qp) :: v
    v = li2_1m(x/y, lneg(x) - lneg(y))
  end function ratio

  ! closed_form, and where it is 0/0 (equal virtualities, s t = p^2 p'^2) the
  ! mean of its values at (1 +- h) times the last non-zero invariant: the
  ! integral is smooth there, so the error is O(h^2) plus rounding over h.
  subroutine closed_scalar(n, inv, c, known)
    integer, intent(in) :: n
    real(qp), intent(in) :: inv(:)
    complex(qp), intent(out) :: c(3)
    logical, intent(out) :: known
    real(qp), parameter :: h = 1e-10_qp
    real(qp) :: moved(size(inv))
    complex(qp) :: up(3), down(3)
    integer :: last
    logical :: singular
    call closed_form(n, inv, c, known, singular)
    if (.not. singular) return
    last = findloc(inv /= 0, .true., dim=1, back=.true.)
    moved = inv
    moved(last) = inv(last)*(1 + h)
    call closed_form(n, moved, up, known, singular)
    moved(last) = inv(last)*(1 - h)
    call closed_form(n, moved, down, known, singular)
    c = (up + down)/2
  end subroutine closed_scalar

  ! Bubble (0;0 and p^2), triangles 1-2 and boxes 1-5 of arXiv:0712.1851, all
  ! internal lines massless. `known` is false where the paper has no closed form,
  ! `singular` true where the form is 0/0.
  subroutine closed_form(n, inv, c, known, singular)
    integer, intent(in) :: n
    real(qp), intent(in) :: inv(:)
    complex(qp), intent(out) :: c(3)
    logical, intent(out) :: known, singular
    real(qp) :: p(4), s(2), a(2), t
    complex(qp) :: x
    integer :: k, off
    known = .true.
    singular = .false.
    c = 0
    select case (n)
    case (2)
      if (inv(1) /= 0) c = [cmplx(0, 0, qp), cmplx(1, 0, qp), 2 - lneg(inv(1))]
    case (3)
      off = count(inv(1:3) /= 0)
      if (off == 1) then
        t = sum(inv(1:3))
        c = dpole(lneg(t))/t
      else if (off == 2) then
        a = pack(inv(1:3), inv(1:3) /= 0)
        singular = a(1) == a(2)
        if (.not. singular) c = (dpole(lneg(a(1))) - dpole(lneg(a(2))))/(a(1) - a(2))
      else
        known = off == 0
      end if
    case (4)
      p = inv(1:4)
      s = inv(5:6)
      off = count(p /= 0)
      ! Rotate the legs until the light-like ones are where the paper has them.
      do k = 1, 4
        if (off == 0) exit
        if (off == 1 .and. p(4) /= 0) exit
        if (off == 2 .and. p(2) /= 0 .and. p(4) /= 0) exit
        if (off == 2 .and. p(3) /= 0 .and. p(4) /= 0) exit
        if (off == 3 .and. p(1) == 0) exit
        p = cshift(p, 1)
        s = cshift(s, 1)
      end do
      x = lneg(s(1)) - lneg(s(2))
      c = 2*(dpole(lneg(s(1))) + dpole(lneg(s(2))))
      select case (off)
      case (0)
        c(3) = c(3) - x*x - pi*pi
        c = c/(s(1)*s(2))
      case (1)
        c = c - 2*dpole(lneg(p(4)))
        c(3) = c(3) - 2*ratio(p(4), s(1)) - 2*ratio(p(4), s(2)) - x*x - pi*pi/3
        c = c/(s(1)*s(2))
      case (2)
        c = c - 2*dpole(lneg(p(4)))
        if (p(2) /= 0) then
          t = s(1)*s(2) - p(2)*p(4)
          singular = t == 0
          c = c - 2*dpole(lneg(p(2)))
          c(3) = c(3) - 2*(ratio(p(2), s(1)) + ratio(p(2), s(2)) &
                           + ratio(p(4), s(1)) + ratio(p(4), s(2))) - x*x &
                 + 2*li2_1m(p(2)*p(4)/(s(1)*s(2)), &
                            lneg(p(2)) + lneg(p(4)) - lneg(s(1)) - lneg(s(2)))
          if (.not. singular) c = c/t
        else
          c = c - 2*dpole(lneg(p(3))) + dpole(lneg(p(3)) + lneg(p(4)) - lneg(s(1)))
          c(3) = c(3) - 2*ratio(p(3), s(2)) - 2*ratio(p(4), s(2)) - x*x
          c = c/(s(1)*s(2))
        end if
      case (3)
        t = s(1)*s(2) - p(2)*p(4)
        singular = t == 0
        do k = 2, 4
          c = c - 2*dpole(lneg(p(k)))
        end do
        c = c + dpole(lneg(p(2)) + lneg(p(3)) - lneg(s(2))) &
              + dpole(lneg(p(3)) + lneg(p(4)) - lneg(s(1)))
        c(3) = c(3) - 2*ratio(p(2), s(1)) - 2*ratio(p(4), s(2)) - x*x &
               + 2*li2_1m(p(2)*p(4)/(s(1)*s(2)), &
                          lneg(p(2)) + lneg(p(4)) - lneg(s(1)) - lneg(s(2)))
        if (.not. singular) c = c/t
      case default
        known = .false.
      end select
    end select
    if (singular .or. .not. known) c = 0
  end subroutine closed_form

  ! ------------------------------------------------------ D-dimensional reduction

  ! c / (a - 2 eps)
  function over(c, a) result(r)
    complex(qp), intent(in) :: c(3)
    integer, intent(in) :: a
    complex(qp) :: r(3)
    real(qp) :: f0, f1, f2
    f0 = 1.0_qp/a
    f1 = 2*f0*f0
    f2 = 2*f0*f1
    r(1) = c(1)*f0
    r(2) = c(2)*f0 + c(1)*f1
    r(3) = c(3)*f0 + c(2)*f1 + c(1)*f2
  end function over

  function fac(n) result(f)
    integer, intent(in) :: n
    real(qp) :: f
    integer :: k
    f = 1
    do k = 2, n
      f = f*k
    end do
  end function fac

  ! Two-point coefficients at p^2 = 0 with a mass, by the Feynman parametrisation
  !   B_{1^k} = (-1)^k Int_0^1 dx x^k [1/eps - ln((m0^2 (1-x) + m1^2 x)/mu^2)].
  function b_lightlike(k, a, m1) result(c)
    integer, intent(in) :: k
    real(qp), intent(in) :: a, m1
    complex(qp) :: c(3)
    real(qp) :: b, j, lnint
    integer :: i
    b = m1 - a
    if (b == 0) then
      lnint = log(a/mu2)/(k + 1)
    else
      if (a == 0) then
        j = 1/((k + 1)*b)
      else
        j = log((a + b)/a)/b
        do i = 1, k + 1
          j = (1.0_qp/i - a*j)/b
        end do
      end if
      lnint = (log(m1/mu2) - b*j)/(k + 1)
    end if
    c = [cmplx(0, 0, qp), cmplx(1.0_qp/(k + 1), 0, qp), cmplx(-lnint, 0, qp)]
    if (mod(k, 2) == 1) c = -c
  end function b_lightlike

  ! t(:, n0, n1, n2, n3): coefficient with n0 metric tensors and n_k factors p_k,
  ! COLLIER's TN(n0, n1, n2, n3). p2(i, j) = (p_i - p_j)^2.
  recursive subroutine pv(n, p2, m2, rmax, t)
    integer, intent(in) :: n, rmax
    real(qp), intent(in) :: p2(0:, 0:), m2(0:)
    complex(qp), intent(out) :: t(3, 0:nrank/2, 0:nrank, 0:nrank, 0:nrank)
    complex(qp), allocatable :: w(:, :, :, :, :, :)
    complex(qp) :: rhs(3, 3), sol(3, 3), acc(3)
    real(qp) :: z(3, 3), zi(3, 3), f(3), det
    integer :: e(3), v(3), i, j, k, l, p, n0, n1, n2, n3

    t = 0
    if (is_scaleless(n, p2, m2)) return

    call olo_scalar_matrix(n, p2, m2, t(:, 0, 0, 0, 0))
    if (n == 1) then
      do n0 = 1, rmax/2
        t(:, n0, 0, 0, 0) = over(m2(0)*t(:, n0 - 1, 0, 0, 0), 4 + 2*n0 - 2)
      end do
      return
    end if

    allocate (w(3, 0:nrank/2, 0:nrank, 0:nrank, 0:nrank, 0:3))
    call pinched(n, p2, m2, rmax - 1, w)
    z = 0
    f = 0
    do i = 1, n - 1
      f(i) = p2(i, 0) - m2(i) + m2(0)
      do j = 1, n - 1
        z(i, j) = p2(i, 0) + p2(j, 0) - p2(i, j)
      end do
    end do
    do i = n, 3
      z(i, i) = 1
    end do
    call invert(z, zi, det)

    do p = 1, rmax
      do n0 = 1, p/2
        do n1 = 0, p - 2*n0
          do n2 = 0, p - 2*n0 - n1
            n3 = p - 2*n0 - n1 - n2
            v = [n1, n2, n3]
            if (any(v(n:3) > 0)) cycle
            acc = 2*m2(0)*t(:, n0 - 1, n1, n2, n3) + w(:, n0 - 1, n1, n2, n3, 0)
            do k = 1, n - 1
              e = v
              e(k) = e(k) + 1
              acc = acc + f(k)*t(:, n0 - 1, e(1), e(2), e(3))
            end do
            t(:, n0, n1, n2, n3) = over(acc/2, 4 + p - n - 1)
          end do
        end do
      end do
      if (n == 2 .and. p2(1, 0) == 0) then
        t(:, 0, p, 0, 0) = b_lightlike(p, m2(0), m2(1))
        cycle
      end if
      do n1 = 0, p - 1
        do n2 = 0, p - 1 - n1
          n3 = p - 1 - n1 - n2
          v = [n1, n2, n3]
          if (any(v(n:3) > 0)) cycle
          rhs = 0
          do k = 1, n - 1
            rhs(:, k) = w(:, 0, n1, n2, n3, k) - w(:, 0, n1, n2, n3, 0) - f(k)*t(:, 0, n1, n2, n3)
            if (v(k) > 0) then
              e = v
              e(k) = e(k) - 1
              rhs(:, k) = rhs(:, k) - 2*v(k)*t(:, 1, e(1), e(2), e(3))
            end if
          end do
          do l = 1, 3
            sol(l, :) = matmul(zi, rhs(l, :))
          end do
          do k = 1, n - 1
            e = v
            e(k) = e(k) + 1
            t(:, 0, e(1), e(2), e(3)) = sol(:, k)
          end do
        end do
      end do
    end do
  end subroutine pv

  logical function is_scaleless(n, p2, m2)
    integer, intent(in) :: n
    real(qp), intent(in) :: p2(0:, 0:), m2(0:)
    is_scaleless = all(m2(0:n - 1) == 0) .and. all(p2(0:n - 1, 0:n - 1) == 0)
  end function is_scaleless

  subroutine olo_scalar_matrix(n, p2, m2, c)
    integer, intent(in) :: n
    real(qp), intent(in) :: p2(0:, 0:), m2(0:)
    complex(qp), intent(out) :: c(3)
    select case (n)
    case (1)
      call olo_scalar(1, [0.0_qp], m2(0:0), c)
    case (2)
      call olo_scalar(2, [p2(1, 0)], m2(0:1), c)
    case (3)
      call olo_scalar(3, [p2(1, 0), p2(2, 1), p2(2, 0)], m2(0:2), c)
    case (4)
      call olo_scalar(4, [p2(1, 0), p2(2, 1), p2(3, 2), p2(3, 0), p2(2, 0), p2(3, 1)], m2(0:3), c)
    end select
    if (nudge /= 0) c = c*(1 + nudge*merge(1, -1, mod(n + nint(sum(p2)/2 + sum(m2(0:n - 1))), 2) == 0))
  end subroutine olo_scalar_matrix

  ! w(..., k): the integral with propagator k removed, as coefficients of the
  ! N-point function's offset momenta. Removing propagator 0 shifts
  ! q -> q - p_1, which mixes ranks.
  subroutine pinched(n, p2, m2, rmax, w)
    integer, intent(in) :: n, rmax
    real(qp), intent(in) :: p2(0:, 0:), m2(0:)
    complex(qp), intent(out) :: w(3, 0:nrank/2, 0:nrank, 0:nrank, 0:nrank, 0:3)
    complex(qp) :: u(3, 0:nrank/2, 0:nrank, 0:nrank, 0:nrank)
    real(qp) :: q2(0:3, 0:3), mm(0:3), weight
    integer :: k, i, j, idx(0:3), slot(3), m(3), a(3), n0, n1, n2, n3, k2, k3, b
    w = 0
    do k = 0, n - 1
      j = 0
      idx = 0
      do i = 0, n - 1
        if (i == k) cycle
        idx(j) = i
        j = j + 1
      end do
      q2 = 0
      mm = 0
      do i = 0, n - 2
        mm(i) = m2(idx(i))
        do j = 0, n - 2
          q2(i, j) = p2(idx(i), idx(j))
        end do
      end do
      call pv(n - 1, q2, mm, rmax, u)
      if (k > 0) then
        slot = 0
        do i = 1, n - 2
          slot(idx(i)) = i
        end do
        do n1 = 0, rmax
          do n2 = 0, rmax - n1
            do n3 = 0, rmax - n1 - n2
              m = [n1, n2, n3]
              a = 0
              do i = 1, 3
                if (slot(i) > 0) a(slot(i)) = m(i)
              end do
              if (sum(a) /= sum(m)) cycle
              do n0 = 0, (rmax - n1 - n2 - n3)/2
                w(:, n0, n1, n2, n3, k) = u(:, n0, a(1), a(2), a(3))
              end do
            end do
          end do
        end do
      else
        do n1 = 0, rmax
          do n2 = 0, rmax - n1
            do n3 = 0, rmax - n1 - n2
              m = [n1, n2, n3]
              if (any(m(n:3) > 0)) cycle
              do n0 = 0, (rmax - n1 - n2 - n3)/2
                do k2 = 0, merge(n1, 0, n > 2)
                  do k3 = 0, merge(n1 - k2, 0, n > 3)
                    b = n1 - k2 - k3
                    weight = fac(n1)/(fac(b)*fac(k2)*fac(k3))*(-1)**n1
                    w(:, n0, n1, n2, n3, 0) = w(:, n0, n1, n2, n3, 0) &
                                              + weight*u(:, n0, n2 + k2, n3 + k3, 0)
                  end do
                end do
              end do
            end do
          end do
        end do
      end if
    end do
  end subroutine pinched

  subroutine invert(z, zi, det)
    real(qp), intent(in) :: z(3, 3)
    real(qp), intent(out) :: zi(3, 3), det
    integer :: i, j, i1, i2, j1, j2
    do i = 1, 3
      i1 = mod(i, 3) + 1
      i2 = mod(i + 1, 3) + 1
      do j = 1, 3
        j1 = mod(j, 3) + 1
        j2 = mod(j + 1, 3) + 1
        zi(j, i) = z(i1, j1)*z(i2, j2) - z(i1, j2)*z(i2, j1)
      end do
    end do
    det = dot_product(z(1, :), zi(:, 1))
    zi = zi/det
  end subroutine invert

end module quad_crosscheck
