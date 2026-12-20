# Maxima 5.50 Upstream `.mac` Golden Parity Scoreboard

Generated automatically by `tests/integration/golden_parity.rs` (`golden_upstream_mac_parity_scoreboard`).

| Suite | Total Pairs | Passed | Symbolic / Numeric | Failed | Unsupported | Supported Pass Rate | Total Pass Rate |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `rtest1.mac` | 208 | 19 | 17 / 2 | 1 | 188 | 95.0% | 9.1% |
| `rtest_trig.mac` | 187 | 96 | 66 / 30 | 23 | 68 | 80.7% | 51.3% |
| `rtest_integrate.mac` | 887 | 230 | 134 / 96 | 211 | 446 | 52.2% | 25.9% |
| `rtest_limit.mac` | 289 | 47 | 45 / 2 | 2 | 240 | 95.9% | 16.3% |
| `rtest_taylor.mac` | 242 | 52 | 44 / 8 | 9 | 181 | 85.2% | 21.5% |
| `rtest_carg.mac` | 55 | 45 | 35 / 10 | 0 | 10 | 100.0% | 81.8% |
| `rtest_sign.mac` | 656 | 305 | 305 / 0 | 167 | 184 | 64.6% | 46.5% |
| `rtest_laplace.mac` | 112 | 46 | 31 / 15 | 2 | 64 | 95.8% | 41.1% |
| `rtestode.mac` | 109 | 53 | 39 / 14 | 15 | 41 | 77.9% | 48.6% |
| `rtest_algsys.mac` | 75 | 35 | 12 / 23 | 15 | 25 | 70.0% | 46.7% |
| `rtest_abs.mac` | 154 | 80 | 34 / 46 | 35 | 39 | 69.6% | 51.9% |
| `rtest_atan2.mac` | 79 | 34 | 6 / 28 | 26 | 19 | 56.7% | 43.0% |
| `rtest_log.mac` | 140 | 38 | 24 / 14 | 9 | 93 | 80.9% | 27.1% |
| `rtest_power.mac` | 72 | 31 | 20 / 11 | 25 | 16 | 55.4% | 43.1% |
| `rtest_sqrt.mac` | 316 | 50 | 29 / 21 | 24 | 242 | 67.6% | 15.8% |
| `rtest_sqdnst.mac` | 13 | 1 | 1 / 0 | 0 | 12 | 100.0% | 7.7% |
| `rtest_signum.mac` | 109 | 7 | 7 / 0 | 4 | 98 | 63.6% | 6.4% |
| `rtest_maxmin.mac` | 114 | 13 | 13 / 0 | 3 | 98 | 81.2% | 11.4% |
| `rtest_allnummod.mac` | 572 | 44 | 44 / 0 | 9 | 519 | 83.0% | 7.7% |
| `rtest_rules.mac` | 241 | 12 | 12 / 0 | 0 | 229 | 100.0% | 5.0% |
| `rtest_great.mac` | 31 | 7 | 6 / 1 | 2 | 22 | 77.8% | 22.6% |
| **Total** | **4661** | **1245** | **924 / 321** | **582** | **2834** | **68.1%** | **26.7%** |

---

## Failure & Unsupported Telemetry

### `rtest1.mac`
- **Top unsupported:** `expected_parse_error` (89), `fn:orderlessp` (21), `parse_error` (15), `fn:symbolp` (10), `fn:string` (8), `fn:todd_coxeter` (6), `fn:ev` (5), `fn:exactly_1` (5), `fn:float_approx_equal` (5), `fn:sort` (4)
- **Sample mismatches:**
  - Pair #198: `block ([?errorsw : true], errcatch (log (0)))` — expected `[]`, got `[ln(0)]`

### `rtest_trig.mac`
- **Top unsupported:** `expected_parse_error` (25), `parse_error` (10), `fn:atan2` (8), `fn:append` (6), `fn:float_trig_test` (3), `fn:subst` (3), `fn:csch` (2), `fn:acoth` (1), `fn:acsch` (1), `fn:bfloat_trig_test` (1)
- **Sample mismatches:**
  - Pair #91: `sin((2*%pi+%i*y2)/2)` — expected `sqrt(1-cos(2*%pi+%i*y2))/sqrt(2)`, got `(-(sqrt((1 - cos((%i * y2)))) / sqrt(2)))`
  - Pair #94: `sin((x1+%i*yneg)/2)` — expected `sqrt(1-cos(x1+%i*yneg))/sqrt(2)`, got `(-(sqrt((1 - cos((x1 + (%i * yneg))))) / sqrt(2)))`
  - Pair #95: `sin((2*%pi+%i*yneg)/2)` — expected `sqrt(1-cos(2*%pi+%i*yneg))/sqrt(2)`, got `(-(sqrt((1 - cos((%i * yneg)))) / sqrt(2)))`
  - Pair #103: `cos(%i*y2/2)` — expected `sqrt(1+cos(%i*y2))/sqrt(2)`, got `(-(sqrt((1 + cos((%i * y2)))) / sqrt(2)))`
  - Pair #104: `cos((%pi+%i*y2)/2)` — expected `sqrt(1+cos(%pi+%i*y2))/sqrt(2)`, got `(-(sqrt((1 + (-cos((%i * y2))))) / sqrt(2)))`
  - Pair #107: `cos((x1+%i*yneg)/2)` — expected `sqrt(1+cos(x1+%i*yneg))/sqrt(2)`, got `(-(sqrt((1 + cos((x1 + (%i * yneg))))) / sqrt(2)))`
  - Pair #108: `cos((%pi+%i*yneg)/2)` — expected `sqrt(1+cos(%pi+%i*yneg))/sqrt(2)`, got `(-(sqrt((1 + (-cos((%i * yneg))))) / sqrt(2)))`
  - Pair #112: `sinh(x/2)` — expected `abs(x)/x*sqrt((cosh(x)-1)/2)`, got `sqrt(((cosh(x) + (-1)) / 2))`
  - Pair #116: `sinh(%i*x1/2)` — expected `abs(x1)/x1*sqrt((cosh(%i*x1)-1)/2)`, got `sqrt(((cosh((%i * x1)) + (-1)) / 2))`
  - Pair #118: `sinh((xneg+%i*x1)/2)` — expected `sqrt((xneg+%i*x1)^2)/(xneg+%i*x1)*sqrt((cosh(xneg+%i*x1)-...`, got `sqrt(((cosh((xneg + (%i * x1))) + (-1)) / 2))`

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
- **Top unsupported:** `fn:abs` (13), `expected_parse_error` (11), `parse_error` (4), `fn:ratsubst` (3), `declare_contradiction` (1), `fn:facts` (1), `fn:remove` (1), `fn:remrule` (1), `fn:subst` (1), `fn:tellsimp` (1)
- **Sample mismatches:**
  - Pair #12: `abs(inf)` — expected `inf`, got `abs(inf)`
  - Pair #13: `abs(minf)` — expected `inf`, got `abs(minf)`
  - Pair #14: `abs(infinity)` — expected `inf`, got `abs(infinity)`
  - Pair #15: `abs(und)` — expected `und`, got `abs(und)`
  - Pair #16: `abs(ind)` — expected `ind`, got `abs(ind)`
  - Pair #18: `abs(%phi)` — expected `%phi`, got `abs(%phi)`
  - Pair #19: `abs(%i)` — expected `1`, got `abs(%i)`
  - Pair #20: `abs(1 + %i)` — expected `sqrt(2)`, got `abs((1 + %i))`
  - Pair #22: `abs((1 + %i) / (1-%i))` — expected `1`, got `abs(((1 + %i) / (1 - %i)))`
  - Pair #23: `abs((1 + %i) * (1-%i))` — expected `2`, got `abs(((1 + %i) * (1 - %i)))`

### `rtest_atan2.mac`
- **Top unsupported:** `fn:makelist` (8), `cas_none:limit` (4), `defint_unevaluated` (3), `expected_parse_error` (1), `fn:facts` (1), `fn:inpart` (1), `fn:subst` (1)
- **Sample mismatches:**
  - Pair #10: `errcatch(atan2(0, 0))` — expected `[]`, got `[atan2(0, 0)]`
  - Pair #11: `atan2(0, inf)` — expected `0`, got `atan2(0, inf)`
  - Pair #12: `atan2(zerob, inf)` — expected `0`, got `atan2(zerob, inf)`
  - Pair #13: `atan2(zeroa, inf)` — expected `0`, got `atan2(zeroa, inf)`
  - Pair #14: `atan2(0, -inf)` — expected `%pi`, got `atan2(0, (-inf))`
  - Pair #15: `atan2(zerob, -inf)` — expected `-%pi`, got `atan2(zerob, (-inf))`
  - Pair #16: `atan2(zeroa, -inf)` — expected `%pi`, got `atan2(zeroa, (-inf))`
  - Pair #17: `atan2(0,minf)` — expected `%pi`, got `atan2(0, minf)`
  - Pair #18: `atan2(zerob,minf)` — expected `-%pi`, got `atan2(zerob, minf)`
  - Pair #19: `atan2(zeroa,minf)` — expected `%pi`, got `atan2(zeroa, minf)`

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
- **Top unsupported:** `fn:closeto` (169), `expected_parse_error` (29), `fn:expr` (19), `defint_unevaluated` (8), `cas_none:limit` (7), `fn:hgfred` (3), `parse_error` (2), `cas_none:laplace` (1), `cas_none:ode2` (1), `cas_none:taylor` (1)
- **Sample mismatches:**
  - Pair #3: `sqrt([0, 0.0, 0.0b0])` — expected `[0, 0.0, 0.0b0]`, got `sqrt(matrix([0, 0, 0]))`
  - Pair #4: `sqrt([-1, -1.0, -1.0b0])` — expected `[%i, 1.0*%i, 1.0b0*%i]`, got `sqrt(matrix([(-1), (-1), (-1)]))`
  - Pair #5: `sqrt([%i, -%i])` — expected `[(-1)^(1/4), sqrt(-%i)]`, got `sqrt(matrix([%i, (-%i)]))`
  - Pair #7: `polarform(sqrt([-1, %i, -%i]))` — expected `[%e^(%i*%pi/2), %e^(%i*%pi/4), %e^(-%i*%pi/4)]`, got `((matrix([(-1), %i, (-%i)]) ^ 1/2) * exp((%i * (atan2(0, ...`
  - Pair #13: `limit(sqrt(x),x,-minf)` — expected `inf`, got `(((((((((1 + ((((-minf) * (1 / (-minf))) + (-1)) * 1/2)) ...`
  - Pair #32: `fpprec:save_fpprec` — expected `''save_fpprec`, got `fpprec`
  - Pair #33: `conjugate(sqrt(2+%i*y))` — expected `sqrt(2-%i*y)`, got `(((%e ^ (1/2 * (1/2 * ln((4 + (y * y)))))) * cos((1/2 * a...`
  - Pair #37: `conjugate(sqrt(x+%i*y))` — expected `sqrt(x-%i*y)`, got `(((%e ^ (1/2 * (1/2 * ln(((x * x) + (y * y)))))) * cos((1...`
  - Pair #55: `sqrt([-z,-x,-xp])` — expected `[sqrt(-z), sqrt(-x), %i*sqrt(xp)]`, got `sqrt(matrix([(-z), (-x), (-xp)]))`
  - Pair #56: `sqrt([-1/2, -3/4, -1, -3/2, -2])` — expected `[%i/sqrt(2), %i*sqrt(3)/2, %i, %i*sqrt(3)/sqrt(2), %i*sqr...`, got `sqrt(matrix([((-1) / 2), ((-3) / 4), (-1), ((-3) / 2), (-...`

### `rtest_sqdnst.mac`
- **Top unsupported:** `fn:sqrtdenest` (12)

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
- **Top unsupported:** `expected_parse_error` (115), `fn:defrule` (36), `fn:matchdeclare` (16), `fn:map` (5), `parse_error` (5), `fn:m1` (4), `fn:m2` (4), `fn:tellsimp` (3), `fn:tellsimpafter` (3), `fn:apply1` (2)

### `rtest_great.mac`
- **Top unsupported:** `fn:orderlessp` (6), `parse_error` (4), `fn:cardinality` (3), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (2), `expected_parse_error` (1), `fn:expand` (1), `fn:facts` (1), `fn:outermap` (1), `fn:sort` (1), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "/(b*f(c))" }` (1)
- **Sample mismatches:**
  - Pair #29: `values` — expected `[]`, got `values`
  - Pair #31: `contexts` — expected `[initial, global]`, got `contexts`
