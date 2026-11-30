# typy-test: DAT-02
# typy-expect: accepted
# A format of 15 to 17 significant digits rounds the exact value of the double, whose decimal
# point can sit a digit away from the shortest text's: 1e23 reads back from `1e+23`, but the
# double is 99999999999999991611392.
print(f"{1e23:.16g}", f"{1e23:.15e}", f"{1e23:.17g}", f"{1e23:.21g}")
print(f"{1e-07:.17g}", "%.16e" % 1e-07, f"{1e-07:#.17g}", "%.17g" % 0.1)
for precision in [15, 16, 17]:
    print(" ".join(f"{10.0 ** power:.{precision}g}" for power in range(-25, 26, 3)))
    print(" ".join(f"{value:.{precision}e}" for value in [2.675, 0.1, 1 / 3, 5e-324, 1.7e308]))
print(f"{9.9999999999999995e-08:.16f}", f"{0.5:.0f}", f"{1.5:.0e}", f"{2.5:.1g}")
