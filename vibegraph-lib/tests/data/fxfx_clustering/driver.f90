! Runs the pinned cluster.f (its routines from iforest_to_list to
! matching_particles, unmodified) on the topologies and events of input.txt and
! prints what they return. QCDsudakov is replaced by one that prints the lines
! and intervals it is called for.
program driver
  implicit none
  integer :: lpp(2), maxjetflavor
  double precision :: ebeam(2), xbk(2), q2fact(2), bwcutoff, d
  common/to_collider/ebeam, xbk, q2fact, lpp
  common/to_bwcutoff/bwcutoff
  common/to_min_max_cuts/maxjetflavor
  common/to_dj/d
  character(len=16) :: tag, name
  integer :: n, nconf, nbr, ic, k, i, ios, kin, chan, conf, nren
  integer, allocatable :: ipdg(:), forest(:,:,:), sprop(:,:), tprid(:,:), list(:,:), pdg(:,:,:)
  integer, allocatable :: ctype(:), ij(:), iord(:), need(:)
  double precision, allocatable :: mass(:,:), width(:,:), p(:,:), scales(:), ren(:)
  double precision :: fac, sud, esud
  logical :: ready
  lpp = 1
  bwcutoff = 15d0
  maxjetflavor = 4
  d = 1d0
  open(10, file='input.txt', status='old')
  do
     read(10, *, iostat=ios) tag
     if (ios /= 0) exit
     backspace(10)
     select case (tag)
     case ('PROCESS')
        if (allocated(ipdg)) deallocate(ipdg, forest, sprop, tprid, list, pdg, ctype, ij, iord, &
             need, mass, width, p, scales, ren)
        read(10, *) tag, name, n, nconf
        nbr = n - 3
        allocate(ipdg(n), forest(2, -(nbr+1):-1, nconf), sprop(-nbr:-1, nconf), &
             tprid(-nbr:-1, nconf), list(2*nbr, nconf), pdg(0:2, 0:2*nbr, nconf), &
             ctype(2**n - 1), ij(nbr), iord(0:nbr), need(n), mass(-nbr:-1, nconf), &
             width(-nbr:-1, nconf), p(0:3, n), scales(0:nbr), ren(0:n))
        forest = 0; sprop = 0; tprid = 0; mass = 0; width = 0; ctype = 0; pdg = 0
        ready = .false.
        read(10, *) tag, ipdg
     case ('LINE')
        read(10, *) tag, ic, k
        backspace(10)
        if (k <= nbr) then
           read(10, *) tag, ic, k, forest(1,-k,ic), forest(2,-k,ic), tprid(-k,ic), sprop(-k,ic), &
                mass(-k,ic), width(-k,ic)
        else
           read(10, *) tag, ic, k, forest(1,-k,ic), forest(2,-k,ic)
        end if
     case ('EVENT')
        read(10, *) tag, kin, chan
        do i = 1, n
           read(10, *) p(:, i)
        end do
        if (.not. ready) then
           do ic = 1, nconf
              call iforest_to_list(n, 2, nbr, forest(1,-(nbr+1),ic), sprop(-nbr,ic), &
                   tprid(-nbr,ic), width(-nbr,ic), ipdg, list(1,ic), pdg(0,0,ic), ctype)
           end do
           ready = .true.
        end if
        call cluster(n, p, nconf, nbr, list, pdg, forest(1,-(nbr+1),chan), ipdg, &
             mass(-nbr,chan), width(-nbr,chan), chan, sprop(-nbr,chan), conf, scales, ij, iord, ctype)
        need = -99
        write(*, '(a,1x,i0)') 'CONF', conf
        call reweighting(n, p, nbr, kin == 1, ij, ipdg, pdg(0,0,conf), scales, iord, sud, esud, &
             nren, ren, fac, need)
        write(*, '(a,*(1x,i0))') 'NEED', need(3:n)
        do i = 1, nbr
           write(*, '(a,4(1x,i0),1x,es23.16)') 'CL', ij(i), pdg(:, iord(i), conf), scales(i)
        end do
        write(*, '(a,3(1x,i0),1x,es23.16)') 'CORE', pdg(:, 0, conf), scales(0)
        write(*, '(a,*(1x,es23.16))') 'MUR', ren(0:nren)
        write(*, '(a,1x,es23.16)') 'MUF', fac
     end select
  end do
end program driver

subroutine QCDsudakov(q0, q2, q1, next, type, mass, total, expanded)
  implicit none
  integer :: next, type(0:next), i
  double precision :: q0, q2, q1, mass(next), total, expanded, lower
  do i = 1, type(0)
     lower = max(q1, mass(i))
     if (q2 > lower) write(*, '(a,1x,i0,4(1x,es23.16))') 'SUD', type(i), mass(i), q0, lower, q2
  end do
end subroutine QCDsudakov

integer function get_color(id)
  implicit none
  integer :: id
  select case (abs(id))
  case (1:6)
     get_color = sign(3, id)
  case (21)
     get_color = 8
  case (11:16, 22:25)
     get_color = 1
  case default
     stop 'get_color'
  end select
end function get_color

integer function get_spin(id)
  implicit none
  integer :: id
  select case (abs(id))
  case (1:16)
     get_spin = 2
  case (21:24)
     get_spin = 3
  case default
     get_spin = 1
  end select
end function get_spin

double precision function get_mass_from_id(id)
  implicit none
  integer :: id
  select case (abs(id))
  case (1:4, 11:14, 16, 21, 22)
     get_mass_from_id = 0d0
  case (5)
     get_mass_from_id = 4.7d0
  case (6)
     get_mass_from_id = 173d0
  case (15)
     get_mass_from_id = 1.777d0
  case (23)
     get_mass_from_id = 91.188d0
  case (24)
     get_mass_from_id = 80.419002d0
  case default
     stop 'get_mass_from_id'
  end select
end function get_mass_from_id
