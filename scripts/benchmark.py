import argparse
import os
from pathlib import Path
import subprocess
import time

parser = argparse.ArgumentParser(description="Run the Thermos analytical experiment and release-mode performance trials.")
parser.add_argument("--iterations", type=int, default=100_000)
parser.add_argument("--trials", type=int, default=5)
parser.add_argument("--skip-build", action="store_true")
arguments = parser.parse_args()
if min(arguments.iterations, arguments.trials) < 1:
    parser.error("iterations and trials must be positive")
root = Path(__file__).resolve().parents[1]
if not arguments.skip_build:
    subprocess.run(["cargo", "build", "--locked", "--release", "--bin", "thermos-experiment"], cwd=root, check=True)
executable = str(root / "target" / "release" / ("thermos-experiment.exe" if os.name == "nt" else "thermos-experiment"))
subprocess.run([executable], check=True)
for trial in range(1, arguments.trials + 1):
    print(f"trial={trial}", flush=True)
    started = time.perf_counter()
    subprocess.run([executable, "benchmark", str(arguments.iterations)], check=True)
    print(f"end_to_end_seconds={time.perf_counter() - started:.6f}", flush=True)
