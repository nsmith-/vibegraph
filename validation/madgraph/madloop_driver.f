C     Driver for one MadLoop standalone subprocess, written over its
C     check_sa.f by gen_madloop_poles.py, which also writes
C     driver_dims.inc (array dimensions of this subprocess).
C
C     Reads points.dat: the number of points, then for each point muR
C     and one line "E px py pz" per leg. A negative number of points
C     leaves out all but POINT and SUM. Writes, for each point:
C       POINT i alpha_s/(2 pi)
C       SUM accuracy code  born finite 1/eps 1/eps^2
C       CTS                R2(finite 1/eps 1/eps^2) UV(finite ...)
C     and for each helicity configuration
C       HEL accuracy code h_1..h_n  born finite 1/eps 1/eps^2
C       CTH                R2(finite 1/eps 1/eps^2) UV(finite ...)
C     SUM and HEL are MadLoop's own values with its averages. CTS and
C     CTH are sums over colour with no average.
      PROGRAM DRIVER
      IMPLICIT NONE
      INCLUDE 'driver_dims.inc'
      INCLUDE 'coupl.inc'
      INCLUDE 'nsqso_born.inc'
      INCLUDE 'nsquaredSO.inc'
      REAL*8 PI
      PARAMETER (PI=3.14159265358979323846D0)
      REAL*8 P(0:3,NEXTERNAL),ANS(0:3,0:MAX(NSQSO_BORN,NSQUAREDSO))
      REAL*8 PREC(0:NSQUAREDSO),CT(3,2),CTSUM(3,2)
      INTEGER I,J,K,H,NPOINTS,CODE
      LOGICAL SUMONLY
      INTEGER HELC(NEXTERNAL,NCOMB)
      COMMON/ML5_0_HELCONFIGS/HELC

      CALL SETPARA('param_card.dat')
      OPEN(10,FILE='points.dat',STATUS='OLD',ACTION='READ')
      OPEN(11,FILE='points.out',STATUS='REPLACE',ACTION='WRITE')
      READ(10,*) NPOINTS
      SUMONLY=NPOINTS.LT.0
      NPOINTS=ABS(NPOINTS)
      DO I=1,NPOINTS
        READ(10,*) MU_R
        DO J=1,NEXTERNAL
          READ(10,*) (P(K,J),K=0,3)
        ENDDO
        CALL UPDATE_AS_PARAM()
        WRITE(11,'(A,I4,ES26.17E3)') 'POINT',I,G**2/(8D0*PI**2)
        CALL ML5_0_SLOOPMATRIXHEL_THRES(P,-1,ANS,-1D0,PREC,CODE)
        WRITE(11,'(A,ES12.4E3,I5,4ES26.17E3)') 'SUM',PREC(0),CODE,
     &    (ANS(K,0),K=0,3)
        IF (SUMONLY) CYCLE
        DO J=1,2
          DO K=1,3
            CTSUM(K,J)=0D0
          ENDDO
        ENDDO
        DO H=1,NCOMB
          CALL ML5_0_SLOOPMATRIXHEL_THRES(P,H,ANS,-1D0,PREC,CODE)
          WRITE(11,'(A,ES12.4E3,I5,4ES26.17E3,20I3)') 'HEL',PREC(0),
     &      CODE,(ANS(K,0),K=0,3),(HELC(J,H),J=1,NEXTERNAL)
          CALL COUNTERTERMS(P,H,CT)
          WRITE(11,'(A,6ES26.17E3)') 'CTH',((CT(K,J),K=1,3),J=1,2)
          DO J=1,2
            DO K=1,3
              CTSUM(K,J)=CTSUM(K,J)+CT(K,J)
            ENDDO
          ENDDO
        ENDDO
        WRITE(11,'(A,6ES26.17E3)') 'CTS',((CTSUM(K,J),K=1,3),J=1,2)
      ENDDO
      WRITE(11,'(A)') 'END'
      CLOSE(11)
      END


C     The counterterm part of MadLoop's answer for one helicity, R2
C     vertices in CT(*,1) and UV renormalisation in CT(*,2): MadLoop's
C     own amplitudes and colour matrix, summed as SLOOPMATRIX sums
C     them. MadLoop must have run once, since that reads the matrix.
      SUBROUTINE COUNTERTERMS(P,H,CT)
      IMPLICIT NONE
      INCLUDE 'driver_dims.inc'
      REAL*8 P(0:3,NEXTERNAL),CT(3,2)
      INTEGER H
      INTEGER I,J,K,NHEL(NEXTERNAL),IC(NEXTERNAL)
      COMPLEX*16 CFTOT
C     1 for an R2 amplitude, 2 for a UV one
      INTEGER CTKIND(NCTAMPS)
      INTEGER HELC(NEXTERNAL,NCOMB)
      COMMON/ML5_0_HELCONFIGS/HELC
      COMPLEX*16 AMP(NBORNAMPS)
      COMMON/ML5_0_AMPS/AMP
      COMPLEX*16 AMPL(3,NCTAMPS)
      COMMON/ML5_0_AMPL/AMPL
      INTEGER CF_D(NLOOPAMPS,NBORNAMPS),CF_N(NLOOPAMPS,NBORNAMPS)
      COMMON/ML5_0_CF/CF_D,CF_N
      INCLUDE 'driver_ctkind.inc'

      DO I=1,NEXTERNAL
        NHEL(I)=HELC(I,H)
        IC(I)=1
      ENDDO
      DO I=1,NCTAMPS
        DO K=1,3
          AMPL(K,I)=(0D0,0D0)
        ENDDO
      ENDDO
      INCLUDE 'driver_ctcalls.inc'
      DO J=1,2
        DO K=1,3
          CT(K,J)=0D0
        ENDDO
      ENDDO
      DO J=1,NBORNAMPS
        DO I=1,NCTAMPS
          CFTOT=DCMPLX(CF_N(I,J)/DBLE(ABS(CF_D(I,J))),0D0)
          IF (CF_D(I,J).LT.0) CFTOT=CFTOT*(0D0,1D0)
          DO K=1,3
            CT(K,CTKIND(I))=CT(K,CTKIND(I))
     &        +2D0*DBLE(CFTOT*AMPL(K,I)*DCONJG(AMP(J)))
          ENDDO
        ENDDO
      ENDDO
      END
