# Maxima 5.50 Upstream `.mac` Golden Parity Scoreboard

Generated automatically by `tests/integration/golden_parity.rs` (`golden_upstream_mac_parity_scoreboard`).

| Suite | Total Pairs | Passed | Failed | Unsupported | Supported Pass Rate |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `rtest1.mac` | 208 | 19 | 0 | 189 | 100.0% |
| `rtest_trig.mac` | 187 | 64 | 43 | 80 | 59.8% |
| `rtest_integrate.mac` | 887 | 65 | 155 | 667 | 29.5% |
| `rtest_limit.mac` | 289 | 35 | 6 | 248 | 85.4% |
| `rtest_taylor.mac` | 242 | 44 | 15 | 183 | 74.6% |
| `rtest_carg.mac` | 55 | 28 | 6 | 21 | 82.4% |
| `rtest_sign.mac` | 656 | 188 | 210 | 258 | 47.2% |
| `rtest_laplace.mac` | 112 | 3 | 1 | 108 | 75.0% |
| `rtestode.mac` | 109 | 7 | 37 | 65 | 15.9% |
| `rtest_algsys.mac` | 75 | 10 | 0 | 65 | 100.0% |
| **Total** | **2820** | **463** | **473** | **1884** | **49.5%** |

---

## Failure & Unsupported Telemetry

### `rtest1.mac`
- **Top unsupported:** `expected_parse_error` (89), `fn:orderlessp` (21), `parse_error` (15), `fn:symbolp` (10), `fn:string` (8), `fn:todd_coxeter` (6), `fn:block` (5), `fn:ev` (5), `fn:exactly_1` (5), `fn:sort` (4)

### `rtest_trig.mac`
- **Top unsupported:** `expected_parse_error` (26), `fn:block` (14), `fn:subst` (11), `fn:atan2` (8), `parse_error` (6), `fn:float_trig_test` (3), `fn:acsch` (1), `fn:append` (1), `fn:bfloat_trig_test` (1), `fn:complexbigfloatp` (1)
- **Sample mismatches:**
  - Pair #7: `ok` — expected `true`, got `ok`
  - Pair #11: `ok` — expected `true`, got `ok`
  - Pair #69: `tan(n*2*%pi)` — expected `0`, got `tan((n * (2 * %pi)))`
  - Pair #70: `tan(n*%pi)` — expected `0`, got `tan((n * %pi))`
  - Pair #75: `acot(0.0)` — expected `1.570796326794897`, got `atan((1 / 0))`
  - Pair #79: `carg([1])` — expected `[0]`, got `atan2(0, matrix([1]))`
  - Pair #85: `sin(x1/2)` — expected `sqrt(1-cos(x1))/sqrt(2)`, got `sin((x1 / 2))`
  - Pair #87: `sin(x2/2)` — expected `-sqrt(1-cos(x2))/sqrt(2)`, got `sin((x2 / 2))`
  - Pair #89: `sin(%i*y1/2)` — expected `sqrt(1-cos(%i*y1))/sqrt(2)`, got `sin(((%i * y1) / 2))`
  - Pair #90: `sin(%i*y2/2)` — expected `-sqrt(1-cos(%i*y2))/sqrt(2)`, got `sin(((%i * y2) / 2))`

### `rtest_integrate.mac`
- **Top unsupported:** `expected_parse_error` (213), `fn:expand` (157), `fn:integrate` (125), `fn:diffcheck` (119), `fn:round` (13), `fn:risch` (11), `fn:multthru` (8), `fn:block` (5), `fn:diff` (2), `fn:freeof` (2)
- **Sample mismatches:**
  - Pair #2: `integrate(a^(c*z),z)` — expected `a^(c*z)/(log(a)*c)`, got `integrate((a ^ (c * z)), z)`
  - Pair #4: `integrate(%e^(a*z+b),z)` — expected `%e^(a*z+b)/a`, got `integrate((%e ^ ((a * z) + b)), z)`
  - Pair #5: `integrate(%e^(a*z),z)` — expected `%e^(a*z)/a`, got `integrate((%e ^ (a * z)), z)`
  - Pair #19: `integrate(%e^(a*sqrt(z)),z)` — expected `2*(a*sqrt(z)-1)*%e^(a*sqrt(z))/a^2`, got `integrate((%e ^ (a * sqrt(z))), z)`
  - Pair #22: `integrate(%e^(a*sqrt(z^2)),z)` — expected `%e^(a*z)/a`, got `integrate((%e ^ (a * sqrt((z ^ 2)))), z)`
  - Pair #31: `integrate(z*%e^(a*z),z)` — expected `(a*z-1)*%e^(a*z)/a^2`, got `integrate((z * (%e ^ (a * z))), z)`
  - Pair #32: `integrate(sqrt(z^2)*%e^(a*z),z)` — expected `(a*z-1)*%e^(a*z)/a^2`, got `integrate((sqrt((z ^ 2)) * (%e ^ (a * z))), z)`
  - Pair #33: `integrate(z^2*%e^(a*z),z)` — expected `(a^2*z^2-2*a*z+2)*%e^(a*z)/a^3`, got `integrate(((z ^ 2) * (%e ^ (a * z))), z)`
  - Pair #34: `integrate(z^3*%e^(a*z),z)` — expected `(a^3*z^3-3*a^2*z^2+6*a*z-6)*%e^(a*z)/a^4`, got `integrate(((z ^ 3) * (%e ^ (a * z))), z)`
  - Pair #35: `integrate(z^4*%e^(a*z),z)` — expected `(a^4*z^4-4*a^3*z^3+12*a^2*z^2-24*a*z+24)*%e^(a*z)/a^5`, got `integrate(((z ^ 4) * (%e ^ (a * z))), z)`

### `rtest_limit.mac`
- **Top unsupported:** `cas_none:limit` (104), `fn:limit` (70), `expected_parse_error` (27), `fn:gruntz` (13), `fn:block` (12), `fn:tlimit` (12), `fn:integrate` (2), `fn:newcontext` (2), `fn:remove` (2), `assume_contradiction` (1)
- **Sample mismatches:**
  - Pair #106: `limit(log(-1+x*%i), x, 0, plus)` — expected `%i*%pi`, got `ln((-1))`
  - Pair #107: `limit(log(-1+x*%i), x, 0, minus)` — expected `-%i*%pi`, got `ln((-1))`
  - Pair #183: `limit(x / (x+2^x+cos(x)),x,-inf)` — expected `1`, got `((-inf) * (1 / (((-inf) + exp(((-inf) * ln(2)))) + cos((-...`
  - Pair #193: `reset(%piargs)` — expected `[%piargs]`, got `done`
  - Pair #225: `limit(log(1 - exp(x)), x, 0, plus)` — expected `infinity`, got `minf`
  - Pair #264: `contexts` — expected `[initial,global]`, got `contexts`

### `rtest_taylor.mac`
- **Top unsupported:** `fn:taylor` (58), `cas_none:taylor` (50), `expected_parse_error` (21), `fn:taylorinfo` (9), `expr_too_large` (4), `fn:diff` (4), `fn:trigsimp` (4), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (4), `fn:block` (3), `fn:pade` (3)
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
- **Top unsupported:** `expected_parse_error` (14), `fn:carg` (2), `fn:abs` (1), `fn:conjugate` (1), `fn:imagpart` (1), `fn:realpart` (1), `unsupported:declare` (1)
- **Sample mismatches:**
  - Pair #4: `carg(x)` — expected `0`, got `atan2(0, x)`
  - Pair #5: `carg(-x)` — expected `%pi`, got `atan2(0, (-x))`
  - Pair #6: `carg(%i*x)` — expected `%pi/2`, got `atan2(x, 0)`
  - Pair #7: `carg(-%i*x)` — expected `-%pi/2`, got `atan2((-x), 0)`
  - Pair #32: `carg([inf,-inf,minf,-minf,%i*inf,%i*minf,infinity])` — expected `[0,%pi,%pi,0,%pi/2,-%pi/2,ind]`, got `atan2(0, matrix([inf, (-inf), minf, (-minf), (%i * inf), ...`
  - Pair #35: `carg(a*(x+%i*y))` — expected `atan2(y,x)`, got `atan2((a * y), (a * x))`

### `rtest_sign.mac`
- **Top unsupported:** `expected_parse_error` (137), `fn:block` (31), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (16), `fn:map` (14), `unsupported:declare` (10), `fn:remove` (8), `fn:second` (8), `parse_error:Syntax { message: "Unexpected remaining input", remaining: "b0" }` (8), `unsupported_relation` (7), `fn:killcontext` (5)
- **Sample mismatches:**
  - Pair #2: `sign(minf)` — expected `neg`, got `pnz`
  - Pair #12: `sign(inf)` — expected `pos`, got `pnz`
  - Pair #15: `sign(%phi)` — expected `pos`, got `pnz`
  - Pair #21: `sign(x^2 + x + 42)` — expected `pos`, got `pnz`
  - Pair #24: `sign((sqrt(97) - 1) * x^2 + sqrt(5) + 101)` — expected `pos`, got `pnz`
  - Pair #25: `sign(-x^2 + x - 42)` — expected `neg`, got `pnz`
  - Pair #26: `sign(x^2 - 2 * x + 1)` — expected `pz`, got `pnz`
  - Pair #27: `sign(-x^2 + 2 * x - 1)` — expected `nz`, got `pnz`
  - Pair #29: `sign(x^2 + 2 * x * y + y^2)` — expected `pz`, got `pnz`
  - Pair #30: `sign(x^2 + 2 * x * y + y^2 + 1)` — expected `pos`, got `pnz`

### `rtest_laplace.mac`
- **Top unsupported:** `fn:laplace` (55), `expected_parse_error` (27), `fn:mycompare` (12), `fn:makefact` (5), `fn:remove` (3), `fn:assuming` (2), `fn:block` (1), `fn:map` (1), `fn:newcontext` (1), `parse_error:Syntax { message: "Parsing Failure: ContextError { context: [], cause: None }", remaining: "" }` (1)
- **Sample mismatches:**
  - Pair #111: `contexts` — expected `[initial,global]`, got `contexts`

### `rtestode.mac`
- **Top unsupported:** `cas_none:ode2` (22), `expected_parse_error` (13), `fn:ode2` (7), `fn:ratsimp` (5), `fn:atvalue` (4), `fn:remove` (4), `fn:ic2` (3), `unsupported_relation` (2), `fn:bc2` (1), `fn:ic1` (1)
- **Sample mismatches:**
  - Pair #3: `ode2('diff(y,x),y,x)` — expected `y=%c`, got `(_C1 * exp(((-(0 / 1)) * x)))`
  - Pair #4: `ode2(x^2*'diff(y,x)+3*x*y=sin(x)/x, y, x)` — expected `y = (%c-cos(x))/x^3`, got `((_C1 + ((-cos(x)) / 1)) / (x ^ 3))`
  - Pair #6: `method` — expected `linear`, got `method`
  - Pair #8: `method` — expected `variationofparameters`, got `method`
  - Pair #11: `ode2((3*x^2+4*x+2)=(2*y-1)*'diff(y,x), y, x)` — expected `y^2-y = x^3+2*x^2+2*x+%c`, got `(((-1) + sqrt((((((4 * (x ^ 3)) + (8 * (x ^ 2))) + ((-4) ...`
  - Pair #12: `method` — expected `separable`, got `method`
  - Pair #14: `method` — expected `exact`, got `method`
  - Pair #16: `method` — expected `exact`, got `method`
  - Pair #17: `intfactor` — expected `exp(2*y)/y`, got `intfactor`
  - Pair #19: `method` — expected `exact`, got `method`

### `rtest_algsys.mac`
- **Top unsupported:** `fn:algsys` (39), `fn:block` (17), `fn:ratsimp` (4), `fn:float` (2), `cas_none:float` (1), `fn:freeof` (1), `fn:map` (1)
