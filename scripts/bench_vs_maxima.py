#!/usr/bin/env python3
"""Optional side-by-side benchmark runner comparing maxima-rs vs Maxima 5.50.0 (SBCL).

Runs the 6 core Phase F10 benchmark domains when `maxima` is installed on PATH.
"""

from __future__ import annotations

import shutil
import subprocess
import time

BENCHMARKS = [
    ("factor", "factor((x+y+1)^6 - (x-y)^6);"),
    ("integrate", "integrate(x^3 * exp(2*x) * sin(x), x);"),
    ("limit", "limit((sin(x) - x + x^3/6)/x^5, x, 0);"),
    ("taylor", "taylor(tan(x), x, 0, 15);"),
    (
        "bareiss_det_6x6",
        "determinant(genmatrix(lambda([i,j], 1/(i+j-1)), 6, 6));",
    ),
    ("ode2", "ode2('diff(y,x,2) + 4*y = sin(3*x), y, x);"),
]


def bench_maxima(maxima_bin: str, expr: str, repeats: int = 5) -> float:
    script = f"showtime:false$ {expr}\nquit();\n"
    times = []
    for _ in range(repeats):
        t0 = time.perf_counter()
        subprocess.run(
            [maxima_bin, "--very-quiet"],
            input=script,
            text=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
            timeout=30,
        )
        times.append((time.perf_counter() - t0) * 1000.0)
    return min(times)


def main() -> None:
    maxima_bin = shutil.which("maxima")
    if not maxima_bin:
        print("maxima binary not found on PATH; skipping SBCL comparison.")
        print("Run `cargo run --release --bin ...` or `cargo bench` for maxima-rs timings.")
        return

    print(f"Using Maxima binary: {maxima_bin}")
    print(f"{'Benchmark':<20} {'Maxima SBCL (ms)':>18}")
    print("-" * 40)
    for name, expr in BENCHMARKS:
        ms = bench_maxima(maxima_bin, expr)
        print(f"{name:<20} {ms:>18.2f}")


if __name__ == "__main__":
    main()
