# Maxima 5.50 Upstream `.mac` Golden Parity Scoreboard

Generated automatically by `tests/integration/golden_parity.rs` (`golden_upstream_mac_parity_scoreboard`).

| Suite | Total Pairs | Passed | Symbolic / Numeric | Failed | Unsupported | Supported Pass Rate | Total Pass Rate |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `rtest1.mac` | 208 | 19 | 19 / 0 | 1 | 188 | 95.0% | 9.1% |
| `rtest_trig.mac` | 187 | 168 | 137 / 31 | 18 | 1 | 90.3% | 89.8% |
| `rtest_integrate.mac` | 887 | 754 | 298 / 456 | 133 | 0 | 85.0% | 85.0% |
| `rtest_limit.mac` | 289 | 217 | 202 / 15 | 71 | 1 | 75.3% | 75.1% |
| `rtest_taylor.mac` | 242 | 171 | 159 / 12 | 71 | 0 | 70.7% | 70.7% |
| `rtest_carg.mac` | 55 | 55 | 53 / 2 | 0 | 0 | 100.0% | 100.0% |
| `rtest_sign.mac` | 656 | 487 | 487 / 0 | 169 | 0 | 74.2% | 74.2% |
| `rtest_laplace.mac` | 112 | 46 | 42 / 4 | 2 | 64 | 95.8% | 41.1% |
| `rtestode.mac` | 109 | 56 | 52 / 4 | 12 | 41 | 82.4% | 51.4% |
| `rtest_algsys.mac` | 75 | 37 | 14 / 23 | 13 | 25 | 74.0% | 49.3% |
| `rtest_abs.mac` | 154 | 126 | 107 / 19 | 28 | 0 | 81.8% | 81.8% |
| `rtest_atan2.mac` | 79 | 72 | 53 / 19 | 7 | 0 | 91.1% | 91.1% |
| `rtest_log.mac` | 140 | 42 | 35 / 7 | 7 | 91 | 85.7% | 30.0% |
| `rtest_power.mac` | 72 | 35 | 24 / 11 | 23 | 14 | 60.3% | 48.6% |
| `rtest_sqrt.mac` | 316 | 292 | 267 / 25 | 24 | 0 | 92.4% | 92.4% |
| `rtest_sqdnst.mac` | 13 | 13 | 9 / 4 | 0 | 0 | 100.0% | 100.0% |
| `rtest_signum.mac` | 109 | 7 | 7 / 0 | 4 | 98 | 63.6% | 6.4% |
| `rtest_maxmin.mac` | 114 | 11 | 11 / 0 | 5 | 98 | 68.8% | 9.6% |
| `rtest_allnummod.mac` | 572 | 44 | 44 / 0 | 9 | 519 | 83.0% | 7.7% |
| `rtest_rules.mac` | 241 | 158 | 158 / 0 | 81 | 2 | 66.1% | 65.6% |
| `rtest_great.mac` | 31 | 28 | 28 / 0 | 3 | 0 | 90.3% | 90.3% |
| `rtest_round.mac` | 101 | 80 | 80 / 0 | 21 | 0 | 79.2% | 79.2% |
| `rtest_diff_invtrig.mac` | 22 | 22 | 14 / 8 | 0 | 0 | 100.0% | 100.0% |
| `rtest_equal.mac` | 208 | 157 | 157 / 0 | 51 | 0 | 75.5% | 75.5% |
| `rtestconjugate.mac` | 272 | 207 | 207 / 0 | 65 | 0 | 76.1% | 76.1% |
| `rtest_scalarp.mac` | 20 | 17 | 17 / 0 | 3 | 0 | 85.0% | 85.0% |
| `rtestifactor.mac` | 34 | 33 | 33 / 0 | 1 | 0 | 97.1% | 97.1% |
| `rtest_numth.mac` | 223 | 170 | 169 / 1 | 42 | 11 | 80.2% | 76.2% |
| `rtestint.mac` | 356 | 248 | 183 / 65 | 105 | 3 | 70.3% | 69.7% |
| `rtest_integrate_special.mac` | 53 | 50 | 50 / 0 | 3 | 0 | 94.3% | 94.3% |
| `rtest_limit_gruntz.mac` | 103 | 77 | 74 / 3 | 26 | 0 | 74.8% | 74.8% |
| `rtest_limit_wester.mac` | 16 | 12 | 11 / 1 | 4 | 0 | 75.0% | 75.0% |
| `rtest_powerseries.mac` | 73 | 49 | 48 / 1 | 24 | 0 | 67.1% | 67.1% |
| `rtestsum.mac` | 343 | 216 | 188 / 28 | 126 | 1 | 63.2% | 63.0% |
| **Total** | **6485** | **4176** | **3437 / 739** | **1152** | **1157** | **78.4%** | **64.4%** |

---

## Failure & Unsupported Telemetry

### `rtest1.mac`
- **Top unsupported:** `expected_parse_error` (89), `fn:orderlessp` (21), `parse_error` (15), `fn:symbolp` (10), `fn:string` (8), `fn:todd_coxeter` (6), `fn:ev` (5), `fn:exactly_1` (5), `fn:float_approx_equal` (5), `fn:sort` (4)
- **Sample mismatches:**
  - Pair #198: `block ([?errorsw : true], errcatch (log (0)))` — expected `[]`, got `[ln(0)]`

### `rtest_trig.mac`
- **Top unsupported:** `lisp:?floatp` (1)
- **Sample mismatches:**
  - Pair #11: `ok` — expected `true`, got `false`
  - Pair #53: `block ([buggy : []],
  for f in invtrig do (
    triginverses : true,
    xtrig : subst(f,x,trig),
    triginverses : false,
    xtrig : xtrig - subst(f,x,trig),

    
    xtrig : buildq ([L : map (nounify (cabs), xtrig)], lambda ([], L)),
    for i : 1 thru 9 do block ([xi : i/10.0, xtrigi],
      xtrigi : apply (buildq, [[funmake (":", ['x, xi])], xtrig]),
      if apply ('max, ev (xtrigi(), nouns)) >= 1.0e-12
        then buggy : cons (xtrigi, buggy))),

  buggy)` — expected `[]`, got `ERR(runtime error: apply expects (fn, list))`
  - Pair #55: `block ([buggy : []],
  for f in invhtrig do (
    triginverses : true,
    xtrig : subst(f,x,htrig),
    triginverses : false,
    xtrig : xtrig - subst(f,x,htrig),
  
    
    xtrig : buildq ([L : map (nounify (cabs), xtrig)], lambda ([], L)),
    for i : 1 thru 9 do block ([xi : i/10.0, xtrigi],
      xtrigi : apply (buildq, [[funmake (":", ['x, xi])], xtrig]),
      if apply ('max, ev (xtrigi(), nouns)) >= 1.0e-12
        then buggy : cons (xtrigi, buggy))),

  buggy)` — expected `[]`, got `ERR(runtime error: apply expects (fn, list))`
  - Pair #63: `bfloat_trig_test(asin(x) + acos(x) - %pi/2, 1.0e-15)` — expected `true`, got `if unknown then true else maxerror`
  - Pair #77: `rectform(log(u))` — expected `((%i*carg(u))+ln(abs(u)))`, got `((%i*atan2(0, u))+ln(abs(u)))`
  - Pair #116: `sinh(%i*x1/2)` — expected `(((sqrt(1/2)*sqrt(((-1) + cos(x1))))*abs(x1))/x1)`, got `sinh(((1/2 * %i) * x1))`
  - Pair #132: `block([%iargs : true], atan(%i*x))` — expected `(%i*atanh(x))`, got `((1/2*%i)*ln(((1 + x) / (1 + (-x)))))`
  - Pair #136: `map(lambda([x], asin(sin(x)) - (-min(2*%pi*floor(x/(2*%pi))-x+%pi,-2*%pi*floor(x/(2*%pi))+x-2*%pi)-max(x-2*%pi*floor(x/(2*%pi)),2*%pi*floor(x/(2*%pi))-x+%pi)-2*%pi*floor(x/(2*%pi))+x-%pi)), makelist(i/3,i,0,43))` — expected `[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]`, got `[(3*%pi),((-1+(3*%pi))+asin(sin(1/3))),((-2+(3*%pi))+asin(sin(2/3))),((-3+(3*%pi))+asin(sin(1))),((-4+(3*%pi))+asin(sin(4/3))),((-5+(3*%pi))+asin(sin(5/3))),((-6+(3*%pi))+asin(sin(2))),((-7+(3*%pi))+asin(sin(7/3))),((-8+(3*%pi))+asin(sin(8/3))),((-9+(3*%pi))+asin(sin(3))),((-10+(3*%pi))+asin(sin(10/3))),((-11+(3*%pi))+asin(sin(11/3))),((-12+(3*%pi))+asin(sin(4))),((-13+(3*%pi))+asin(sin(13/3))),((-14+(3*%pi))+asin(sin(14/3))),((-15+(3*%pi))+asin(sin(5))),((-16+(3*%pi))+asin(sin(16/3))),((-17+(3*%pi))+asin(sin(17/3))),((-18+(3*%pi))+asin(sin(6))),((-19/3+(2*%pi))+asin(sin(19/3))),((-20/3+(2*%pi))+asin(sin(20/3))),((-7+(2*%pi))+asin(sin(7))),((-22/3+(2*%pi))+asin(sin(22/3))),((-23/3+(2*%pi))+asin(sin(23/3))),((-8+(2*%pi))+asin(sin(8))),((-25/3+(2*%pi))+asin(sin(25/3))),((-26/3+(2*%pi))+asin(sin(26/3))),((-9+(2*%pi))+asin(sin(9))),((-28/3+(2*%pi))+asin(sin(28/3))),((-29/3+(2*%pi))+asin(sin(29/3))),((-10+(2*%pi))+asin(sin(10))),((-31/3+(2*%pi))+asin(sin(31/3))),((-32/3+(2*%pi))+asin(sin(32/3))),((-11+(2*%pi))+asin(sin(11))),((-34/3+(2*%pi))+asin(sin(34/3))),((-35/3+(2*%pi))+asin(sin(35/3))),((-12+(2*%pi))+asin(sin(12))),((-37/3+(2*%pi))+asin(sin(37/3))),((-38/3+(4*%pi))+asin(sin(38/3))),((-13+(4*%pi))+asin(sin(13))),((-40/3+(4*%pi))+asin(sin(40/3))),((-41/3+(4*%pi))+asin(sin(41/3))),((-14+(4*%pi))+asin(sin(14))),((-43/3+(4*%pi))+asin(sin(43/3)))]`
  - Pair #144: `block([triginverses : all],
   [acsc(csc(x)), acot(cot(x)), acos(cos(x)), asinh(sinh(x)), acosh(cosh(x)), atanh(tanh(x)),acoth(coth(x)), acsch(csch(x)), asech(sech(x))])` — expected `[x,x,x,x,x,x,x,x,x]`, got `[asin((1 / (1 / sin(x)))),atan((1 / (cos(x) / sin(x)))),x,asinh(sinh(x)),acosh(cosh(x)),atanh(tanh(x)),(1/2*ln(((1 + (cosh(x) / sinh(x))) / ((-1) + (cosh(x) / sinh(x)))))),ln((sqrt((1 + ((1 / (1 / sinh(x))) ^ 2))) + (1 / (1 / sinh(x))))),ln((sqrt(((-1) + ((1 / (1 / cosh(x))) ^ 2))) + (1 / (1 / cosh(x)))))]`
  - Pair #161: `(load (pdiff),
 kill (f, y),
 expr:pderivop(f,1)((y))^2)` — expected `pderivop(f,1)(y)^2`, got `ERR(runtime error: cannot apply pderivop(f,1))`

### `rtest_integrate.mac`
- **Sample mismatches:**
  - Pair #119: `integrate(z*%e^(c*z)/(b+a*z),z)` — expected `(((z*exp((c * z)))/((b*c)+((a*c)*z)))+-(b*integrate((exp((c * z)) / ((((b ^ 2) * c) + (2 * (((a * b) * c) * z))) + (((a ^ 2) * c) * (z ^ 2)))), z)))`, got `((exp((c * z))/(a*c))+-((((b/a)*exp((-((b * c) / a))))*expintegral_ei(((c * (b + (a * z))) / a)))/a))`
  - Pair #120: `integrate(z^2*%e^(c*z)/(b+a*z),z)` — expected `((((-z+(c*(z^2)))*exp((c * z)))/((b*(c^2))+((a*(c^2))*z)))+-integrate(((((-b) + ((b * c) * z)) * exp((c * z))) / ((((b ^ 2) * (c ^ 2)) + (2 * (((a * b) * (c ^ 2)) * z))) + (((a ^ 2) * (c ^ 2)) * (z ^ 2)))), z))`, got `integrate((((z ^ 2) * exp((c * z))) / (b + (a * z))), z)`
  - Pair #121: `integrate(z*%e^(c*z)/(b+a*z)^2,z)` — expected `(((z*exp((c * z)))/((((b^2)*c)+(2*(((a*b)*c)*z)))+(((a^2)*c)*(z^2))))+integrate(((((-b) + (a * z)) * exp((c * z))) / (((((b ^ 3) * c) + (3 * (((a * (b ^ 2)) * c) * z))) + (3 * ((((a ^ 2) * b) * c) * (z ^ 2)))) + (((a ^ 3) * c) * (z ^ 3)))), z))`, got `(((b/a)*((exp((-((b * c) / a)))*expintegral_e(2, (-((c * (b + (a * z))) / a))))/(a*(b+(a*z)))))+((exp((-((b * c) / a)))*expintegral_ei(((c * (b + (a * z))) / a)))/(a^2)))`
  - Pair #122: `integrate(z^2*%e^(c*z)/(b+a*z)^2,z)` — expected `((((z^2)*exp((c * z)))/((((b^2)*c)+(2*(((a*b)*c)*z)))+(((a^2)*c)*(z^2))))+(-2*(b*integrate(((z * exp((c * z))) / (((((b ^ 3) * c) + (3 * (((a * (b ^ 2)) * c) * z))) + (3 * ((((a ^ 2) * b) * c) * (z ^ 2)))) + (((a ^ 3) * c) * (z ^ 3)))), z))))`, got `(((exp((c * z))/((a^2)*c))+-(((-b^2)*((exp((-((b * c) / a)))*expintegral_e(2, (-((c * (b + (a * z))) / a))))/(a*(b+(a*z)))))/(a^2)))+((((-2*b)*exp((-((b * c) / a))))*expintegral_ei(((c * (b + (a * z))) / a)))/(a^3)))`
  - Pair #123: `integrate(z^3*%e^(c*z)/(b+a*z)^2,z)` — expected `((((((-2*(b*z))+-(a*(z^2)))+((a*c)*(z^3)))*exp((c * z)))/((((a*(b^2))*(c^2))+(2*((((a^2)*b)*(c^2))*z)))+(((a^3)*(c^2))*(z^2))))+integrate(((((2 * (b ^ 2)) + (2 * (((b ^ 2) * c) * z))) * exp((c * z))) / (((((a * (b ^ 3)) * (c ^ 2)) + (3 * ((((a ^ 2) * (b ^ 2)) * (c ^ 2)) * z))) + (3 * ((((a ^ 3) * b) * (c ^ 2)) * (z ^ 2)))) + (((a ^ 4) * (c ^ 2)) * (z ^ 3)))), z))`, got `integrate((((z ^ 3) * exp((c * z))) / ((b + (a * z)) ^ 2)), z)`
  - Pair #124: `integrate(z^4*%e^(c*z)/(b+a*z)^2,z)` — expected `(integrate((((((((((2 * a) * (b ^ 2)) * c) - ((2 * (b ^ 3)) * (c ^ 2))) * z) - ((2 * (b ^ 3)) * c)) - ((4 * a) * (b ^ 2))) * (%e ^ (c * z))) / ((((((a ^ 5) * (c ^ 3)) * (z ^ 3)) + ((((3 * (a ^ 4)) * b) * (c ^ 3)) * (z ^ 2))) + ((((3 * (a ^ 3)) * (b ^ 2)) * (c ^ 3)) * z)) + (((a ^ 2) * (b ^ 3)) * (c ^ 3)))), z)+((((((-2*(((a^2)*c)*(z^3)))+(((a^2)*(c^2))*(z^4)))+((z^2)*((2*(a^2))+(-2*((a*b)*c)))))+(z*((4*(a*b))+(2*((b^2)*c)))))*exp((c * z)))/(((((a^2)*(b^2))*(c^3))+(2*((((a^3)*b)*(c^3))*z)))+(((a^4)*(c^3))*(z^2)))))`, got `integrate((((z ^ 4) * exp((c * z))) / ((b + (a * z)) ^ 2)), z)`
  - Pair #126: `integrate(z*%e^(c*z)/(b+a*z^2),z)` — expected `(((z*exp((c * z)))/((b*c)+((a*c)*(z^2))))+integrate(((((-b) + (a * (z ^ 2))) * exp((c * z))) / ((((b ^ 2) * c) + (2 * (((a * b) * c) * (z ^ 2)))) + (((a ^ 2) * c) * (z ^ 4)))), z))`, got `integrate(((z * exp((c * z))) / (b + (a * (z ^ 2)))), z)`
  - Pair #128: `integrate(z*%e^(c*z)/(b+a*z^2)^2,z)` — expected `(((z*exp((c * z)))/((((b^2)*c)+(2*(((a*b)*c)*(z^2))))+(((a^2)*c)*(z^4))))+integrate(((((-b) + (3 * (a * (z ^ 2)))) * exp((c * z))) / (((((b ^ 3) * c) + (3 * (((a * (b ^ 2)) * c) * (z ^ 2)))) + (3 * ((((a ^ 2) * b) * c) * (z ^ 4)))) + (((a ^ 3) * c) * (z ^ 6)))), z))`, got `integrate(((z * exp((c * z))) / ((b + (a * (z ^ 2))) ^ 2)), z)`
  - Pair #130: `integrate(z*%e^(d*z)/(c+b*z+a*z^2),z)` — expected `(((z*exp((d * z)))/(((c*d)+((b*d)*z))+((a*d)*(z^2))))+integrate(((((-c) + (a * (z ^ 2))) * exp((d * z))) / ((((((c ^ 2) * d) + (2 * (((b * c) * d) * z))) + (2 * (((a * b) * d) * (z ^ 3)))) + (((a ^ 2) * d) * (z ^ 4))) + ((z ^ 2) * (((b ^ 2) * d) + (2 * ((a * c) * d)))))), z))`, got `integrate(((z * exp((d * z))) / ((c + (b * z)) + (a * (z ^ 2)))), z)`
  - Pair #132: `integrate(z*%e^(d*z)/(c+b*z+a*z^2)^2,z)` — expected `(((z*exp((d * z)))/((((((c^2)*d)+(2*(((b*c)*d)*z)))+(2*(((a*b)*d)*(z^3))))+(((a^2)*d)*(z^4)))+((z^2)*(((b^2)*d)+(2*((a*c)*d))))))+integrate((((((-c) + (b * z)) + (3 * (a * (z ^ 2)))) * exp((d * z))) / ((((((((c ^ 3) * d) + (3 * (((b * (c ^ 2)) * d) * z))) + (3 * ((((a ^ 2) * b) * d) * (z ^ 5)))) + (((a ^ 3) * d) * (z ^ 6))) + ((z ^ 4) * ((3 * ((a * (b ^ 2)) * d)) + (3 * (((a ^ 2) * c) * d))))) + ((z ^ 3) * (((b ^ 3) * d) + (6 * (((a * b) * c) * d))))) + ((z ^ 2) * ((3 * (((b ^ 2) * c) * d)) + (3 * ((a * (c ^ 2)) * d)))))), z))`, got `integrate(((z * exp((d * z))) / (((c + (b * z)) + (a * (z ^ 2))) ^ 2)), z)`

### `rtest_limit.mac`
- **Top unsupported:** `lisp:?foo` (1)
- **Sample mismatches:**
  - Pair #36: `limit(atanh(a-1)-log(a)/2,a,0,'plus),logarc:true` — expected `(-1/2*ln(2))`, got `limit((atanh(((-1) + a))+(-1/2*ln(a))),a,0,plus)`
  - Pair #44: `limit((x/log(x))*(x^(1/x)-1),x,inf)` — expected `1`, got `inf`
  - Pair #104: `limit((%pi*4^N*N!^2)/(2*2^(2*N)*gamma(N+1/2)*gamma(N+3/2)), N, inf)` — expected `(1/2*%pi)`, got `limit((((((1/2*(2^(-2*N)))*(4^N))*%pi)*((N)!^2))/(gamma((1/2 + N))*gamma((3/2 + N)))),N,inf)`
  - Pair #118: `tex (t[1], false)` — expected `$$t_{1}$$
`, got `tex(t[1],false)`
  - Pair #119: `(foo : x[1]^2, tex (foo, false))` — expected `"$$x_{1}^2$$
"`, got `ERR(runtime error: invalid binary operands: x[1], 2)`
  - Pair #120: `limit((%pi*N^(2*N+1)*2^(2*N))/((2*N-1)^(2*N)*(2*%e*N+%e)), N, inf)` — expected `(1/2*%pi)`, got `limit((((((2^(2*N))*%pi)*(N^(1+(2*N))))*((-1+(2*N))^(-2*N)))/(%e+(2*(%e*N)))),N,inf)`
  - Pair #124: `limit(((expintegral_ei(x)/%e^x)*x-1)*x,x,inf)` — expected `1`, got `minf`
  - Pair #126: `limit(1/(1-factorial(x)), x, 0, minus)` — expected `minf`, got `limit((1/(1+-factorial(x))),x,0,minus)`
  - Pair #127: `limit(1/(1-factorial(x)), x, 0, plus)` — expected `inf`, got `limit((1/(1+-factorial(x))),x,0,plus)`
  - Pair #131: `limit(1/psi[1](x), x, inf)` — expected `inf`, got `limit((1/psi[1](x)),x,inf)`

### `rtest_taylor.mac`
- **Sample mismatches:**
  - Pair #20: `ratdisrep(taylor(1 + sqrt(6) * x + %pi*x^2,x,-%phi,9))` — expected `((((1+-(%phi*sqrt(6)))+(%pi*(1+%phi)))+(%pi*((%phi+x)^2)))+((%phi+x)*(sqrt(6)+(-2*(%phi*%pi)))))`, got `((((1+(%pi*(%phi^2)))+-(%phi*sqrt(6)))+(%pi*((%phi+x)^2)))+((%phi+x)*(sqrt(6)+(-2*(%phi*%pi)))))`
  - Pair #36: `ratdisrep(tp^2 - x * (x-1))` — expected `0`, got `(-(x*(-1+x))+(taylor(sqrt((x * ((-1) + x))), x, 1, 5)^2))`
  - Pair #47: `trigsimp(taylor(sin(x + x^2) / cos(x + x^2),x, %pi/6,10) - taylor(tan(x + x^2),x, %pi/6,10))` — expected `0`, got `(call:taylor((sin((x + (x ^ 2))) / cos((x + (x ^ 2)))),x,(1/6 * %pi),10)+-call:taylor(tan((x + (x ^ 2))),x,(1/6 * %pi),10))`
  - Pair #55: `trigsimp(taylor(sinh(x) / cosh(x),x, 1/6,10) - taylor(tanh(x),x, 1/6,10))` — expected `0`, got `(call:taylor((sinh(x) / cosh(x)),x,1/6,10)+-call:taylor(tanh(x),x,1/6,10))`
  - Pair #56: `trigsimp(taylor(sinh(x + x^2) / cosh(x + x^2),x, %pi/6,10) - taylor(tanh(x + x^2),x, %pi/6,10))` — expected `0`, got `(call:taylor((sinh((x + (x ^ 2))) / cosh((x + (x ^ 2)))),x,(1/6 * %pi),10)+-call:taylor(tanh((x + (x ^ 2))),x,(1/6 * %pi),10))`
  - Pair #78: `taylor(jacobi_sn(x,k)^2,x,0,19) - taylor((1 - jacobi_cn(2*x,k))/(1 + jacobi_dn(2*x,k)),x,0,19)` — expected `0`, got `(((((((((((x^2)+((x^4)*(-1/3+(-1/3*k))))+((x^6)*(((1/60+(7/30*k))+(1/60*(k^2)))+((-1/6+(-1/6*k))^2))))+((x^8)*((((-1/2520+(-3/56*k))+(-3/56*(k^2)))+(-1/2520*(k^3)))+(2*((-1/6+(-1/6*k))*((1/120+(7/60*k))+(1/120*(k^2))))))))+((x^10)*((((((1/181440+(307/45360*k))+(913/30240*(k^2)))+(307/45360*(k^3)))+(1/181440*(k^4)))+(((1/120+(7/60*k))+(1/120*(k^2)))^2))+(2*((-1/6+(-1/6*k))*(((-1/5040+(-3/112*k))+(-3/112*(k^2)))+(-1/5040*(k^3))))))))+((x^12)*(((((((-1/19958400+(-11069/19958400*k))+(-82913/9979200*(k^2)))+(-82913/9979200*(k^3)))+(-11069/19958400*(k^4)))+(-1/19958400*(k^5)))+(2*(((1/120+(7/60*k))+(1/120*(k^2)))*(((-1/5040+(-3/112*k))+(-3/112*(k^2)))+(-1/5040*(k^3))))))+(2*((-1/6+(-1/6*k))*((((1/362880+(307/90720*k))+(913/60480*(k^2)))+(307/90720*(k^3)))+(1/362880*(k^4))))))))+((x^14)*(((((((((1/3113510400+(16607/518918400*k))+(1498117/1037836800*(k^2)))+(3295067/778377600*(k^3)))+(1498117/1037836800*(k^4)))+(16607/518918400*(k^5)))+(1/3113510400*(k^6)))+((((-1/5040+(-3/112*k))+(-3/112*(k^2)))+(-1/5040*(k^3)))^2))+(2*(((1/120+(7/60*k))+(1/120*(k^2)))*((((1/362880+(307/90720*k))+(913/60480*(k^2)))+(307/90720*(k^3)))+(1/362880*(k^4))))))+(2*((-1/6+(-1/6*k))*(((((-1/39916800+(-11069/39916800*k))+(-82913/19958400*(k^2)))+(-82913/19958400*(k^3)))+(-11069/39916800*(k^4)))+(-1/39916800*(k^5))))))))+((x^16)*((((((((((-1/653837184000+(-896803/653837184000*k))+(-3524081/19813248000*(k^2)))+(-834687179/653837184000*(k^3)))+(-834687179/653837184000*(k^4)))+(-3524081/19813248000*(k^5)))+(-896803/653837184000*(k^6)))+(-1/653837184000*(k^7)))+(2*((((-1/5040+(-3/112*k))+(-3/112*(k^2)))+(-1/5040*(k^3)))*((((1/362880+(307/90720*k))+(913/60480*(k^2)))+(307/90720*(k^3)))+(1/362880*(k^4))))))+(2*(((1/120+(7/60*k))+(1/120*(k^2)))*(((((-1/39916800+(-11069/39916800*k))+(-82913/19958400*(k^2)))+(-82913/19958400*(k^3)))+(-11069/39916800*(k^4)))+(-1/39916800*(k^5))))))+(2*((-1/6+(-1/6*k))*((((((1/6227020800+(16607/1037836800*k))+(1498117/2075673600*(k^2)))+(3295067/1556755200*(k^3)))+(1498117/2075673600*(k^4)))+(16607/1037836800*(k^5)))+(1/6227020800*(k^6))))))))+((x^18)*((((((((((((1/177843714048000+(1008907/22230464256000*k))+(147498251/8892185702400*(k^2)))+(842002219/3175780608000*(k^3)))+(54822510947/88921857024000*(k^4)))+(842002219/3175780608000*(k^5)))+(147498251/8892185702400*(k^6)))+(1008907/22230464256000*(k^7)))+(1/177843714048000*(k^8)))+(((((1/362880+(307/90720*k))+(913/60480*(k^2)))+(307/90720*(k^3)))+(1/362880*(k^4)))^2))+(2*((((-1/5040+(-3/112*k))+(-3/112*(k^2)))+(-1/5040*(k^3)))*(((((-1/39916800+(-11069/39916800*k))+(-82913/19958400*(k^2)))+(-82913/19958400*(k^3)))+(-11069/39916800*(k^4)))+(-1/39916800*(k^5))))))+(2*(((1/120+(7/60*k))+(1/120*(k^2)))*((((((1/6227020800+(16607/1037836800*k))+(1498117/2075673600*(k^2)))+(3295067/1556755200*(k^3)))+(1498117/2075673600*(k^4)))+(16607/1037836800*(k^5)))+(1/6227020800*(k^6))))))+(2*((-1/6+(-1/6*k))*(((((((-1/1307674368000+(-896803/1307674368000*k))+(-3524081/39626496000*(k^2)))+(-834687179/1307674368000*(k^3)))+(-834687179/1307674368000*(k^4)))+(-3524081/39626496000*(k^5)))+(-896803/1307674368000*(k^6)))+(-1/1307674368000*(k^7))))))))+((x^20)*(((((((((((((-1/60822550204416000+(-24213779/20274183401472000*k))+(-562099093/460776895488000*(k^2)))+(-29810189221/724077978624000*(k^3)))+(-1994352823373/10137091700736000*(k^4)))+(-1994352823373/10137091700736000*(k^5)))+(-29810189221/724077978624000*(k^6)))+(-562099093/460776895488000*(k^7)))+(-24213779/20274183401472000*(k^8)))+(-1/60822550204416000*(k^9)))+(2*(((((1/362880+(307/90720*k))+(913/60480*(k^2)))+(307/90720*(k^3)))+(1/362880*(k^4)))*(((((-1/39916800+(-11069/39916800*k))+(-82913/19958400*(k^2)))+(-82913/19958400*(k^3)))+(-11069/39916800*(k^4)))+(-1/39916800*(k^5))))))+(2*((((-1/5040+(-3/112*k))+(-3/112*(k^2)))+(-1/5040*(k^3)))*((((((1/6227020800+(16607/1037836800*k))+(1498117/2075673600*(k^2)))+(3295067/1556755200*(k^3)))+(1498117/2075673600*(k^4)))+(16607/1037836800*(k^5)))+(1/6227020800*(k^6))))))+(2*(((1/120+(7/60*k))+(1/120*(k^2)))*(((((((-1/1307674368000+(-896803/1307674368000*k))+(-3524081/39626496000*(k^2)))+(-834687179/1307674368000*(k^3)))+(-834687179/1307674368000*(k^4)))+(-3524081/39626496000*(k^5)))+(-896803/1307674368000*(k^6)))+(-1/1307674368000*(k^7))))))+(2*((-1/6+(-1/6*k))*((((((((1/355687428096000+(1008907/44460928512000*k))+(147498251/17784371404800*(k^2)))+(842002219/6351561216000*(k^3)))+(54822510947/177843714048000*(k^4)))+(842002219/6351561216000*(k^5)))+(147498251/17784371404800*(k^6)))+(1008907/44460928512000*(k^7)))+(1/355687428096000*(k^8))))))))-taylor(((1 + (-jacobi_cn((2 * x), k))) / (1 + jacobi_dn((2 * x), k))), x, 0, 19))`
  - Pair #79: `taylor(jacobi_cn(x,k)^2,x,0,19)-taylor((jacobi_cn(2*x,k) + jacobi_dn(2*x,k))/(1 + jacobi_dn(2*x,k)),x,0,19)` — expected `0`, got `((((((((((1+-(x^2))+((x^4)*(1/3+(1/3*k))))+((x^6)*(((-1/360+(-11/90*k))+(-2/45*(k^2)))+-(1/24+(1/6*k)))))+((x^8)*(((((1/20160+(17/840*k))+(19/420*(k^2)))+(1/315*(k^3)))+((1/24+(1/6*k))^2))+-((-1/720+(-11/180*k))+(-1/45*(k^2))))))+((x^10)*((((((-1/1814400+(-461/226800*k))+(-641/37800*(k^2)))+(-247/28350*(k^3)))+(-2/14175*(k^4)))+-(((1/40320+(17/1680*k))+(19/840*(k^2)))+(1/630*(k^3))))+(2*((1/24+(1/6*k))*((-1/720+(-11/180*k))+(-1/45*(k^2))))))))+((x^12)*(((((((67/239500800+(13831/11975040*k))+(181333/14968800*(k^2)))+(20171/1871100*(k^3)))+(1079/935550*(k^4)))+(2/467775*(k^5)))+(((-1/720+(-11/180*k))+(-1/45*(k^2)))^2))+(2*((1/24+(1/6*k))*(((1/40320+(17/1680*k))+(19/840*(k^2)))+(1/630*(k^3))))))))+((x^14)*((((((((-23/10897286400+(-415153/5448643200*k))+(-6385831/2724321600*(k^2)))+(-160763/28378350*(k^3)))+(-86531/42567525*(k^4)))+(-4174/42567525*(k^5)))+(-4/42567525*(k^6)))+(2*(((-1/720+(-11/180*k))+(-1/45*(k^2)))*(((1/40320+(17/1680*k))+(19/840*(k^2)))+(1/630*(k^3))))))+(2*((1/24+(1/6*k))*((((-1/3628800+(-461/453600*k))+(-641/75600*(k^2)))+(-247/56700*(k^3)))+(-1/14175*(k^4))))))))+((x^16)*((((((((((11/951035904000+(2410141/653837184000*k))+(34792049/108972864000*(k^2)))+(13613939/7429968000*(k^3)))+(9855779/5837832000*(k^4)))+(494579/1702701000*(k^5)))+(1499/232186500*(k^6)))+(1/638512875*(k^7)))+((((1/40320+(17/1680*k))+(19/840*(k^2)))+(1/630*(k^3)))^2))+(2*(((-1/720+(-11/180*k))+(-1/45*(k^2)))*((((-1/3628800+(-461/453600*k))+(-641/75600*(k^2)))+(-247/56700*(k^3)))+(-1/14175*(k^4))))))+(2*((1/24+(1/6*k))*(((((1/479001600+(8303/119750400*k))+(10883/5987520*(k^2)))+(601/187110*(k^3)))+(1013/1871100*(k^4)))+(1/467775*(k^5))))))))+((x^18)*(((((((((((-1/20786927616000+(-1702529/12504636144000*k))+(-408432397/12504636144000*(k^2)))+(-256879177/625231807200*(k^3)))+(-237392417/284196276000*(k^4)))+(-71477603/195384939750*(k^5)))+(-3216914/97692469875*(k^6)))+(-32836/97692469875*(k^7)))+(-2/97692469875*(k^8)))+(2*((((1/40320+(17/1680*k))+(19/840*(k^2)))+(1/630*(k^3)))*((((-1/3628800+(-461/453600*k))+(-641/75600*(k^2)))+(-247/56700*(k^3)))+(-1/14175*(k^4))))))+(2*(((-1/720+(-11/180*k))+(-1/45*(k^2)))*(((((1/479001600+(8303/119750400*k))+(10883/5987520*(k^2)))+(601/187110*(k^3)))+(1013/1871100*(k^4)))+(1/467775*(k^5))))))+(2*((1/24+(1/6*k))*((((((-1/87178291200+(-24911/7264857600*k))+(-239011/908107200*(k^2)))+(-104417/85135050*(k^3)))+(-84647/113513400*(k^4)))+(-1361/28378350*(k^5)))+(-2/42567525*(k^6))))))))-taylor(((jacobi_cn((2 * x), k) + jacobi_dn((2 * x), k)) / (1 + jacobi_dn((2 * x), k))), x, 0, 19))`
  - Pair #93: `taylor(log(gamma(x)),x,0,5)` — expected `(((((-(%gamma*x)+(1/12*((%pi^2)*(x^2))))+(1/360*((%pi^4)*(x^4))))+(-1/3*((x^3)*zeta(3))))+(-1/5*((x^5)*zeta(5))))+-ln(x))`, got `taylor(ln(gamma(x)),x,0,5)`
  - Pair #94: `taylor(gamma_incomplete(1/2,z), z, 0, 9)` — expected `(((((((((sqrt(%pi)+(-2*sqrt(z)))+(2/3*(z^3/2)))+(-1/5*(z^5/2)))+(1/21*(z^7/2)))+(-1/108*(z^9/2)))+(1/660*(z^11/2)))+(-1/4680*(z^13/2)))+(1/37800*(z^15/2)))+(-1/342720*(z^17/2)))`, got `taylor(gamma_incomplete(1/2,z),z,0,9)`
  - Pair #95: `taylor(gamma_incomplete_lower(1/2,z), z, 0, 9)` — expected `(((((((((2*sqrt(z))+(-2/3*(z^3/2)))+(1/5*(z^5/2)))+(-1/21*(z^7/2)))+(1/108*(z^9/2)))+(-1/660*(z^11/2)))+(1/4680*(z^13/2)))+(-1/37800*(z^15/2)))+(1/342720*(z^17/2)))`, got `taylor(gamma_incomplete_lower(1/2,z),z,0,9)`

### `rtest_sign.mac`
- **Sample mismatches:**
  - Pair #5: `sign(-1.0b0)` — expected `neg`, got `pnz`
  - Pair #8: `sign(0.0b0)` — expected `zero`, got `pnz`
  - Pair #11: `sign(1.0b0)` — expected `pos`, got `pnz`
  - Pair #94: `create_list(errcatch(sign(x^y)),
            x, [xpos, xneg, xpz, xnz, xpn, xzero, xpnz],
            y, [xpos, xneg, xpz, xnz, xpn, xzero, xpnz, xeven, xodd])` — expected `[[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pn],[pn],[pn],[pn],[pn],[pos],[pn],[pos],[neg],[pz],[pos],[pz],[pos],[pz],[pos],[pz],[pz],[pz],[pnz],[pn],[pnz],[pn],[pnz],[pos],[pnz],[pz],[nz],[pn],[pn],[pn],[pn],[pn],[pos],[pn],[pos],[pn],[zero],[],[zero],[],[zero],[],[zero],[zero],[zero],[pnz],[pn],[pnz],[pn],[pnz],[pos],[pnz],[pz],[pnz]]`, got `[[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pn],[pn],[pn],[pn],[pn],[pos],[pn],[pos],[neg],[pz],[pos],[pz],[pos],[pnz],[pz],[pnz],[pz],[pz],[pnz],[pnz],[pnz],[pnz],[pnz],[pos],[pnz],[pz],[nz],[pnz],[pnz],[pnz],[pnz],[pnz],[pz],[pnz],[pz],[pnz],[zero],[],[pnz],[],[pnz],[],[pnz],[pnz],[pnz],[pnz],[pnz],[pnz],[pnz],[pnz],[pz],[pnz],[pz],[pnz]]`
  - Pair #115: `sqrt(a/(xx-1)^2)` — expected `(sqrt(a)/(1+-xx))`, got `sqrt((a / (((-1) + xx) ^ 2)))`
  - Pair #120: `csign(-1.0b0)` — expected `neg`, got `pnz`
  - Pair #123: `csign(0.0b0)` — expected `zero`, got `pnz`
  - Pair #126: `csign(1.0b0)` — expected `pos`, got `pnz`
  - Pair #145: `csign(x^2 + 2 * x * y + y^2 + 1)` — expected `pos`, got `pnz`
  - Pair #217: `create_list(errcatch(csign(x^y)),
            x, [xpos, xneg, xpz, xnz, xpn, xzero, xpnz, ximag, xcomplex],
            y, [xpos, xneg, xpz, xnz, xpn, xzero, xpnz, xeven, xodd, ximag, xcomplex])` — expected `[[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pos],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[pos],[complex],[pos],[neg],[complex],[complex],[pz],[pos],[pz],[pos],[pz],[pos],[pz],[pz],[pz],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[pos],[complex],[pz],[nz],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[pos],[complex],[pos],[pn],[complex],[complex],[zero],[],[zero],[],[zero],[],[zero],[zero],[zero],[zero],[zero],[complex],[complex],[complex],[complex],[complex],[pos],[complex],[pz],[pnz],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[pos],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[pos],[complex],[complex],[complex],[complex],[complex]]`, got `[[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pos],[pos],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[pos],[complex],[pos],[neg],[complex],[complex],[pz],[pnz],[pz],[pnz],[pnz],[pz],[pnz],[pz],[pz],[complex],[complex],[pnz],[pnz],[pnz],[pnz],[pnz],[pos],[pnz],[pz],[nz],[complex],[complex],[pnz],[pnz],[pnz],[pnz],[pnz],[pz],[pnz],[pz],[pnz],[complex],[complex],[zero],[],[pnz],[],[pnz],[],[pnz],[pnz],[pnz],[complex],[complex],[pnz],[pnz],[pnz],[pnz],[pnz],[pz],[pnz],[pz],[pnz],[complex],[complex],[pnz],[pnz],[pnz],[pnz],[pnz],[pz],[pnz],[pz],[imaginary],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex],[complex]]`

### `rtest_laplace.mac`
- **Top unsupported:** `expected_parse_error` (24), `fn:mycompare` (12), `syntax:if_expr` (6), `cas_none:laplace` (5), `fn:makefact` (5), `fn:assuming` (2), `fn:ev` (2), `fn:pwilt` (2), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (2), `fn:killcontext` (1)
- **Sample mismatches:**
  - Pair #98: `laplace (t^(v*%i), t, s)` — expected `s^((-%i*v)-1)*gamma(%i*v+1)`, got `(gamma(((v * %i) + 1)) / (s ^ ((v * %i) + 1)))`
  - Pair #111: `contexts` — expected `[initial,global]`, got `contexts`

### `rtestode.mac`
- **Top unsupported:** `expected_parse_error` (12), `cas_none:ode2` (10), `fn:ratsimp` (7), `fn:atvalue` (4), `fn:ic2` (2), `unsupported_relation` (2), `fn:kappa` (1), `fn:remove` (1), `parse_error:Syntax { message: "Unexpected remaining input", remaining: ": exp(t/2) * sin(t) * sin(sqrt(3) * t/2)" }` (1), `unsupported:declare` (1)
- **Sample mismatches:**
  - Pair #11: `ode2((3*x^2+4*x+2)=(2*y-1)*'diff(y,x), y, x)` — expected `y^2-y = x^3+2*x^2+2*x+%c`, got `((1/2 * (y ^ 2)) + (-1/2 * y)) = ((((1/2 * (x ^ 3)) + (x ...`
  - Pair #14: `method` — expected `exact`, got `separable`
  - Pair #16: `method` — expected `exact`, got `separable`
  - Pair #17: `intfactor` — expected `exp(2*y)/y`, got `intfactor`
  - Pair #48: `method` — expected `variationofparameters`, got `bessel`
  - Pair #49: `yp` — expected `exp(x)/4`, got `yp`
  - Pair #51: `method` — expected `freeofy`, got `bessel`
  - Pair #53: `method` — expected `freeofx`, got `bessel`
  - Pair #57: `method` — expected `xformtoconstcoeff`, got `bessel`
  - Pair #61: `method` — expected `xformtoconstcoeff`, got `bessel`

### `rtest_algsys.mac`
- **Top unsupported:** `cas_none:algsys` (11), `expr_too_large` (4), `fn:ratsimp` (4), `fn:float` (2), `cas_none:float` (1), `fn:freeof` (1), `fn:map` (1), `fn:subst` (1)
- **Sample mismatches:**
  - Pair #6: `block([%rnum:0], algsys([x+10*y,z+w,(z-2*z)^2,(z-w)^2],[w...` — expected `[[w = 0, x = %r1 , y = -(%r1/10), z = 0]]`, got `[[w = 0, x = ((-10) * %r1), y = %r1, z = 0]]`
  - Pair #16: `algsys([4*x^2-y^2=12,x*y-x=2],[x,y])` — expected `[[x = 2, y = 2], [x = 0.5202594388652008*%i - 0.133124035...`, got `[[x = 2, y = 2]]`
  - Pair #17: `block( [ %rnum:0, f1:2*x*(1-l1)-2*(x-1)*l2, f2:l2-l1, f3:...` — expected `[[x = 0, y = %r1, l1 = 0, l2 = 0], [x = 1, y = 0, l1 = 1,...`, got `[[x = 0, y = 1, l1 = 0, l2 = 0], [x = 0, y = %r1, l1 = 0,...`
  - Pair #20: `block( [%rnum:0], algsys([g526+((sqrt(a^2+4)-a)/2+a)*g525...` — expected `[[g525 = %r1,g526 = -((%r1*sqrt(a^2+4)+%r1*a)/2)]]`, got `[[g525 = 0, g526 = 0]]`
  - Pair #21: `block( [%rnum:0], algsys([g625+(a-(sqrt(a^2+4)+a)/2)*g624...` — expected `[[g624 = %r1,g625 = (%r1*sqrt(a^2+4)-%r1*a)/2]]`, got `[[g624 = 0, g625 = 0]]`
  - Pair #27: `algsys([(x-x0)^2+(y-y0)^2=r^2,(x-x1)^2+(y-y1)^2=r^2],[x,y])` — expected `[]`, got `[[x = (((((((((((((1/2 * (x0 ^ 4)) + ((-1) * ((x0 ^ 3) * ...`
  - Pair #30: `algsys([x^2+y^2-d^2, (x-h)^2+(y-k)^2-s^2], [x,y])` — expected `[]`, got `[[x = ((((((1/2 * ((d ^ 2) * (h ^ 2))) + (1/2 * (h ^ 4)))...`
  - Pair #55: `block([%rnum:0], algsys(eqs:[b*c+a^2-1=0,b*d+a*b=0,c*d+a*...` — expected `[[a = -sqrt(1-%r1*%r2), b = %r1, c = %r2, d = sqrt(1-%r1*...`, got `[[a = (-1), b = 0, c = 0, d = (-1)], [a = (-1), b = 0, c ...`
  - Pair #56: `block([%rnum:0], algsys(eqs:[b*c+a^2,b*d+a*b,c*d+a*c,d^2+...` — expected `[[a = -sqrt(-%r1*%r2), b = %r1, c = %r2, d = sqrt(-%r1*%r...`, got `[[a = 0, b = 0, c = 0, d = 0], [a = 0, b = 0, c = %r1, d ...`
  - Pair #71: `block([%rnum:0],algsys([a*b*c-d*e*f],[a,b,c,d,e,f]))` — expected `[[a = (%r3*%r4*%r5)/(%r1*%r2),b = %r1,c = %r2,d = %r3,e =...`, got `[[a = (((%r3 * %r4) * %r5) / (%r1 * %r2)), b = %r1, c = %...`

### `rtest_abs.mac`
- **Sample mismatches:**
  - Pair #30: `abs(zip * x)` — expected `0`, got `(zip*abs(x))`
  - Pair #41: `abs(conjugate(z))` — expected `abs(z)`, got `abs(conjugate(z))`
  - Pair #42: `abs(exp(z))` — expected `exp(realpart(z))`, got `exp(z)`
  - Pair #48: `abs([a]), listarith : true` — expected `[(1+a)]`, got `[abs(a)]`
  - Pair #52: `(remrule(abs, first(abs_rules)), remrule(abs, second(abs_rules)),0)` — expected `0`, got `ERR(runtime error: second: index out of bounds)`
  - Pair #58: `'abs(1)` — expected `1`, got `abs(1)`
  - Pair #59: `'abs(1+x^2)` — expected `(1+(x^2))`, got `abs((1+(x^2)))`
  - Pair #60: `'abs(abs(x))` — expected `abs(x)`, got `abs(abs(x))`
  - Pair #61: `ratsubst(x,x^2,abs(1+x^3))` — expected `(1+(x^2))`, got `abs((1 + (x ^ 3)))`
  - Pair #65: `abs(signum(1/x))` — expected `1`, got `abs(signum((1 / x)))`

### `rtest_atan2.mac`
- **Sample mismatches:**
  - Pair #30: `atan2(sin(x), cos(x))` — expected `(x+(-2*(%pi*ceiling(((1/2 * ((-%pi) + x)) / %pi)))))`, got `atan2(sin(x), cos(x))`
  - Pair #39: `integrate(atan2(sin(x),cos(x)),x,0,9*%pi)` — expected `(1/2*(%pi^2))`, got `integrate(atan2(sin(x), cos(x)),x,0,(9*%pi))`
  - Pair #59: `block([ans], 
  assume(equal(x,0)),
  ans : errcatch(atan2(x,x)),
  forget(equal(x,0)),
  ans)` — expected `[]`, got `[atan2(x, x)]`
  - Pair #63: `block([ans : atan2(inf,inf)],
  [inpart(ans,0), args(ans)])` — expected `[atan2,[inf,inf]]`, got `[*,[1/4,%pi]]`
  - Pair #64: `'atan2(9,0)` — expected `(1/2*%pi)`, got `atan2(9,0)`
  - Pair #65: `integrate(sin(t)*atan2(2*sin(t),1-2*cos(t)),t,0,%pi)` — expected `(1/4*%pi)`, got `integrate((atan2((2 * sin(t)), (1 + ((-2) * cos(t))))*sin(t)),t,0,%pi)`
  - Pair #66: `integrate(atan2(sin(x), cos(x)), x, 0, 9*%pi)` — expected `(1/2*(%pi^2))`, got `integrate(atan2(sin(x), cos(x)),x,0,(9*%pi))`

### `rtest_log.mac`
- **Top unsupported:** `expected_parse_error` (32), `fn:log` (28), `fn:subst` (6), `parse_error` (6), `fn:close_to` (4), `fn:makelist` (4), `fn:determinant` (3), `cas_none:ode2` (2), `cas_none:limit` (1), `defint_unevaluated` (1)
- **Sample mismatches:**
  - Pair #6: `log([exp(1), exp(2), exp(-2), exp(n), exp(n+2)])` — expected `[1, 2, -2, n, n+2]`, got `ln(matrix([exp(1), exp(2), exp((-2)), exp(n), exp((n + 2)...`
  - Pair #8: `log([1, 1.0, 1.0b0])` — expected `[0, 0.0, 0.0b0]`, got `ln(matrix([1, 1, 1]))`
  - Pair #27: `taylor(log(1+x),x,inf,3)` — expected `+log(x)+1/x-1/(2*x^2)+1/(3*x^3)`, got `ln((1 + x))`
  - Pair #44: `domain` — expected `real`, got `domain`
  - Pair #45: `logexpand` — expected `true`, got `logexpand`
  - Pair #95: `integrate(z^(v-1)*log(z),z)` — expected `z^v*log(z)/v-z^v/v^2`, got `integrate(((z ^ (v - 1)) * ln(z)), z)`
  - Pair #105: `radcan(diff(integrate(1/z*log((a+b*z)/(c+d*z))^2,z), z) -...` — expected `0`, got `(((z * diff(integrate(((ln(((a + (b * z)) / (c + (d * z))...`

### `rtest_power.mac`
- **Top unsupported:** `cas_none:limit` (9), `fn:hgfred` (3), `fn:supcontext` (1), `unsupported:declare` (1)
- **Sample mismatches:**
  - Pair #4: `errcatch(0^[0, 0.0, 0.0b0])` — expected `[]`, got `[(0 ^ matrix([0, 0, 0]))]`
  - Pair #5: `z^[0, 0.0, 0.0b0]` — expected `[1, 1.0, 1.0b0]`, got `(z ^ matrix([0, 0, 0]))`
  - Pair #7: `z^[1, 1.0, 1.0b0]` — expected `[z, z^1.0, z^1.0b0]`, got `(z ^ matrix([1, 1, 1]))`
  - Pair #9: `[0, 0.0, 0.0b0]^a` — expected `[0, 0.0, 0.0b0]`, got `(matrix([0, 0, 0]) ^ a)`
  - Pair #10: `0^[(a+%i),(2+%i)]` — expected `[0,0]`, got `(0 ^ matrix([(a + %i), (2 + %i)]))`
  - Pair #11: `errcatch([0, 0.0, 0.0b0]^(-a))` — expected `[]`, got `[(matrix([0, 0, 0]) ^ (-a))]`
  - Pair #14: `errcatch([0, 0.0, 0.0b0]^j)` — expected `[]`, got `[(matrix([0, 0, 0]) ^ j)]`
  - Pair #15: `errcatch([0, 0.0, 0.0b0]^(%i*(x+y)))` — expected `[]`, got `[(matrix([0, 0, 0]) ^ (%i * (x + y)))]`
  - Pair #16: `[1, 1.0, 1.0b0]^z` — expected `[1, 1.0, 1.0b0]`, got `(matrix([1, 1, 1]) ^ z)`
  - Pair #17: `(-1)^[z, j, x, n, odd, even, 2*odd, even+1]` — expected `[(-1)^z, (-1)^j, (-1)^x, (-1)^n, -1, 1, 1, -1]`, got `((-1) ^ matrix([z, j, x, n, odd, even, (2 * odd), (even +...`

### `rtest_sqrt.mac`
- **Sample mismatches:**
  - Pair #4: `sqrt([-1, -1.0, -1.0b0])` — expected `[%i,%i,(1b0*%i)]`, got `[%i,%i,sqrt((-1b0))]`
  - Pair #9: `limit([sqrt(inf), sqrt(-inf), sqrt(minf), sqrt(-minf), sqrt(infinity)])` — expected `[inf,infinity,infinity,inf,infinity]`, got `[inf,infinity,infinity,limit(sqrt((-minf))),infinity]`
  - Pair #24: `closeto(
  sqrt(0.5b0),
  0.707106781186547524400844362104849039284835937688474036588339868995366239b0,
  1.0b-72)` — expected `true`, got `2.440084436210485b-17`
  - Pair #26: `closeto(
  sqrt(0.5b0*%i),
  0.500000000000000000000000000000000000000000000000000000000000000000000000b0 +
  0.500000000000000000000000000000000000000000000000000000000000000000000000b0*%i,
  1.0b-72)` — expected `true`, got `abs((((-5b-1) + (-(5b-1 * %i))) + (sqrt(%i) * sqrt(5b-1))))`
  - Pair #43: `taylor(sqrt(x), x, inf, 2)` — expected `sqrt(x)`, got `taylor(sqrt(x),x,inf,2)`
  - Pair #46: `ode2('diff(y,x)-y/(2*x), y, x)` — expected `y = (%c*sqrt(x))`, got `false`
  - Pair #47: `ode2(4*'diff(y,x,2)*x^2+y, y, x)` — expected `y = (sqrt(x)*(%k1+(1/2*(%k2*ln(x)))))`, got `false`
  - Pair #49: `ode2('diff(y,x)-'diff(g(x),x)/(2*g(x))*y, y,x)` — expected `y = (%c*sqrt(g(x)))`, got `false`
  - Pair #50: `ode2('diff(y,x)-('diff(g(x),x)/(2*g(x))+'diff(h(x),x)/h(x))*y, y, x), expand` — expected `y = ((%c*sqrt(g(x)))*h(x))`, got `false`
  - Pair #68: `sqrt([%i/x, %i/xp, %i/xn, %i/(xn-2), %i/(xp+2)])` — expected `[sqrt((%i / x)),((-1^1/4)/sqrt(xp)),(sqrt((-%i))/sqrt((-xn))),(sqrt((-%i))/sqrt((2 + (-xn)))),((-1^1/4)/sqrt((2 + xp)))]`, got `[sqrt((%i / x)),sqrt((%i / xp)),sqrt((%i / xn)),sqrt((%i / ((-2) + xn))),sqrt((%i / (2 + xp)))]`

### `rtest_signum.mac`
- **Top unsupported:** `expected_parse_error` (39), `fn:signum` (27), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (22), `fn:map` (4), `fn:rectform` (2), `fn:factor` (1), `fn:facts` (1), `fn:imagpart` (1), `parse_error` (1)
- **Sample mismatches:**
  - Pair #64: `integrate(unit_step(x),x)` — expected `(x + abs(x))/2`, got `integrate(unit_step(x), x)`
  - Pair #65: `integrate(unit_step(x),x)` — expected `(x + abs(x))/2`, got `integrate(unit_step(x), x)`
  - Pair #66: `integrate(-unit_step(-x),x)` — expected `(abs(x)-x)/2`, got `(-integrate(unit_step((-x)), x))`
  - Pair #109: `contexts` — expected `[initial, global]`, got `contexts`

### `rtest_maxmin.mac`
- **Top unsupported:** `expected_parse_error` (47), `fn:max` (24), `fn:min` (8), `fn:newcontext` (7), `fn:compare` (3), `fn:ratsubst` (2), `parse_error` (2), `fn:length` (1), `fn:load` (1), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: " - max(6,x)" }` (1)
- **Sample mismatches:**
  - Pair #59: `errcatch(maxmin_effort : 2/3)` — expected `[]`, got `[2/3]`
  - Pair #60: `is(maxmin_effort = xxx)` — expected `true`, got `unknown`
  - Pair #62: `is(maxmin_effort = xxx)` — expected `true`, got `unknown`
  - Pair #113: `values` — expected `[]`, got `values`
  - Pair #114: `contexts` — expected `[initial,global]`, got `contexts`

### `rtest_allnummod.mac`
- **Top unsupported:** `expected_parse_error` (78), `fn:floor` (77), `fn:featurep` (73), `fn:ceiling` (56), `fn:max` (47), `fn:min` (40), `fn:rationalize` (30), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (22), `fn:charfun` (15), `fn:mod` (12)
- **Sample mismatches:**
  - Pair #120: `subst(x=1,p)` — expected `0`, got `p`
  - Pair #121: `subst(x=5,p)` — expected `1`, got `p`
  - Pair #124: `subst(x=1/%pi,p)` — expected `1`, got `p`
  - Pair #125: `subst(x = -1,p)` — expected `0`, got `p`
  - Pair #126: `subst(x = 1, p)` — expected `0`, got `p`
  - Pair #127: `subst(x = 0,p)` — expected `1`, got `p`
  - Pair #520: `block([ratprint : false], ratsimp (bb - dd))` — expected `0`, got `(bb + ((-1) * dd))`
  - Pair #570: `values` — expected `[]`, got `values`
  - Pair #571: `contexts` — expected `[initial, global]`, got `contexts`

### `rtest_rules.mac`
- **Top unsupported:** `parse:Parse error: Expected ',' or ')' at '::= buildq ...` (2)
- **Sample mismatches:**
  - Pair #11: `[ra (foobar), ri (17290), rs ("foobar"), rf (17.29), rb (false)]` — expected `[[foobar],1729,foobar1729,17,0]`, got `[[foobar],1729,foobar1729,false,0]`
  - Pair #12: `[ra (foo + bar), ri (17290.0), rs (foobar), rf (1729), rb (foo (bar))]` — expected `[false,false,false,false,false]`, got `[false,1729,false,false,false]`
  - Pair #13: `[pa (foobar), pi (17290), ps ("foobar"), pf (1729.0), pb (false)]` — expected `[[aa = foobar],[ii = 17290],[ss = foobar],[ff = 1729],[bb = false]]`, got `[[aa = foobar],[ii = 17290],[ss = "foobar"],false,[bb = false]]`
  - Pair #14: `[pa (foo + bar), pi (17290.0), ps (foobar), pf (1729), pb (foo (bar))]` — expected `[false,false,false,false,false]`, got `[false,[ii = 17290],false,false,false]`
  - Pair #18: `[p1 (foo (bar)), p2 (log (u + v) < log (u - v))]` — expected `[[b = bar,a = foo],[y = (u+-v),x = (u+v),f = log]]`, got `[[a = foo,b = bar],[f = log,x = (u+v),y = (u+-v)]]`
  - Pair #32: `[fb1 (100), fb2 (100), fb3 (100), fb4 (100), fb5 (100), fb6 (100), fb7 (100)]` — expected `[gb(100),gb(100),gb(100),gb(100),gb(100),gb(100),gb(100)]`, got `[gb(100),gb(100),fb3(100),fb4(100),gb(100),fb6(100),fb7(100)]`
  - Pair #37: `[fc1 (x + y), fc2 (x + y), fc3 (x + y), fc4 (x + y), fc5 (x + y), fc6 (x + y)]` — expected `[gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y))]`, got `[gc((x + y)),fc2((x+y)),fc3((x+y)),fc4((x+y)),fc5((x+y)),fc6((x+y))]`
  - Pair #40: `L` — expected `[fc1((%i+y)),fc2((%i+y)),fc3((%i+y)),fc4((%i+y)),fc5((%i+y)),fc6((%i+y))]`, got `[gc((%i + y)),fc2((%i+y)),fc3((%i+y)),fc4((%i+y)),fc5((%i+y)),fc6((%i+y))]`
  - Pair #44: `[f2b1 (100), f2b2 (100), f2b3 (100), f2b4 (100), f2b5 (100), f2b6 (100), f2b7 (100)]` — expected `[gb(100),gb(100),gb(100),gb(100),gb(100),gb(100),gb(100)]`, got `[gb(100),gb(100),f2b3(100),f2b4(100),gb(100),f2b6(100),f2b7(100)]`
  - Pair #49: `[f2c1 (x + y), f2c2 (x + y), f2c3 (x + y), f2c4 (x + y), f2c5 (x + y), f2c6 (x + y)]` — expected `[gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y))]`, got `[gc((x + y)),f2c2((x+y)),f2c3((x+y)),f2c4((x+y)),f2c5((x+y)),f2c6((x+y))]`

### `rtest_great.mac`
- **Sample mismatches:**
  - Pair #10: `orderlessp(l[1],l[2])` — expected `true`, got `false`
  - Pair #12: `orderlessp(l[1],l[3])` — expected `true`, got `false`
  - Pair #27: `block([a,b,c,d,M,L,ans],
 [a, b, c, d] : [3, M, M^3, 3^M],
 L : powerset ({a, b, c, d}, 2),
 declare (M, constant),
 ans : maplist (lambda ([p], ?great (first(p), second(p))), L),
 remove(M,constant),
 ans)` — expected `[false,false,false,false,false,false]`, got `[false,false,false,false,false,true]`

### `rtest_round.mac`
- **Sample mismatches:**
  - Pair #28: `round(n!)` — expected `(n)!`, got `round((n)!)`
  - Pair #32: `round(o+1/2)` — expected `(1+o)`, got `o`
  - Pair #33: `round(o-1/2)` — expected `(-1+o)`, got `o`
  - Pair #39: `round(x) + round(-x)` — expected `0`, got `(round(x)+round((-x)))`
  - Pair #40: `round(a-b) + round(b-a)` — expected `0`, got `(round(((-a) + b))+round((a + (-b))))`
  - Pair #49: `truncate(0.0b0)` — expected `0`, got `truncate(0b0)`
  - Pair #69: `truncate(n!)` — expected `(n)!`, got `truncate((n)!)`
  - Pair #72: `truncate(x) + truncate(-x)` — expected `0`, got `(truncate(x)+truncate((-x)))`
  - Pair #73: `truncate(a-b) + truncate(b-a)` — expected `0`, got `(truncate(((-a) + b))+truncate((a + (-b))))`
  - Pair #81: `truncate(-x)` — expected `-%pi`, got `truncate(-x)`

### `rtest_equal.mac`
- **Sample mismatches:**
  - Pair #21: `is(equal(x[i], x[j]))` — expected `true`, got `false`
  - Pair #54: `is(equal(a < b, a <= b))` — expected `false`, got `unknown`
  - Pair #72: `is(equal(set(x,z),set(x)))` — expected `true`, got `unknown`
  - Pair #73: `is(equal(set(x,sqrt(2)), set(z,sqrt(2))))` — expected `true`, got `unknown`
  - Pair #97: `is(equal(a < b, b <= b))` — expected `false`, got `unknown`
  - Pair #108: `is(equal(oak,set(burr,red,white)))` — expected `true`, got `unknown`
  - Pair #116: `is(equal(set(1,a,d^2), set(1+a-d,d,a,b,c-a+d,a^2)))` — expected `true`, got `unknown`
  - Pair #119: `is(equal(lambda([], x), lambda([], y)))` — expected `unknown`, got `false`
  - Pair #120: `is(equal(lambda([x], x), lambda([z],z)))` — expected `true`, got `false`
  - Pair #121: `is(equal(lambda([x], x), lambda([z],z^2)))` — expected `unknown`, got `false`

### `rtestconjugate.mac`
- **Sample mismatches:**
  - Pair #67: `conjugate(log(z))` — expected `ln(conjugate(z))`, got `conjugate(ln(z))`
  - Pair #68: `conjugate(sqrt(z))` — expected `sqrt(conjugate(z))`, got `conjugate(sqrt(z))`
  - Pair #69: `conjugate(log(5 + z))` — expected `ln((5 + conjugate(z)))`, got `conjugate(ln((5 + z)))`
  - Pair #72: `conjugate(log(w))` — expected `ln(conjugate(w))`, got `conjugate(ln(w))`
  - Pair #73: `conjugate(sqrt(w))` — expected `sqrt(conjugate(w))`, got `conjugate(sqrt(w))`
  - Pair #74: `conjugate(log(7 + w))` — expected `ln((7 + conjugate(w)))`, got `conjugate(ln((7 + w)))`
  - Pair #87: `conjugate(sum(log(k + %i), k, m, n))` — expected `sum(ln(((-%i) + k)),k,m,n)`, got `sum(ln((%i + k)), k, m, n)`
  - Pair #88: `conjugate(prod(log(k + %i), k, m, n))` — expected `prod(ln(((-%i) + k)),k,m,n)`, got `prod(ln((%i + k)), k, m, n)`
  - Pair #100: `conjugate(set())` — expected `{}`, got `conjugate({})`
  - Pair #101: `conjugate(set(1,2))` — expected `{1,2}`, got `conjugate({1,2})`

### `rtest_scalarp.mac`
- **Sample mismatches:**
  - Pair #11: `buggy` — expected `[]`, got `[x < y,x = y]`
  - Pair #15: `is(verbify(op(determinant(x))) = 'determinant)` — expected `true`, got `false`
  - Pair #18: `block([matrix_element_add:'f, matrix_element_mult:'g],
  determinant( matrix([a,b],[c,d]) ) )` — expected `f(f(0,g(1,a,d)),g(-1,b,c))`, got `(-(b*c)+(a*d))`

### `rtestifactor.mac`
- **Sample mismatches:**
  - Pair #14: `ev( ifactors(226800), factors_only:true )` — expected `[2,3,5,7]`, got `[[2,4],[3,4],[5,2],[7,1]]`

### `rtest_numth.mac`
- **Top unsupported:** `expected_parse_error` (9), `lisp:?logxor` (1), `parse:Parse error: Expected ',' or ']' at 'e], [0bf,0b...` (1)
- **Sample mismatches:**
  - Pair #39: `( gf_set_data(3, x^91+x^35+x+1), gf_infolist() )` — expected `[3,(((1+x)+(x^35))+(x^91)),x,26183890704263137277674192438430182020124347,26183890704263137277674192438430182020124346]`, got `[3,((((x^91)+(x^35))+x)+1),unknown,26183890704263137277674192438430182020124347,26183890704263137277674192438430182020124346]`
  - Pair #42: `( gf_set_data(5, x^84+x^41+x^2+1), gf_infolist() )` — expected `[5,(((1+(x^2))+(x^41))+(x^84)),(1+(x^2)),51698788284564229679463043254372678347863256931304931640625,51698788284564229679463043254372678347863256931304931640624]`, got `[5,((((x^84)+(x^41))+(x^2))+1),unknown,51698788284564229679463043254372678347863256931304931640625,51698788284564229679463043254372678347863256931304931640624]`
  - Pair #43: `( gf_set_data(2, x^102+x^29+1), gf_infolist() )` — expected `[2,((1+(x^29))+(x^102)),(1+x),5070602400912917605986812821504,5070602400912917605986812821503]`, got `[2,(((x^102)+(x^29))+1),unknown,5070602400912917605986812821504,5070602400912917605986812821503]`
  - Pair #45: `( gf_set_data(8796519617, x^8+3*x^6+x+1), gf_infolist() )` — expected `[8796519617,(((1+x)+(3*(x^6)))+(x^8)),(9+x),35849822058178726610670969179311817327626124038937602048832281182665519944803841,35849822058178726610670969179311817327626124038937602048832281182665519944803840]`, got `[8796519617,((((x^8)+(3*(x^6)))+x)+1),unknown,35849822058178726610670969179311817327626124038937602048832281182665519944803841,35849822058178726610670969179311817327626124038937602048832281182665519944803840]`
  - Pair #46: `( gf_set_data(3, x^120+x^4-1), gf_infolist() )` — expected `[3,((2+(x^4))+(x^120)),((2+(x^2))+(x^3)),1797010299914431210413179829509605039731475627537851106401,1797010299914431210413179829509605039731475627537851106400]`, got `[3,(((x^120)+(x^4))+2),unknown,1797010299914431210413179829509605039731475627537851106401,1797010299914431210413179829509605039731475627537851106400]`
  - Pair #108: `( prod : (z - 0), 
  for i:1 thru 15 do prod : prod*(z - gf_exp(x,i)), 
  block([modulus:2], polymod(remainder(prod, x^4+x+1))) )` — expected `(z+(z^16))`, got `polymod(((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((z^8)+(-8*(z^9)))+(28*(z^10)))+(-56*(z^11)))+(70*(z^12)))+(-56*(z^13)))+(-60*(z^14)))+(-8*(z^15)))+(z^16))+-((x^11)*z))+(-7*((x^12)*z)))+(38*((x^13)*z)))+(218*((x^14)*z)))+(322*((x^15)*z)))+(174*((x^16)*z)))+((x^8)*(z^2)))+(9*((x^9)*(z^2))))+(44*((x^10)*(z^2))))+(160*((x^11)*(z^2))))+(-1161*((x^12)*(z^2))))+(-2780*((x^13)*(z^2))))+(-2104*((x^14)*(z^2))))+(-106*((x^15)*(z^2))))+(-2*((x^6)*(z^3))))+(-18*((x^7)*(z^3))))+(-96*((x^8)*(z^3))))+(-372*((x^9)*(z^3))))+(-1144*((x^10)*(z^3))))+(5840*((x^11)*(z^3))))+(10944*((x^12)*(z^3))))+(3730*((x^13)*(z^3))))+(-4548*((x^14)*(z^3))))+((x^4)*(z^4)))+(14*((x^5)*(z^4))))+(95*((x^6)*(z^4))))+(429*((x^7)*(z^4))))+(1494*((x^8)*(z^4))))+(4249*((x^9)*(z^4))))+(-12442*((x^10)*(z^4))))+(-19149*((x^11)*(z^4))))+(4362*((x^12)*(z^4))))+(20332*((x^13)*(z^4))))+(-4*((x^3)*(z^5))))+(-42*((x^4)*(z^5))))+(-256*((x^5)*(z^5))))+(-1090*((x^6)*(z^5))))+(-3604*((x^7)*(z^5))))+(-9834*((x^8)*(z^5))))+(10156*((x^9)*(z^5))))+(9276*((x^10)*(z^5))))+(-30052*((x^11)*(z^5))))+(-42648*((x^12)*(z^5))))+(6*((x^2)*(z^6))))+(70*((x^3)*(z^6))))+(420*((x^4)*(z^6))))+(1778*((x^5)*(z^6))))+(5798*((x^6)*(z^6))))+(15512*((x^7)*(z^6))))+(9690*((x^8)*(z^6))))+(26116*((x^9)*(z^6))))+(59562*((x^10)*(z^6))))+(50730*((x^11)*(z^6))))+(-4*(x*(z^7))))+(-68*((x^2)*(z^7))))+(-452*((x^3)*(z^7))))+(-1976*((x^4)*(z^7))))+(-6560*((x^5)*(z^7))))+(-17540*((x^6)*(z^7))))+(-35820*((x^7)*(z^7))))+(-61500*((x^8)*(z^7))))+(-64012*((x^9)*(z^7))))+(-31120*((x^10)*(z^7))))+(36*(x*(z^8))))+(322*((x^2)*(z^8))))+(1542*((x^3)*(z^8))))+(5353*((x^4)*(z^8))))+(14628*((x^5)*(z^8))))+(45031*((x^6)*(z^8))))+(63653*((x^7)*(z^8))))+(36763*((x^8)*(z^8))))+(-116*((x^9)*(z^8))))+(-140*(x*(z^9))))+(-848*((x^2)*(z^9))))+(-3180*((x^3)*(z^9))))+(-9098*((x^4)*(z^9))))+(-31750*((x^5)*(z^9))))+(-35358*((x^6)*(z^9))))+(-4332*((x^7)*(z^9))))+(16364*((x^8)*(z^9))))+(308*(x*(z^10))))+(1378*((x^2)*(z^10))))+(4202*((x^3)*(z^10))))+(12536*((x^4)*(z^10))))+(7578*((x^5)*(z^10))))+(-9550*((x^6)*(z^10))))+(-13094*((x^7)*(z^10))))+(-420*(x*(z^11))))+(-1436*((x^2)*(z^11))))+(-1632*((x^3)*(z^11))))+(2924*((x^4)*(z^11))))+(7412*((x^5)*(z^11))))+(4696*((x^6)*(z^11))))+(364*(x*(z^12))))+(-798*((x^2)*(z^12))))+(-2618*((x^3)*(z^12))))+(-2430*((x^4)*(z^12))))+(-524*((x^5)*(z^12))))+(364*(x*(z^13))))+(784*((x^2)*(z^13))))+(336*((x^3)*(z^13))))+(-224*((x^4)*(z^13))))+(-88*(x*(z^14))))+(92*((x^3)*(z^14))))+(-8*(x*(z^15))))+(-8*((x^2)*(z^15))))+(-8*((x^3)*(z^15)))))`
  - Pair #118: `( basis : map(gf_l2p, args(transpose(m))), 
  apply(gf_add, map(gf_mult, coeffs, basis)) )` — expected `x^2+4*x+7`, got `ERR(runtime error: map: arguments have different lengths)`
  - Pair #156: `mod(determinant_by_lu(m, 'generalring), p)` — expected `3`, got `mod(determinant_by_lu(matrix([6,7,11,10],[13,4,13,4],[4,1,13,16],[2,2,2,2]),generalring),17)`
  - Pair #161: `ef_irreducible_p(x^4+1)` — expected `false`, got `ef_irreducible_p((1+(x^4)))`
  - Pair #167: `ef_mult(p3, c)` — expected `((4+(102*x))+(129*(x^2)))`, got `ef_mult((((2+x)+(x^2))+(3*(x^3))),ef_l2p([1,matrix([6,7,11,10],[13,4,13,4],[4,1,13,16],[2,2,2,2])]))`

### `rtestint.mac`
- **Top unsupported:** `expected_parse_error` (1), `parse:Parse error: Expected ',' or ')' at '::= buildq ...` (1), `parse:Parse error: Expected ',' or ')' at '\-float\-64...` (1)
- **Sample mismatches:**
  - Pair #7: `integrate(1/x/sqrt(-x^2+x-1),x)` — expected `-(%i*asinh(((-(2 / (sqrt(3) * abs(x)))) + (x / (sqrt(3) * abs(x))))))`, got `(%i*asinh((((-1) + (2 / x)) / sqrt(3))))`
  - Pair #42: `ratsimp(diff(integrate(x^4 / (a*x^2 + x + c)^(5/2), x), x) - x^4 / (a*x^2 + x + c)^(5/2))` — expected `0`, got `(((((((((((((((((((-1*(((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^4))*(a^3))*c)*(x^6)))+(-1*(((((sqrt(((c + x) + (a * (x ^ 2))))^3)*((((c+x)+(a*(x^2)))^3/2)^2))*(a^2))*(c^2))*(x^4))))+(-1*(((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^4))*(a^2))*c)*(x^5))))+(1/4*((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^4))*(a^2))*(x^6))))+(5/3*((((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^3))*(((c+x)+(a*(x^2)))^3/2))*(a^2))*c)*(x^4))))+(-2/3*((((((c+x)+(a*(x^2)))^5/2)*((((c+x)+(a*(x^2)))^3/2)^2))*(a^3))*(x^6))))+(10/3*(((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^2))*((((c+x)+(a*(x^2)))^3/2)^2))*(a^2))*(x^4))))+(-1/4*(((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^4))*a)*c)*(x^4))))+(1/2*(((((sqrt(((c + x) + (a * (x ^ 2))))^3)*((((c+x)+(a*(x^2)))^3/2)^2))*a)*c)*(x^4))))+(1/4*((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^4))*a)*(x^5))))+(2/3*((((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^3))*(((c+x)+(a*(x^2)))^3/2))*a)*c)*(x^3))))+(-5/12*(((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^3))*(((c+x)+(a*(x^2)))^3/2))*a)*(x^4))))+(-2/3*((((((c+x)+(a*(x^2)))^5/2)*((((c+x)+(a*(x^2)))^3/2)^2))*(a^2))*(x^5))))+(4/3*(((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^2))*((((c+x)+(a*(x^2)))^3/2)^2))*a)*(x^3))))+(1/16*(((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^4))*(x^4))))+(-1/16*(((sqrt(((c + x) + (a * (x ^ 2))))^3)*((((c+x)+(a*(x^2)))^3/2)^2))*(x^4))))+(-1/6*((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^3))*(((c+x)+(a*(x^2)))^3/2))*(x^3))))+(-1/6*((((((c+x)+(a*(x^2)))^5/2)*((((c+x)+(a*(x^2)))^3/2)^2))*a)*(x^4))))/(((((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^3))*((((c+x)+(a*(x^2)))^3/2)^2))*(a^2))*(c^2))+(-1/2*(((((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^3))*((((c+x)+(a*(x^2)))^3/2)^2))*a)*c)))+(1/16*(((((c+x)+(a*(x^2)))^5/2)*(sqrt(((c + x) + (a * (x ^ 2))))^3))*((((c+x)+(a*(x^2)))^3/2)^2)))))`
  - Pair #55: `integrate(x^6/(x^2+x+1)^(15/2),x,0,inf)` — expected `2048/6567561`, got `ERR(runtime error: defint: integral is divergent.)`
  - Pair #73: `integrate(x^kj*log(x)/(x+3),x,0,inf)` — expected `((((3^kj)*(-psi[0]((-kj))+psi[0]((1 + kj))))*beta((1 + kj), (-kj)))+(((3^kj)*beta((1 + kj), (-kj)))*ln(3)))`, got `(((((3^kj)*beta((1 + kj), (-kj)))*ln(3))+-(((3^kj)*beta((1 + kj), (-kj)))*psi(0, (-kj))))+(((3^kj)*beta((1 + kj), (-kj)))*psi(0, (1 + kj))))`
  - Pair #74: `integrate(x*exp((kj+1)*x)/(exp(x)+3),x,minf,inf)` — expected `((((3^kj)*(-psi[0]((-kj))+psi[0]((1 + kj))))*beta((1 + kj), (-kj)))+(((3^kj)*beta((1 + kj), (-kj)))*ln(3)))`, got `(((((3^kj)*beta((1 + kj), (-kj)))*ln(3))+-(((3^kj)*beta((1 + kj), (-kj)))*psi(0, (-kj))))+(((3^kj)*beta((1 + kj), (-kj)))*psi(0, (1 + kj))))`
  - Pair #85: `integrate(exp(-s*t)*t^(1/3)*log(t),t,0,inf)` — expected `((((1/3*(((3+-%gamma)+-((1/2*%pi)/sqrt(3)))+(-3/2*ln(3))))*gamma(1/3))/(s^4/3))+-(((1/3*gamma(1/3))*ln(s))/(s^4/3)))`, got `((-(gamma(4/3)*ln(s))+(gamma(4/3)*psi(0, 4/3)))/(s^4/3))`
  - Pair #86: `ratsimp(integrate(1/(x^2-3),x,0,1) - sqrt(3)*log(2-sqrt(3))/6)` — expected `0`, got `((-1/6*(sqrt(3)*ln((2 + (-sqrt(3))))))+integrate((1 / ((-3) + (x ^ 2))), x, 0, 1))`
  - Pair #88: `integrate(exp(2*%i*x)/(exp(%i*x)+3),x,0,2*%pi)` — expected `0`, got `((((4*%i)+-(%i*(3+exp(((2 * %i) * %pi)))))+(-3*(%i*ln(4))))+(3*(%i*ln((3 + exp(((2 * %i) * %pi)))))))`
  - Pair #89: `integrate(cos(x)^(1/3)*sin(x)^(1/2),x,0,%pi/2)` — expected `(1/2*beta(3/4, 2/3))`, got `integrate(((cos(x)^1/3)*sqrt(sin(x))),x,0,(1/2*%pi))`
  - Pair #90: `integrate(cos(x)^(1/3)*sin(x)^2,x,-%pi/2,%pi/2)` — expected `beta(2/3,3/2)`, got `integrate(((cos(x)^1/3)*(sin(x)^2)),x,(-1/2*%pi),(1/2*%pi))`

### `rtest_integrate_special.mac`
- **Sample mismatches:**
  - Pair #50: `integrate(bessel_j(2,x),x)` — expected `(((x^3)/24)*hypergeometric([(3/2)],[(5/2),3],(-(x^2)/4)))`, got `integrate(bessel_j(2, x), x)`
  - Pair #52: `integrate(psi[0](x),x)` — expected `log_gamma(x)`, got `integrate(psi[0](x), x)`
  - Pair #53: `integrate(psi[1](x),x)` — expected `psi[0](x)`, got `integrate(psi[1](x), x)`

### `rtest_limit_gruntz.mac`
- **Sample mismatches:**
  - Pair #5: `limit(exp(exp(x - exp(-x))/(1 - 1/x)) - exp(exp(x)), x, inf)` — expected `inf`, got `limit((exp((exp((x + (-exp((-x))))) / (1 + (-(1 / x)))))+-exp(exp(x))),x,inf)`
  - Pair #8: `limit(exp(exp(exp(x))) / exp(exp(exp(x - exp(-exp(exp(x)))))), x, inf)` — expected `1`, got `limit((exp(exp(exp(x)))/exp(exp(exp((x + (-exp((-exp(exp(x)))))))))),x,inf)`
  - Pair #11: `limit((x*log(x)*(log(x*exp(x) - x^2))^2)/(log(log(x^2 + 2*exp(exp(3*x^3*log(x)))))), x, inf)` — expected `1/3`, got `limit((((x*ln(x))*(ln(((-(x ^ 2)) + (x * exp(x))))^2))/ln(ln(((x ^ 2) + (2 * exp(exp(((3 * (x ^ 3)) * ln(x))))))))),x,inf)`
  - Pair #19: `limit(log(x)*(log(log(x) + log(log(x))) - log(log(x))) / (log(log(x) + log(log(log(x))))), x, inf)` — expected `1`, got `limit((((ln((ln(x) + ln(ln(x))))+-ln(ln(x)))*ln(x))/ln((ln(x) + ln(ln(ln(x)))))),x,inf)`
  - Pair #20: `limit(exp((log(log(x + exp(log(x)*log(log(x))))))/(log(log(log(exp(x) + x + log(x)))))), x, inf)` — expected `%e`, got `limit(exp((ln(ln((x + exp((ln(x) * ln(ln(x))))))) / ln(ln(ln(((x + exp(x)) + ln(x))))))),x,inf)`
  - Pair #22: `limit(exp(exp(exp(x)/(1 - 1/x))) - exp(exp(exp(x)/(1 - 1/x - log(x)^(-log(x))))), x, inf)` — expected `minf`, got `inf`
  - Pair #23: `limit((exp(exp(-x/(1 + exp(-x))))*exp(-x/(1 + exp(-x/(1 + exp(-x)))))*exp(exp(-x + exp(-x/(1 + exp(-x))))))
    /(exp(-x/(1 + exp(-x))))^2 - exp(x) + x, x, inf)` — expected `2`, got `limit(((x+(((exp((-(x / (1 + exp((-(x / (1 + exp((-x))))))))))*exp(exp(((-x) + exp((-(x / (1 + exp((-x))))))))))*exp(exp((-(x / (1 + exp((-x))))))))/(exp((-(x / (1 + exp((-x))))))^2)))+-exp(x)),x,inf)`
  - Pair #27: `limit(exp(x)*(gamma(x + exp(-x)) - gamma(x)), x, inf)` — expected `inf`, got `limit(((-gamma(x)+gamma((x + exp((-x)))))*exp(x)),x,inf)`
  - Pair #28: `limit(exp(exp(psi[0](psi[0](x))))/x, x, inf)` — expected `exp(-1/2)`, got `0`
  - Pair #29: `limit(exp(exp(psi[0](log(x))))/x, x, inf)` — expected `exp(-1/2)`, got `0`

### `rtest_limit_wester.mac`
- **Sample mismatches:**
  - Pair #6: `limit(x*log(x)*log(x*exp(x) - x^2)^2/log(log(x^2 + 2*exp(exp(3*x^3*log(x))))),x, inf)` — expected `1/3`, got `limit((((x*ln(x))*(ln(((-(x ^ 2)) + (x * exp(x))))^2))/ln(ln(((x ^ 2) + (2 * exp(exp(((3 * (x ^ 3)) * ln(x))))))))),x,inf)`
  - Pair #11: `limit(hgfred([1, k], [1], z/k), k, inf)` — expected `exp(z)`, got `limit(hgfred([1,k],[1],(z/k)),k,inf)`
  - Pair #13: `block([ans],
  assume(x > 0),
  ans : limit(n^x/(x * product((1 + x/k), k, 1, n)), n, inf),
  forget(x > 0),
  ans)` — expected `%gamma`, got `limit(((n^x)/(x*product((1 + (x / k)), k, 1, n))),n,inf)`
  - Pair #14: `block([ans],
  assume(x > 0),
  ans : limit(x * integrate(exp(-t^2), t, 0, x)/(1 - exp(-x^2)), x, 0),
  forget(x > 0),
  ans)` — expected `1`, got `minf`

### `rtest_powerseries.mac`
- **Sample mismatches:**
  - Pair #22: `niceindices(powerseries((nz + 1)^n, nz, 0))` — expected `(sum(((nz ^ i) / beta((1 + i), ((1 + (-i)) + n))), i, 0, inf)/(1+n))`, got `(1+(sum(((nz ^ i) / beta(((1 + (-i)) + n), (1 + i))), i, 1, inf)/(1+n)))`
  - Pair #23: `niceindices(powerseries((nz + 1)^posint, nz, 0))` — expected `(sum(((nz ^ i) / beta((1 + i), ((1 + (-i)) + posint))), i, 0, posint)/(1+posint))`, got `(1+(sum(((nz ^ i) / beta(((1 + (-i)) + posint), (1 + i))), i, 1, inf)/(1+posint)))`
  - Pair #24: `niceindices(powerseries((nz + 1)^k, nz, 0))` — expected `(sum(((nz ^ i) / beta((1 + i), ((1 + (-i)) + k))), i, 0, inf)/(1+k))`, got `(1+(sum(((nz ^ i) / beta(((1 + (-i)) + k), (1 + i))), i, 1, inf)/(1+k)))`
  - Pair #25: `niceindices(powerseries((x + 1)^k, x, 0))` — expected `(1+(sum(((x ^ i) / beta((1 + i), ((1 + (-i)) + k))), i, 1, inf)/(1+k)))`, got `(1+(sum(((x ^ i) / beta(((1 + (-i)) + k), (1 + i))), i, 1, inf)/(1+k)))`
  - Pair #26: `niceindices(powerseries((x + u)^posint, x, 0))` — expected `((x^posint)+(sum((((u ^ ((-i) + posint)) * (x ^ i)) / beta((1 + i), ((1 + (-i)) + posint))), i, 0, ((-1) + posint))/(1+posint)))`, got `powerseries(((u + x) ^ posint), x, 0)`
  - Pair #34: `niceindices(powerseries(1/((1-2*x)*(1-3*x)), x, 0))` — expected `sum((((3^(i+1))-(2^(i+1)))*(x^i)),i,0,inf)`, got `sum((((-2) * ((x ^ i) * (2 ^ i))) + (3 * ((x ^ i) * (3 ^ i)))), i, 0, inf)`
  - Pair #36: `factor(niceindices(powerseries((x+1)*(x+2)/((x+3)*(x+4)), x, 0)))` — expected `(1/2*(2+sum(((((((-1) ^ i) * (3 ^ ((-1) + (-i)))) * (4 ^ (-i))) * (x ^ i)) * ((-(3 ^ (2 + i))) + (4 ^ (1 + i)))), i, 0, inf)))`, got `((1+(2/3*sum(((-1/3 ^ i) * (x ^ i)), i, 0, inf)))+(-3/2*sum(((-1/4 ^ i) * (x ^ i)), i, 0, inf)))`
  - Pair #37: `niceindices(powerseries((x+2)*(x+3)/(x^2*(x+1)^k), x, 0)*x^2 -
            powerseries((x+2)*(x+3)/(x+1)^k, x, 0))` — expected `0`, got `(((((1+x)^-k)*(2+x))*(3+x))+-powerseries(((((1 + x) ^ (-k)) * (2 + x)) * (3 + x)), x, 0))`
  - Pair #44: `powerseries((1)/((1-2*x)*(1-3*x)), x, 0)` — expected `sum((((3^(i1+1))+(-2*(2^i1)))*(x^i1)),i1,0,inf)`, got `sum((((-2) * ((x ^ i1) * (2 ^ i1))) + (3 * ((x ^ i1) * (3 ^ i1)))), i1, 0, inf)`
  - Pair #45: `powerseries((1)/(1-x-x^2), x, 0)` — expected `-sum(((x ^ i2) * (((((-2) * (2 ^ i2)) * (((-1) + sqrt(5)) ^ ((-1) + (-i2)))) / sqrt(5)) + (-(((2 * ((-2) ^ i2)) * ((1 + sqrt(5)) ^ ((-1) + (-i2)))) / sqrt(5))))), i2, 0, inf)`, got `powerseries((1/((1+-x)+-(x^2))),x,0)`

### `rtestsum.mac`
- **Top unsupported:** `lisp:?dcomp` (1)
- **Sample mismatches:**
  - Pair #30: `sum (f(k) + 1, k, 1, n), simpsum` — expected `(n+sum(f(k), k, 1, n))`, got `sum((1+f(k)),k,1,n)`
  - Pair #31: `sum (sin(g(j)) - %pi^j + cos(h(k)) - %e^l, j, 1, m), simpsum` — expected `(((-((-%pi+(%pi^(1+m)))/(-1+%pi))+-(m*exp(l)))+(m*cos(h(k))))+sum(sin(g(j)), j, 1, m))`, got `sum((((-(%pi^j)+-exp(l))+cos(h(k)))+sin(g(j))),j,1,m)`
  - Pair #32: `sum (sum (f(j) + g(k), j, 1, m), k, 1, n), simpsum` — expected `((n*sum(f(j), j, 1, m))+(m*sum(g(k), k, 1, n)))`, got `sum(sum((f(j)+g(k)),j,1,m),k,1,n)`
  - Pair #33: `sum (sum (f(j) + g(k) - %pi^l + 2, j, 1, m), k, 1, n), simpsum` — expected `((((2*(m*n))+-(((%pi^l)*m)*n))+(n*sum(f(j), j, 1, m)))+(m*sum(g(k), k, 1, n)))`, got `sum(sum((((2+-(%pi^l))+f(j))+g(k)),j,1,m),k,1,n)`
  - Pair #36: `(factsum3 (mt, ej) := sum ((-1)^(k + 1)/(k*mt^k)*sum((1 - l)^k - l^k, l, 1, ej),k,1,inf), t% : taylor (factsum3 (mt, ej), [mt, 0, 3, asymp]))` — expected `(((sum((1 + ((-2) * l)), l, 1, ej)/mt)+-((1/2*sum((1 + ((-2) * l)), l, 1, ej))/(mt^2)))+((1/3*sum((((1 + ((-3) * l)) + (3 * (l ^ 2))) + ((-2) * (l ^ 3))), l, 1, ej))/(mt^3)))`, got `sum((((((-1) ^ (1 + k)) * (mt ^ (-k))) * sum(((-(l ^ k)) + ((1 + (-l)) ^ k)), l, 1, ej)) / k), k, 1, inf)`
  - Pair #37: `%, simpsum, ratsimp` — expected `-((1/6*((((ej^2)+(ej^4))+(-3*((ej^2)*mt)))+(6*((ej^2)*(mt^2)))))/(mt^3))`, got `sum((((((-1) ^ (1 + k)) * (mt ^ (-k))) * sum(((-(l ^ k)) + ((1 + (-l)) ^ k)), l, 1, ej)) / k), k, 1, inf)`
  - Pair #38: `taylor (factsum3 (mt, ej), [mt, 0, 3, asymp]), simpsum` — expected `((-1/6*((((ej^2)+(ej^4))+(-3*((ej^2)*mt)))+(6*((ej^2)*(mt^2)))))/(mt^3))`, got `sum((((((-1) ^ (1 + k)) * (mt ^ (-k))) * sum(((-(l ^ k)) + ((1 + (-l)) ^ k)), l, 1, ej)) / k), k, 1, inf)`
  - Pair #39: `(foo: i^2, [sum ('foo, i, 0, 2), sum (foo, i, 0, 2), sum (foo, i, 0, n)])` — expected `[(3*(i^2)),5,sum((i^2),i,0,n)]`, got `[(3*foo),(3*(i^2)),sum((i^2),i,0,n)]`
  - Pair #48: `(kill (foo), foo (n):= block([aaa,m], modedeclare([m,n], fixnum), m:n, [ aaa[1], aaa[n], aaa[m], aaa[1]+aaa[2], sum(aaa[i],i,1,m) ] ), foo (2))` — expected `[aaa[1],aaa[2],aaa[2],aaa[2]+aaa[1], aaa[2]+aaa[1]]`, got `ERR(runtime error: invalid binary operands: aaa[1], aaa[2])`
  - Pair #50: `foo (2)` — expected `[aaa[1],aaa[2],aaa[2],aaa[2]+aaa[1], aaa[2]+aaa[1]]`, got `ERR(runtime error: invalid binary operands: aaa[1], aaa[2])`
