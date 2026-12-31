C-----------------------------------------------------------------------------
C     Reference generator for the FxFx Sudakov exponents of MadGraph5_aMC@NLO.
C
C     Calls QCDsudakov, cut unmodified from Template/NLO/SubProcesses/cluster.f
C     with everything it calls, and writes one CSV row per list of lines and
C     interval. The running coupling is ALPHAS of the LO template
C     (Source/alfas_functions.f) at alpha_s(M_Z) = 0.118, two loops.
C
C     The number of light flavours is the program's argument and is fixed for
C     the process: sudakov_exp caches its integrals under a key that does not
C     hold it.
C-----------------------------------------------------------------------------
      PROGRAM SUDAKOV_REFERENCE
      IMPLICIT NONE
      INCLUDE 'cuts.inc'
      INCLUDE 'alfas.inc'

      INTEGER NEXT, NLIST, NSCALE
      PARAMETER (NEXT=5, NLIST=10, NSCALE=12)
      INTEGER TYPE(0:NEXT), LISTS(0:3,NLIST), IL, I, J
      DOUBLE PRECISION MASS(NEXT), MASSES(3,NLIST), SC(3,NSCALE)
      DOUBLE PRECISION EXPO, EXPAND
      CHARACTER*8 ARG

C     Number of lines, then the type of each (1 quark, 2 massive quark,
C     3 gluon, 4 heavy triplet, 5 heavy octet).
      DATA LISTS / 1,1,0,0,  1,3,0,0,  1,2,0,0,  1,2,0,0,  1,4,0,0,
     &             1,5,0,0,  2,1,1,0,  3,1,1,3,  3,3,3,3,  3,2,2,3 /
      DATA MASSES / 0D0,0D0,0D0,  0D0,0D0,0D0,  4.7D0,0D0,0D0,
     &              173D0,0D0,0D0,  600D0,0D0,0D0,  600D0,0D0,0D0,
     &              0D0,0D0,0D0,  0D0,0D0,0D0,  0D0,0D0,0D0,
     &              173D0,173D0,0D0 /

C     Lowest scale of the event, lower and upper end of the interval.
      DATA SC / 10D0,10D0,15D0,  10D0,10D0,44D0,  10D0,10D0,46D0,
     &          10D0,15D0,100D0,  10D0,100D0,1000D0,
     &          20D0,20D0,91.188D0,  20D0,35D0,3000D0,
     &          30D0,200D0,250D0,  2D0,2D0,7D0,  2D0,3D0,500D0,
     &          0.3D0,0.3D0,100D0,  150D0,150D0,8000D0 /

      CALL GETARG(1, ARG)
      READ(ARG,*) maxjetflavor
      asmz = 0.118D0
      nloop = 2

      DO IL = 1, NLIST
         DO I = 0, 3
            TYPE(I) = LISTS(I,IL)
         ENDDO
         DO I = 1, 3
            MASS(I) = MASSES(I,IL)
         ENDDO
         DO J = 1, NSCALE
            EXPO = 0D0
            EXPAND = 0D0
            CALL QCDsudakov(SC(1,J),SC(3,J),SC(2,J),NEXT,TYPE,MASS,
     &           EXPO,EXPAND)
            WRITE(6,'(I1,3(A,I1,A,ES12.5),5(A,ES25.17E3))')
     &           maxjetflavor, (',', LISTS(I,IL), ',', MASS(I), I=1,3),
     &           (',', SC(I,J), I=1,3), ',', EXPO, ',', EXPAND
         ENDDO
      ENDDO
      END

C     The quark masses Gamma asks the model for: b and t massive.
      DOUBLE PRECISION FUNCTION GET_MASS_FROM_ID(ID)
      IMPLICIT NONE
      INTEGER ID
      GET_MASS_FROM_ID = 0D0
      IF (ID.EQ.5) GET_MASS_FROM_ID = 4.7D0
      IF (ID.EQ.6) GET_MASS_FROM_ID = 173D0
      END
