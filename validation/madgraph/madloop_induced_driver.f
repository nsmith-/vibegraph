C     Driver for one MadLoop standalone subprocess without a Born, written
C     over its check_sa.f by gen_madloop_induced.py, which also writes
C     driver_dims.inc (array dimensions of this subprocess).
C
C     Reads points.dat: the number of points, then for each point muR
C     with 1 or 0 for whether single helicities are wanted, and one line
C     "E px py pz" per leg. Writes, for each point:
C       POINT i alpha_s
C       SUM accuracy code seconds  finite 1/eps 1/eps^2
C     and, where wanted, for each helicity configuration
C       HEL accuracy code seconds  finite 1/eps 1/eps^2  h_1..h_n
C       FLW flow  Re and Im of finite, 1/eps, 1/eps^2
C     SUM and HEL are the squared amplitude with MadLoop's own averages.
C     FLW is the coefficient of one colour structure in the amplitude.
      PROGRAM DRIVER
      IMPLICIT NONE
      INCLUDE 'driver_dims.inc'
      INCLUDE 'coupl.inc'
      REAL*8 PI
      PARAMETER (PI=3.14159265358979323846D0)
      REAL*8 P(0:3,NEXTERNAL),ANS(0:3,0:NSQUAREDSO)
      REAL*8 PREC(0:NSQUAREDSO),T0,T1
      INTEGER I,J,K,H,NPOINTS,CODE,WANTED
      INTEGER HELC(NEXTERNAL,NCOMB)
      COMMON/ML5_0_HELCONFIGS/HELC
      COMPLEX*16 JAMPL(3,NLOOPFLOWS,NLOOPAMPSO)
      COMMON/ML5_0_JAMPL/JAMPL

      CALL SETPARA('param_card.dat')
      OPEN(10,FILE='points.dat',STATUS='OLD',ACTION='READ')
      OPEN(11,FILE='points.out',STATUS='REPLACE',ACTION='WRITE')
      READ(10,*) NPOINTS
      DO I=1,NPOINTS
        READ(10,*) MU_R,WANTED
        DO J=1,NEXTERNAL
          READ(10,*) (P(K,J),K=0,3)
        ENDDO
        CALL UPDATE_AS_PARAM()
        WRITE(11,'(A,I4,ES26.17E3)') 'POINT',I,G**2/(4D0*PI)
        CALL CPU_TIME(T0)
        CALL ML5_0_SLOOPMATRIXHEL_THRES(P,-1,ANS,-1D0,PREC,CODE)
        CALL CPU_TIME(T1)
        WRITE(11,'(A,ES12.4E3,I5,ES12.4E3,3ES26.17E3)') 'SUM',PREC(0),
     &    CODE,T1-T0,(ANS(K,0),K=1,3)
        IF (WANTED.EQ.0) CYCLE
        DO H=1,NCOMB
          CALL CPU_TIME(T0)
          CALL ML5_0_SLOOPMATRIXHEL_THRES(P,H,ANS,-1D0,PREC,CODE)
          CALL CPU_TIME(T1)
          WRITE(11,'(A,ES12.4E3,I5,ES12.4E3,3ES26.17E3,20I3)') 'HEL',
     &      PREC(0),CODE,T1-T0,(ANS(K,0),K=1,3),
     &      (HELC(J,H),J=1,NEXTERNAL)
          DO J=1,NLOOPFLOWS
            WRITE(11,'(A,I4,6ES26.17E3)') 'FLW',J,(JAMPL(K,J,1),K=1,3)
          ENDDO
        ENDDO
      ENDDO
      WRITE(11,'(A)') 'END'
      CLOSE(11)
      END
