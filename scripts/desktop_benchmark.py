import argparse
import os
from pathlib import Path
import subprocess
import time

parser = argparse.ArgumentParser(description="Measure Linux Thermos launch and idle memory on an X11 display.")
parser.add_argument("--binary", type=Path, default=Path("target/release/thermos"))
parser.add_argument("--trials", type=int, default=3)
parser.add_argument("--idle-seconds", type=float, default=2.0)
arguments = parser.parse_args()
if arguments.trials < 1 or arguments.idle_seconds <= 0:
    parser.error("trials and idle duration must be positive")
if not os.environ.get("DISPLAY"):
    parser.error("an X11 display is required, for example xvfb-run -a")


def statistics(pid):
    process = Path(f"/proc/{pid}")
    fields = (process / "stat").read_text().rsplit(")", 1)[1].split()
    ticks = int(fields[11]) + int(fields[12])
    status = dict(line.split(":", 1) for line in (process / "status").read_text().splitlines())
    return ticks, int(status["VmRSS"].split()[0]), int(status["VmHWM"].split()[0])


for trial in range(1, arguments.trials + 1):
    started = time.perf_counter()
    process = subprocess.Popen([str(arguments.binary.resolve())])
    try:
        while True:
            if process.poll() is not None:
                raise RuntimeError(f"Thermos exited with code {process.returncode} before mapping its window")
            matching = subprocess.run(
                ["xdotool", "search", "--onlyvisible", "--all", "--pid", str(process.pid), "--name", "^Thermos"],
                stdout=subprocess.DEVNULL, check=False,
            )
            if matching.returncode == 0:
                break
            if time.perf_counter() - started > 8:
                raise TimeoutError("Thermos did not map its window within eight seconds")
            time.sleep(0.01)
        launch_ms = (time.perf_counter() - started) * 1000
        time.sleep(0.4)
        initial_ticks, _, _ = statistics(process.pid)
        before_idle = time.perf_counter()
        time.sleep(arguments.idle_seconds)
        final_ticks, resident, peak = statistics(process.pid)
        elapsed = time.perf_counter() - before_idle
        idle_cpu = 100 * (final_ticks - initial_ticks) / os.sysconf("SC_CLK_TCK") / elapsed
        print(f"trial={trial},window_map_ms={launch_ms:.1f},idle_rss_kib={resident},peak_rss_kib={peak},idle_cpu_percent={idle_cpu:.2f}")
    finally:
        process.terminate()
        try:
            process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
