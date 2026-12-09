"""Turn MG7's standalone_fortran check_sa.f into a SMATRIX timing loop.

Points: a pool of 256 RAMBO points at the driver's sqrt(s); 64 warm-up calls
(helicity filter); then NB_TRY timed calls cycling the pool. Prints
'FORTRAN_NS_PER_ME <ns>'.
"""
import re, sys
path = sys.argv[1]
src = open(path).read()
decl = """      LOGICAL READPS
      INTEGER NPOOL, IP
      PARAMETER (NPOOL=256)
      REAL*8 PP(0:3,NEXTERNAL,NPOOL), SUMME
      INTEGER*8 T0, T1, RATE
"""
assert src.count("      LOGICAL READPS\n") == 1
src = src.replace("      LOGICAL READPS\n", decl, 1)
old = re.compile(r"      do J=1, NB_TRY\n      CALL SMATRIX\(P,FLAV_IDX, MATELEM\)\n      enddo\n")
assert len(old.findall(src)) == 1, old.findall(src)
new = """      DO IP=1,NPOOL
        CALL GET_MOMENTA(SQRTS,PMASS,PP(0,1,IP))
      ENDDO
      DO J=1,64
        CALL SMATRIX(PP(0,1,MOD(J-1,NPOOL)+1),FLAV_IDX, MATELEM)
      ENDDO
      SUMME = 0D0
      CALL SYSTEM_CLOCK(T0, RATE)
      DO J=1, NB_TRY
        CALL SMATRIX(PP(0,1,MOD(J-1,NPOOL)+1),FLAV_IDX, MATELEM)
        SUMME = SUMME + MATELEM
      ENDDO
      CALL SYSTEM_CLOCK(T1)
      WRITE(*,'(A,ES14.6)') ' FORTRAN_NS_PER_ME ',
     &   DBLE(T1-T0)/DBLE(RATE)*1D9/DBLE(NB_TRY)
      WRITE(*,'(A,ES14.6)') ' FORTRAN_MEAN_ME ', SUMME/DBLE(NB_TRY)
"""
src = old.sub(new, src)
open(path, "w").write(src)
