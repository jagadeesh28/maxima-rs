# Maxima 5.50 Upstream `.mac` Golden Parity Scoreboard

Generated automatically by `tests/integration/golden_parity.rs` (`golden_upstream_mac_parity_scoreboard`).

| Suite | Total Pairs | Passed | Failed | Unsupported | Supported Pass Rate |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `rtest1.mac` | 208 | 19 | 1 | 188 | 95.0% |
| `rtest_trig.mac` | 187 | 96 | 23 | 68 | 80.7% |
| `rtest_integrate.mac` | 887 | 197 | 244 | 446 | 44.7% |
| `rtest_limit.mac` | 289 | 36 | 6 | 247 | 85.7% |
| `rtest_taylor.mac` | 242 | 48 | 15 | 179 | 76.2% |
| `rtest_carg.mac` | 55 | 45 | 0 | 10 | 100.0% |
| `rtest_sign.mac` | 656 | 305 | 167 | 184 | 64.6% |
| `rtest_laplace.mac` | 112 | 4 | 1 | 107 | 80.0% |
| `rtestode.mac` | 109 | 53 | 15 | 41 | 77.9% |
| `rtest_algsys.mac` | 75 | 10 | 0 | 65 | 100.0% |
| **Total** | **2820** | **813** | **472** | **1535** | **63.3%** |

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
  - Pair #47: `integrate(sqrt(z)*%e^(a*z),z)` — expected `-((gamma_incomplete(3/2,-(a*z))*z^(3/2))/(-(a*z))^(3/2))`, got `((-((z ^ 3/2) * gamma_incomplete(3/2, (-(a * z))))) / ((-...`
  - Pair #50: `integrate(z^(3/2)*%e^(a*z),z)` — expected `-((gamma_incomplete(5/2,-(a*z))*z^(5/2))/(-(a*z))^(5/2))`, got `((-((z ^ 5/2) * gamma_incomplete(5/2, (-(a * z))))) / ((-...`
  - Pair #53: `integrate(z^(5/2)*%e^(a*z),z)` — expected `-((gamma_incomplete(7/2,-(a*z))*z^(7/2))/(-(a*z))^(7/2))`, got `((-((z ^ 7/2) * gamma_incomplete(7/2, (-(a * z))))) / ((-...`
  - Pair #56: `integrate(z^(7/2)*%e^(a*z),z)` — expected `-((gamma_incomplete(9/2,-(a*z))*z^(9/2))/(-(a*z))^(9/2))`, got `((-((z ^ 9/2) * gamma_incomplete(9/2, (-(a * z))))) / ((-...`
  - Pair #59: `integrate(z^(9/2)*%e^(a*z),z)` — expected `-((gamma_incomplete(11/2,-(a*z))*z^(11/2))/(-(a*z))^(11/2))`, got `((-((z ^ 11/2) * gamma_incomplete(11/2, (-(a * z))))) / (...`
  - Pair #76: `integrate(%e^(a*z+b)/sqrt(z),z)` — expected `-((%e^b*gamma_incomplete(1/2,-(a*z))*sqrt(z))/sqrt(-(a*z)))`, got `((-(exp(b) * ((z ^ 1/2) * gamma_incomplete(1/2, (-(a * z)...`
  - Pair #119: `integrate(z*%e^(c*z)/(b+a*z),z)` — expected `z*%e^(c*z)/(a*c*z+b*c)-b*'integrate(%e^(c*z)/(a^2*c*z^2+2...`, got `integrate(((z * (%e ^ (c * z))) / (b + (a * z))), z)`
  - Pair #120: `integrate(z^2*%e^(c*z)/(b+a*z),z)` — expected `(c*z^2-z)*%e^(c*z)/(a*c^2*z+b*c^2)-'integrate( (b*c*z-b)*...`, got `integrate((((z ^ 2) * (%e ^ (c * z))) / (b + (a * z))), z)`
  - Pair #121: `integrate(z*%e^(c*z)/(b+a*z)^2,z)` — expected `'integrate((a*z-b)*%e^(c*z)/(a^3*c*z^3+3*a^2*b*c*z^2+3*a*...`, got `integrate(((z * (%e ^ (c * z))) / ((b + (a * z)) ^ 2)), z)`
  - Pair #122: `integrate(z^2*%e^(c*z)/(b+a*z)^2,z)` — expected `z^2*%e^(c*z)/(a^2*c*z^2+2*a*b*c*z+b^2*c) -2*b*'integrate(...`, got `integrate((((z ^ 2) * (%e ^ (c * z))) / ((b + (a * z)) ^ ...`

### `rtest_limit.mac`
- **Top unsupported:** `cas_none:limit` (107), `fn:limit` (69), `expected_parse_error` (27), `fn:tlimit` (15), `fn:gruntz` (13), `defint_unevaluated` (4), `fn:newcontext` (3), `fn:killcontext` (2), `assume_contradiction` (1), `cas_none:sum` (1)
- **Sample mismatches:**
  - Pair #106: `limit(log(-1+x*%i), x, 0, plus)` — expected `%i*%pi`, got `ln((-1))`
  - Pair #107: `limit(log(-1+x*%i), x, 0, minus)` — expected `-%i*%pi`, got `ln((-1))`
  - Pair #183: `limit(x / (x+2^x+cos(x)),x,-inf)` — expected `1`, got `((-inf) * (1 / (((-inf) + exp(((-inf) * ln(2)))) + cos((-...`
  - Pair #193: `reset(%piargs)` — expected `[%piargs]`, got `done`
  - Pair #225: `limit(log(1 - exp(x)), x, 0, plus)` — expected `infinity`, got `minf`
  - Pair #264: `contexts` — expected `[initial,global]`, got `contexts`

### `rtest_taylor.mac`
- **Top unsupported:** `fn:taylor` (60), `cas_none:taylor` (51), `expected_parse_error` (17), `fn:taylorinfo` (9), `expr_too_large` (4), `fn:diff` (4), `fn:trigsimp` (4), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (4), `fn:pade` (3), `parse_error` (3)
- **Sample mismatches:**
  - Pair #20: `ratdisrep(taylor(1 + sqrt(6) * x + %pi*x^2,x,-%phi,9))` — expected `%pi*(x+%phi)^2+(sqrt(6)-2*%phi*%pi)*(x+%phi)+(%phi+1)*%pi...`, got `(((0 + (((1 + (sqrt(6) * (-%phi))) + (%pi * ((-%phi) * (-...`
  - Pair #26: `ratdisrep(tp^2)` — expected `1+x`, got `((1 + ((-1/8 * (x ^ 2)) + ((1/2 * x) + ((1/16 * (x ^ 3)) ...`
  - Pair #28: `ratdisrep(tp^(4/3))` — expected `1+x`, got `(((-3/32 * (x ^ 2)) + ((-45/2048 * (x ^ 4)) + ((3/4 * x) ...`
  - Pair #64: `taylor(exp(x),x,0,7)` — expected `''(sum(x^k / k!,k,0,7))`, got `((((((((0 + (1 * 1)) + (1 * (x ^ 1))) + (1/2 * (x ^ 2))) ...`
  - Pair #65: `taylor(exp(-x),x,0,7)` — expected `''(sum((-x)^k / k!,k,0,7))`, got `((((((((0 + (1 * 1)) + ((-1) * (x ^ 1))) + (1/2 * (x ^ 2)...`
  - Pair #117: `taylor(x/log(x),x,inf,1)` — expected `x/log(x)`, got `((0 + ((inf * (1 / ln(inf))) * 1)) + (((inf * (-((1 / ln(...`
  - Pair #120: `taylor((log(n)-n)/(log(n)-1),n,inf,1)` — expected `((-1/log(n)))*n+(1+1/log(n))`, got `((0 + (((ln(inf) + (-inf)) * (1 / (ln(inf) + (-1)))) * 1)...`
  - Pair #127: `taylor(1/x^2,x,minf,2)` — expected `1/x^2`, got `(((0 + ((1 / (minf * minf)) * 1)) + ((-((1 / (minf * minf...`
  - Pair #128: `taylor(1/x^2,x,-inf,2)` — expected `1/x^2`, got `(((0 + ((1 / ((-inf) * (-inf))) * 1)) + ((-((1 / ((-inf) ...`
  - Pair #133: `taylor(exp(x), x, minf, 1)` — expected `exp(x)`, got `((0 + (exp(minf) * 1)) + (exp(minf) * ((x - minf) ^ 1)))`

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
- **Top unsupported:** `fn:laplace` (57), `expected_parse_error` (26), `fn:mycompare` (12), `fn:makefact` (5), `fn:assuming` (2), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (2), `fn:killcontext` (1), `fn:map` (1), `fn:newcontext` (1)
- **Sample mismatches:**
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
- **Top unsupported:** `fn:algsys` (56), `fn:ratsimp` (4), `fn:float` (2), `cas_none:float` (1), `fn:freeof` (1), `fn:map` (1)
