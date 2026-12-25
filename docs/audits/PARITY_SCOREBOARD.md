# Maxima 5.50 Upstream `.mac` Golden Parity Scoreboard

Generated automatically by `tests/integration/golden_parity.rs` (`golden_upstream_mac_parity_scoreboard`).

| Suite | Total Pairs | Passed | Symbolic / Numeric | Failed | Unsupported | Supported Pass Rate | Total Pass Rate |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `rtest1.mac` | 208 | 19 | 17 / 2 | 1 | 188 | 95.0% | 9.1% |
| `rtest_trig.mac` | 187 | 143 | 103 / 40 | 42 | 2 | 77.3% | 76.5% |
| `rtest_integrate.mac` | 887 | 230 | 134 / 96 | 211 | 446 | 52.2% | 25.9% |
| `rtest_limit.mac` | 289 | 47 | 45 / 2 | 2 | 240 | 95.9% | 16.3% |
| `rtest_taylor.mac` | 242 | 52 | 44 / 8 | 9 | 181 | 85.2% | 21.5% |
| `rtest_carg.mac` | 55 | 45 | 35 / 10 | 0 | 10 | 100.0% | 81.8% |
| `rtest_sign.mac` | 656 | 303 | 303 / 0 | 169 | 184 | 64.2% | 46.2% |
| `rtest_laplace.mac` | 112 | 46 | 31 / 15 | 2 | 64 | 95.8% | 41.1% |
| `rtestode.mac` | 109 | 53 | 39 / 14 | 15 | 41 | 77.9% | 48.6% |
| `rtest_algsys.mac` | 75 | 35 | 12 / 23 | 15 | 25 | 70.0% | 46.7% |
| `rtest_abs.mac` | 154 | 124 | 108 / 16 | 30 | 0 | 80.5% | 80.5% |
| `rtest_atan2.mac` | 79 | 68 | 50 / 18 | 11 | 0 | 86.1% | 86.1% |
| `rtest_log.mac` | 140 | 38 | 24 / 14 | 9 | 93 | 80.9% | 27.1% |
| `rtest_power.mac` | 72 | 31 | 20 / 11 | 25 | 16 | 55.4% | 43.1% |
| `rtest_sqrt.mac` | 316 | 167 | 141 / 26 | 149 | 0 | 52.8% | 52.8% |
| `rtest_sqdnst.mac` | 13 | 13 | 9 / 4 | 0 | 0 | 100.0% | 100.0% |
| `rtest_signum.mac` | 109 | 7 | 7 / 0 | 4 | 98 | 63.6% | 6.4% |
| `rtest_maxmin.mac` | 114 | 13 | 13 / 0 | 3 | 98 | 81.2% | 11.4% |
| `rtest_allnummod.mac` | 572 | 44 | 44 / 0 | 9 | 519 | 83.0% | 7.7% |
| `rtest_rules.mac` | 241 | 142 | 142 / 0 | 97 | 2 | 59.4% | 58.9% |
| `rtest_great.mac` | 31 | 28 | 27 / 1 | 2 | 1 | 93.3% | 90.3% |
| `rtest_round.mac` | 101 | 81 | 81 / 0 | 20 | 0 | 80.2% | 80.2% |
| `rtest_diff_invtrig.mac` | 22 | 22 | 11 / 11 | 0 | 0 | 100.0% | 100.0% |
| **Total** | **4784** | **1751** | **1440 / 311** | **825** | **2208** | **68.0%** | **36.6%** |

---

## Failure & Unsupported Telemetry

### `rtest1.mac`
- **Top unsupported:** `expected_parse_error` (89), `fn:orderlessp` (21), `parse_error` (15), `fn:symbolp` (10), `fn:string` (8), `fn:todd_coxeter` (6), `fn:ev` (5), `fn:exactly_1` (5), `fn:float_approx_equal` (5), `fn:sort` (4)
- **Sample mismatches:**
  - Pair #198: `block ([?errorsw : true], errcatch (log (0)))` — expected `[]`, got `[ln(0)]`

### `rtest_trig.mac`
- **Top unsupported:** `lisp:?floatp` (1), `parse:Parse error: Expected ',' or ')' at ':: b), save...` (1)
- **Sample mismatches:**
  - Pair #11: `ok` — expected `true`, got `bfloatp(cos(6/5)) and bfloatp(sin(6/5)) and bfloatp(tan(6/5)) and bfloatp((1/sin(6/5))) and bfloatp((1/cos(6/5))) and bfloatp((cos(6/5)/sin(6/5))) and bfloatp(cosh(6/5)) and bfloatp(sinh(6/5)) and bfloatp(tanh(6/5)) and bfloatp((1/sinh(6/5))) and bfloatp((1/cosh(6/5))) and bfloatp((cosh(6/5)/sinh(6/5)))`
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

  buggy)` — expected `[]`, got `ERR(runtime error: cannot apply nounify(cabs))`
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

  buggy)` — expected `[]`, got `ERR(runtime error: cannot apply nounify(cabs))`
  - Pair #63: `bfloat_trig_test(asin(x) + acos(x) - %pi/2, 1.0e-15)` — expected `true`, got `if unknown then true else maxerror`
  - Pair #77: `rectform(log(u))` — expected `((%i*atan2(0, u))+ln(abs(u)))`, got `ln(u)`
  - Pair #82: `sin(x/2)` — expected `(((-1^floor(((1/2 * x) / %pi)))*sqrt((1 + (-cos(x)))))/sqrt(2))`, got `(sqrt((1 + (-cos(x))))/sqrt(2))`
  - Pair #87: `sin(x2/2)` — expected `-(sqrt((1 + (-cos(x2))))/sqrt(2))`, got `(sqrt((1 + (-cos(x2))))/sqrt(2))`
  - Pair #91: `sin((2*%pi+%i*y2)/2)` — expected `(sqrt((1 + (-cosh(y2))))/sqrt(2))`, got `-(sqrt((1 + (-cos((%i * y2)))))/sqrt(2))`
  - Pair #95: `sin((2*%pi+%i*yneg)/2)` — expected `(sqrt((1 + (-cosh(yneg))))/sqrt(2))`, got `-(sqrt((1 + (-cos((%i * yneg)))))/sqrt(2))`
  - Pair #98: `cos(x/2)` — expected `(((-1^floor(((1/2 * (%pi + x)) / %pi)))*sqrt((1 + cos(x))))/sqrt(2))`, got `(sqrt((1 + cos(x)))/sqrt(2))`

### `rtest_integrate.mac`
- **Top unsupported:** `fn:integrate` (131), `fn:expand` (120), `expected_parse_error` (83), `fn:diffcheck` (41), `fn:multthru` (13), `fn:round` (13), `fn:risch` (11), `fn:niceindices` (10), `defint_unevaluated` (7), `fn:freeof` (3)
- **Sample mismatches:**
  - Pair #22: `integrate(%e^(a*sqrt(z^2)),z)` — expected `%e^(a*z)/a`, got `((%e ^ (a * sqrt((z ^ 2)))) / a)`
  - Pair #32: `integrate(sqrt(z^2)*%e^(a*z),z)` — expected `(a*z-1)*%e^(a*z)/a^2`, got `integrate((sqrt((z ^ 2)) * (%e ^ (a * z))), z)`
  - Pair #103: `integrate(z^5*%e^(a*sqrt(z)),z)` — expected `2*(a^11*z^(11/2)-11*a^10*z^5+110*a^9*z^(9/2)-990*a^8*z^4 ...`, got `integrate(((z ^ 5) * (%e ^ (a * sqrt(z)))), z)`
  - Pair #109: `diffcheck(integrate(z^(v-1)*a^(d+b*z^r),z),z,radcan)` — expected `z^(v-1)*a^(d+b*z^r)`, got `integrate(((z ^ (v - 1)) * (a ^ (d + (b * (z ^ r))))), z)`
  - Pair #111: `diffcheck(integrate(z^(v-1)*%e^(b+a*z^r),z),z,factor)` — expected `z^(v-1)*%e^(b+a*z^r)`, got `integrate(((z ^ (v - 1)) * (%e ^ (b + (a * (z ^ r))))), z)`
  - Pair #119: `integrate(z*%e^(c*z)/(b+a*z),z)` — expected `z*%e^(c*z)/(a*c*z+b*c)-b*'integrate(%e^(c*z)/(a^2*c*z^2+2...`, got `integrate(((z * (%e ^ (c * z))) / (b + (a * z))), z)`
  - Pair #120: `integrate(z^2*%e^(c*z)/(b+a*z),z)` — expected `(c*z^2-z)*%e^(c*z)/(a*c^2*z+b*c^2)-'integrate( (b*c*z-b)*...`, got `integrate((((z ^ 2) * (%e ^ (c * z))) / (b + (a * z))), z)`
  - Pair #121: `integrate(z*%e^(c*z)/(b+a*z)^2,z)` — expected `'integrate((a*z-b)*%e^(c*z)/(a^3*c*z^3+3*a^2*b*c*z^2+3*a*...`, got `integrate(((z * (%e ^ (c * z))) / ((b + (a * z)) ^ 2)), z)`
  - Pair #122: `integrate(z^2*%e^(c*z)/(b+a*z)^2,z)` — expected `z^2*%e^(c*z)/(a^2*c*z^2+2*a*b*c*z+b^2*c) -2*b*'integrate(...`, got `integrate((((z ^ 2) * (%e ^ (c * z))) / ((b + (a * z)) ^ ...`
  - Pair #123: `integrate(z^3*%e^(c*z)/(b+a*z)^2,z)` — expected `'integrate((2*b^2*c*z+2*b^2)*%e^(c*z)/(a^4*c^2*z^3+3*a^3*...`, got `integrate((((z ^ 3) * (%e ^ (c * z))) / ((b + (a * z)) ^ ...`

### `rtest_limit.mac`
- **Top unsupported:** `cas_none:limit` (121), `expected_parse_error` (27), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (18), `fn:tlimit` (15), `fn:gruntz` (13), `fn:limit` (9), `limit_bad_dir` (5), `defint_unevaluated` (4), `fn:newcontext` (3), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: ")" }` (3)
- **Sample mismatches:**
  - Pair #193: `reset(%piargs)` — expected `[%piargs]`, got `done`
  - Pair #264: `contexts` — expected `[initial,global]`, got `contexts`

### `rtest_taylor.mac`
- **Top unsupported:** `fn:taylor` (57), `cas_none:taylor` (55), `expected_parse_error` (17), `fn:taylorinfo` (9), `expr_too_large` (4), `fn:diff` (4), `fn:pade` (4), `fn:trigsimp` (4), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (4), `parse_error` (3)
- **Sample mismatches:**
  - Pair #20: `ratdisrep(taylor(1 + sqrt(6) * x + %pi*x^2,x,-%phi,9))` — expected `%pi*(x+%phi)^2+(sqrt(6)-2*%phi*%pi)*(x+%phi)+(%phi+1)*%pi...`, got `(((0 + (((1 + (sqrt(6) * (-%phi))) + (%pi * ((-%phi) * (-...`
  - Pair #26: `ratdisrep(tp^2)` — expected `1+x`, got `((1 + ((-1/8 * (x ^ 2)) + ((1/2 * x) + ((1/16 * (x ^ 3)) ...`
  - Pair #28: `ratdisrep(tp^(4/3))` — expected `1+x`, got `(((-3/32 * (x ^ 2)) + ((-45/2048 * (x ^ 4)) + ((3/4 * x) ...`
  - Pair #64: `taylor(exp(x),x,0,7)` — expected `''(sum(x^k / k!,k,0,7))`, got `((((((((0 + (1 * 1)) + (1 * (x ^ 1))) + (1/2 * (x ^ 2))) ...`
  - Pair #65: `taylor(exp(-x),x,0,7)` — expected `''(sum((-x)^k / k!,k,0,7))`, got `((((((((0 + (1 * 1)) + ((-1) * (x ^ 1))) + (1/2 * (x ^ 2)...`
  - Pair #148: `qq^2` — expected `16+32*(x-1)+24*(x-1)^2+8*(x-1)^3`, got `(((4 * x) + ((x + (-1)) * (x + (-1)))) ^ 2)`
  - Pair #175: `taylor(tan(x)/(x-%pi-1),x,%pi+1,2)` — expected `tan(1)/(x-%pi-1)+(tan(1)^2+1)+(tan(1)^3+tan(1))*(x-%pi-1)...`, got `(((0 + (((sin((%pi + 1)) * (1 / cos((%pi + 1)))) * (1 / (...`
  - Pair #176: `taylor(cot(x)/(x-%pi-1),x,%pi+1,2)` — expected `1/(tan(1)*(x-%pi-1))-(tan(1)^2+1)/tan(1)^2 +((tan(1)^2+1)...`, got `(((0 + (((cos((%pi + 1)) * (1 / sin((%pi + 1)))) * (1 / (...`
  - Pair #241: `contexts` — expected `[initial, global]`, got `contexts`

### `rtest_carg.mac`
- **Top unsupported:** `expected_parse_error` (8), `fn:abs` (1), `fn:signum` (1)

### `rtest_sign.mac`
- **Top unsupported:** `expected_parse_error` (78), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (21), `fn:map` (14), `unsupported:declare` (9), `fn:second` (8), `parse_error` (8), `unsupported_relation` (7), `parse_error:Syntax { message: "Parsing Error: ContextError { context: [], cause: None }", remaining: "\"foo\"" }` (6), `fn:facts` (5), `fn:killcontext` (5)
- **Sample mismatches:**
  - Pair #58: `sign(x^(1/4))` — expected `pz`, got `pnz`
  - Pair #59: `sign(x^(1/4) + 1)` — expected `pos`, got `pnz`
  - Pair #60: `sign(-(x^(1/4) + 1))` — expected `neg`, got `pnz`
  - Pair #79: `sign(acosh(x))` — expected `pz`, got `pnz`
  - Pair #83: `sign(acos(x))` — expected `pos`, got `pz`
  - Pair #86: `sign(asin(x))` — expected `pos`, got `pnz`
  - Pair #87: `sign(atanh(x))` — expected `pos`, got `pnz`
  - Pair #90: `sign(asin(x))` — expected `nz`, got `pnz`
  - Pair #91: `sign(atanh(x))` — expected `nz`, got `pnz`
  - Pair #96: `sign(sqrt(2)/2 - 1/sqrt(2))` — expected `zero`, got `pnz`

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
  - Pair #37: `ode2( (x-1)^2*'diff(y,x,2)+(x-1)*'diff(y,x)+((x-1)^2-4)*y...` — expected `y=%k1*bessel_j(2,x-1)+%k2*bessel_y(2,x-1)`, got `y = ((%k1 * bessel_j(2, (x + (-1)))) + (%k2 * bessel_y(2,...`
  - Pair #39: `ode2( x^2*'diff(y,x,2)+x*'diff(y,x)+(x^2-1/9)*y=0, y, x)` — expected `y=bessel_j(-1/3,x)*%k2+bessel_j(1/3,x)*%k1`, got `y = ((%k1 * bessel_j(1/3, x)) + (%k2 * bessel_j((-1/3), x)))`
  - Pair #48: `method` — expected `variationofparameters`, got `bessel`
  - Pair #49: `yp` — expected `exp(x)/4`, got `yp`
  - Pair #51: `method` — expected `freeofy`, got `bessel`
  - Pair #53: `method` — expected `freeofx`, got `bessel`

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
  - Pair #35: `algsys(eqs:[y^2+x^2-(400-400/(2/q+1))^2=0, (-y-400/(2/q+1...` — expected `[[x = -(400*q*sqrt(-((q-2)/(q+2)))), y = -((400*q^2-800)/...`, got `[[x = (((-0) + sqrt((((((-640000) * (q ^ 6)) + ((-2560000...`
  - Pair #47: `algsys([x^2-x-b^2-b,2*x*y-2*y,y^2],[x,y])` — expected `[[x = -b, y = 0], [x = b+1, y = 0]]`, got `[[x = (((-(-1)) + sqrt((((4 * (b ^ 2)) + (4 * b)) + 1))) ...`
  - Pair #55: `block([%rnum:0], algsys(eqs:[b*c+a^2-1=0,b*d+a*b=0,c*d+a*...` — expected `[[a = -sqrt(1-%r1*%r2), b = %r1, c = %r2, d = sqrt(1-%r1*...`, got `[[a = (-1), b = 0, c = 0, d = (-1)], [a = (-1), b = 0, c ...`

### `rtest_abs.mac`
- **Sample mismatches:**
  - Pair #30: `abs(zip * x)` — expected `0`, got `(zip*abs(x))`
  - Pair #31: `is(equal(abs(1 + zip),1))` — expected `true`, got `unknown`
  - Pair #48: `abs([a]), listarith : true` — expected `[(1+a)]`, got `[abs(a)]`
  - Pair #52: `(remrule(abs, first(abs_rules)), remrule(abs, second(abs_rules)),0)` — expected `0`, got `ERR(runtime error: second: index out of bounds)`
  - Pair #58: `'abs(1)` — expected `1`, got `abs(1)`
  - Pair #59: `'abs(1+x^2)` — expected `(1+(x^2))`, got `abs((1+(x^2)))`
  - Pair #60: `'abs(abs(x))` — expected `abs(x)`, got `abs(abs(x))`
  - Pair #61: `ratsubst(x,x^2,abs(1+x^3))` — expected `(1+(x^2))`, got `abs((1 + (x ^ 3)))`
  - Pair #65: `abs(signum(1/x))` — expected `1`, got `abs(signum((1 / x)))`
  - Pair #66: `is(equal(op(abs(a.b)), abs))` — expected `true`, got `false`

### `rtest_atan2.mac`
- **Sample mismatches:**
  - Pair #30: `atan2(sin(x), cos(x))` — expected `(x+(-2*(%pi*ceiling(((1/2 * ((-%pi) + x)) / %pi)))))`, got `atan2(sin(x), cos(x))`
  - Pair #39: `integrate(atan2(sin(x),cos(x)),x,0,9*%pi)` — expected `(1/2*(%pi^2))`, got `integrate(atan2(sin(x), cos(x)),x,0,(9*%pi))`
  - Pair #40: `limit(atan2(epsilon, -1), epsilon, 0, plus)` — expected `%pi`, got `limit(atan2(epsilon, (-1)),epsilon,0,plus)`
  - Pair #41: `limit(atan2(epsilon, -1), epsilon, 0, minus)` — expected `-%pi`, got `limit(atan2(epsilon, (-1)),epsilon,0,minus)`
  - Pair #42: `limit(atan2(-1, epsilon), epsilon, 0, plus)` — expected `(-1/2*%pi)`, got `limit(atan2((-1), epsilon),epsilon,0,plus)`
  - Pair #43: `limit(atan2(-1, epsilon), epsilon, 0, minus)` — expected `(-1/2*%pi)`, got `limit(atan2((-1), epsilon),epsilon,0,minus)`
  - Pair #59: `block([ans], 
  assume(equal(x,0)),
  ans : errcatch(atan2(x,x)),
  forget(equal(x,0)),
  ans)` — expected `[]`, got `[atan2(x, x)]`
  - Pair #63: `block([ans : atan2(inf,inf)],
  [inpart(ans,0), args(ans)])` — expected `[atan2,[inf,inf]]`, got `[*,[1/4,%pi]]`
  - Pair #64: `'atan2(9,0)` — expected `(1/2*%pi)`, got `atan2(9,0)`
  - Pair #65: `integrate(sin(t)*atan2(2*sin(t),1-2*cos(t)),t,0,%pi)` — expected `(1/4*%pi)`, got `integrate((atan2((2 * sin(t)), (1 + ((-2) * cos(t))))*sin(t)),t,0,%pi)`

### `rtest_log.mac`
- **Top unsupported:** `expected_parse_error` (32), `fn:log` (28), `fn:subst` (6), `parse_error` (6), `fn:close_to` (4), `fn:makelist` (4), `fn:determinant` (3), `cas_none:ode2` (2), `defint_unevaluated` (2), `cas_none:limit` (1)
- **Sample mismatches:**
  - Pair #6: `log([exp(1), exp(2), exp(-2), exp(n), exp(n+2)])` — expected `[1, 2, -2, n, n+2]`, got `ln(matrix([exp(1), exp(2), exp((-2)), exp(n), exp((n + 2)...`
  - Pair #8: `log([1, 1.0, 1.0b0])` — expected `[0, 0.0, 0.0b0]`, got `ln(matrix([1, 1, 1]))`
  - Pair #20: `conjugate(log(xp+%i*y))` — expected `log(xp-%i*y)`, got `((1/2 * ln(((xp * xp) + (y * y)))) - (atan2(y, xp) * %i))`
  - Pair #21: `conjugate(log(10+%i*y))` — expected `log(10-%i*y)`, got `((1/2 * ln((100 + (y * y)))) - (atan((y / 10)) * %i))`
  - Pair #44: `domain` — expected `real`, got `domain`
  - Pair #45: `logexpand` — expected `true`, got `logexpand`
  - Pair #87: `imagpart(log(x))` — expected `atan2(0,x)`, got `0`
  - Pair #95: `integrate(z^(v-1)*log(z),z)` — expected `z^v*log(z)/v-z^v/v^2`, got `integrate(((z ^ (v - 1)) * ln(z)), z)`
  - Pair #105: `radcan(diff(integrate(1/z*log((a+b*z)/(c+d*z))^2,z), z) -...` — expected `0`, got `(((-(ln(((a + (z * b)) / (c + (z * d)))) ^ 2)) + (z * dif...`

### `rtest_power.mac`
- **Top unsupported:** `cas_none:limit` (11), `fn:hgfred` (3), `fn:supcontext` (1), `unsupported:declare` (1)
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
  - Pair #9: `limit([sqrt(inf), sqrt(-inf), sqrt(minf), sqrt(-minf), sqrt(infinity)])` — expected `[inf,infinity,infinity,inf,infinity]`, got `limit([sqrt(inf),sqrt((-inf)),sqrt(minf),sqrt((-minf)),sqrt(infinity)])`
  - Pair #10: `limit(sqrt(x),x,inf)` — expected `inf`, got `limit(sqrt(x),x,inf)`
  - Pair #11: `limit(sqrt(x),x,-inf)` — expected `infinity`, got `limit(sqrt(x),x,-inf)`
  - Pair #12: `limit(sqrt(x),x,minf)` — expected `infinity`, got `limit(sqrt(x),x,minf)`
  - Pair #13: `limit(sqrt(x),x,-minf)` — expected `inf`, got `(((((((((1+(((-minf*(1/-minf))+-1)*1/2))+((((-minf*(1/-minf))+-1)*((-minf*(1/-minf))+-1))*-1/8))+(((((-minf*(1/-minf))+-1)*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*1/16))+((((((-minf*(1/-minf))+-1)*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*-5/128))+(((((((-minf*(1/-minf))+-1)*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*7/256))+((((((((-minf*(1/-minf))+-1)*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*-21/1024))+(((((((((-minf*(1/-minf))+-1)*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*33/2048))+((((((((((-minf*(1/-minf))+-1)*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*((-minf*(1/-minf))+-1))*-429/32768))*(-minf^1/2))`
  - Pair #26: `closeto(
  sqrt(0.5b0*%i),
  0.500000000000000000000000000000000000000000000000000000000000000000000000b0 +
  0.500000000000000000000000000000000000000000000000000000000000000000000000b0*%i,
  1.0b-72)` — expected `true`, got `abs(((-1/2 + (-1/2 * %i)) + (sqrt(%i) * sqrt(1/2))))`
  - Pair #33: `conjugate(sqrt(2+%i*y))` — expected `sqrt((2 + (-(%i * y))))`, got `((exp((1/4 * ln((4 + (y ^ 2)))))*cos((1/2 * atan((1/2 * y)))))+-((%i*exp((1/4 * ln((4 + (y ^ 2))))))*sin((1/2 * atan((1/2 * y))))))`
  - Pair #37: `conjugate(sqrt(x+%i*y))` — expected `sqrt((x + (-(%i * y))))`, got `((exp((1/4 * ln(((x ^ 2) + (y ^ 2)))))*cos((1/2 * atan2(y, x))))+-((%i*exp((1/4 * ln(((x ^ 2) + (y ^ 2))))))*sin((1/2 * atan2(y, x)))))`
  - Pair #40: `sqrt(taylor(x,x,x0,2))` — expected `((sqrt(x0)+((1/2*(x+-x0))/sqrt(x0)))+-((1/8*((x+-x0)^2))/(x0^3/2)))`, got `sqrt(x)`
  - Pair #43: `taylor(sqrt(x), x, inf, 2)` — expected `sqrt(x)`, got `taylor(sqrt(x),x,inf,2)`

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
  - Pair #11: `[ra (foobar), ri (17290), rs ("foobar"), rf (17.29), rb (false)]` — expected `[[foobar],1729,foobar1729,17,0]`, got `[[aa],1729,concat(ss,"1729"),false,if(false, 1, 0)]`
  - Pair #12: `[ra (foo + bar), ri (17290.0), rs (foobar), rf (1729), rb (foo (bar))]` — expected `[false,false,false,false,false]`, got `[false,1729,false,false,false]`
  - Pair #13: `[pa (foobar), pi (17290), ps ("foobar"), pf (1729.0), pb (false)]` — expected `[[aa = foobar],[ii = 17290],[ss = foobar],[ff = 1729],[bb = false]]`, got `[[aa = foobar],[ii = 17290],[ss = "foobar"],false,[bb = false]]`
  - Pair #14: `[pa (foo + bar), pi (17290.0), ps (foobar), pf (1729), pb (foo (bar))]` — expected `[false,false,false,false,false]`, got `[false,[ii = 17290],false,false,false]`
  - Pair #17: `[r1 (foo (bar)), r2 (log (u + v) < log (u - v))]` — expected `[bar(foo),(u+v) < (u+-v)]`, got `[bar(foo),false]`
  - Pair #18: `[p1 (foo (bar)), p2 (log (u + v) < log (u - v))]` — expected `[[b = bar,a = foo],[y = (u+-v),x = (u+v),f = log]]`, got `[[a = foo,b = bar],false]`
  - Pair #23: `[log (u + v) < log (u - v), cosh (u + v) < cosh (u - v)]` — expected `[(u+v) < (u+-v),cosh((u + v)) < cosh((u + (-v)))]`, got `[ln((u + v)) < ln((u + (-v))),cosh((u + v)) < cosh((u + (-v)))]`
  - Pair #24: `[sinh (u + v) > sinh (u * v), sin (u + v) > sin (u * v)]` — expected `[(u+v) > (u*v),sin((u + v)) > sin((u * v))]`, got `[sinh((u + v)) > sinh((u * v)),sin((u + v)) > sin((u * v))]`
  - Pair #32: `[fb1 (100), fb2 (100), fb3 (100), fb4 (100), fb5 (100), fb6 (100), fb7 (100)]` — expected `[gb(100),gb(100),gb(100),gb(100),gb(100),gb(100),gb(100)]`, got `[gb(100),fb2(100),fb3(100),fb4(100),fb5(100),fb6(100),fb7(100)]`
  - Pair #37: `[fc1 (x + y), fc2 (x + y), fc3 (x + y), fc4 (x + y), fc5 (x + y), fc6 (x + y)]` — expected `[gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y)),gc((x+y))]`, got `[fc1((x+y)),fc2((x+y)),fc3((x+y)),fc4((x+y)),fc5((x+y)),fc6((x+y))]`

### `rtest_great.mac`
- **Top unsupported:** `lisp:?great` (1)
- **Sample mismatches:**
  - Pair #10: `orderlessp(l[1],l[2])` — expected `true`, got `false`
  - Pair #12: `orderlessp(l[1],l[3])` — expected `true`, got `false`

### `rtest_round.mac`
- **Sample mismatches:**
  - Pair #28: `round(n!)` — expected `(n)!`, got `round((n)!)`
  - Pair #32: `round(o+1/2)` — expected `(1+o)`, got `o`
  - Pair #33: `round(o-1/2)` — expected `(-1+o)`, got `o`
  - Pair #39: `round(x) + round(-x)` — expected `0`, got `(round(x)+round((-x)))`
  - Pair #40: `round(a-b) + round(b-a)` — expected `0`, got `(round(((-a) + b))+round((a + (-b))))`
  - Pair #69: `truncate(n!)` — expected `(n)!`, got `truncate((n)!)`
  - Pair #72: `truncate(x) + truncate(-x)` — expected `0`, got `(truncate(x)+truncate((-x)))`
  - Pair #73: `truncate(a-b) + truncate(b-a)` — expected `0`, got `(truncate(((-a) + b))+truncate((a + (-b))))`
  - Pair #81: `truncate(-x)` — expected `-%pi`, got `truncate(-x)`
  - Pair #83: `round(-x)` — expected `-sqrt(3)`, got `round(-x)`
