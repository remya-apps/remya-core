from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tool/benchmark"))
from residency import process_tree
from result import build_result
from startup import Trace

# One layer: a shared-memory background, a stale 400 px Flutter buffer, then real content.
LOG = """\
[08:00:00.100000] {Default Queue}  -> wl_compositor#5.create_surface(new id wl_surface#10)
[08:00:00.100000] {Default Queue}  -> wl_compositor#5.create_surface(new id wl_surface#11)
[08:00:00.100000] {Default Queue}  -> wl_compositor#5.create_surface(new id wl_surface#12)
[08:00:00.100000] {Default Queue}  -> wl_subcompositor#6.get_subsurface(new id wl_subsurface#20, wl_surface#11, wl_surface#10)
[08:00:00.100000] {Default Queue}  -> wl_subcompositor#6.get_subsurface(new id wl_subsurface#21, wl_surface#12, wl_surface#10)
[08:00:00.100000] {Default Queue}  -> zwlr_layer_shell_v1#7.get_layer_surface(new id zwlr_layer_surface_v1#30, wl_surface#10, wl_output#8, 3, "app")
[08:00:00.150000] {Default Queue} zwlr_layer_surface_v1#30.configure(1, 1600, 1000)
[08:00:00.160000] {Default Queue}  -> wl_surface#11.set_buffer_scale(2)
[08:00:00.200000] {Default Queue}  -> wl_shm_pool#9.create_buffer(new id wl_buffer#40, 0, 1600, 1000, 6400, 0)
[08:00:00.200000] {Default Queue}  -> wl_surface#12.attach(wl_buffer#40, 0, 0)
[08:00:00.200000] {Default Queue}  -> wl_surface#12.commit()
[08:00:00.300000] {mesa egl surface queue}  -> zwp_linux_buffer_params_v1#50.create_immed(new id wl_buffer#41, 400, 400, 875713089, 0)
[08:00:00.300000] {mesa egl surface queue}  -> wl_surface#11.attach(wl_buffer#41, 0, 0)
[08:00:00.300000] {mesa egl surface queue}  -> wl_surface#11.commit()
"""
MAP = """\
[08:00:00.450000] {Default Queue}  -> wl_surface#10.attach(wl_buffer#40, 0, 0)
[08:00:00.450000] {Default Queue}  -> wl_surface#10.commit()
"""
CONTENT = """\
[08:00:00.400000] {mesa egl surface queue}  -> zwp_linux_buffer_params_v1#51.create_immed(new id wl_buffer#42, 3200, 2000, 875713089, 0)
[08:00:00.400000] {mesa egl surface queue}  -> wl_surface#11.attach(wl_buffer#42, 0, 0)
[08:00:00.400000] {mesa egl surface queue}  -> wl_surface#11.commit()
"""


class TraceTest(unittest.TestCase):
    def test_needs_a_mapped_parent_and_flutter_content_at_the_configured_size(self):
        for first, second, shown in ((CONTENT, MAP, 0.45), (MAP, CONTENT, 0.4)):
            trace = Trace("app")
            for line in (LOG + first).splitlines():
                trace.feed(line)
            self.assertIsNone(trace.layers[0]["shown"])
            for line in second.splitlines():
                trace.feed(line)
            self.assertAlmostEqual(trace.layers[0]["shown"], 8 * 3600 + shown)

    def test_ignores_other_layers(self):
        trace = Trace("other")
        for line in (LOG + CONTENT + MAP).splitlines():
            trace.feed(line)
        self.assertEqual(trace.layers, [])


class ResidencyTest(unittest.TestCase):
    def test_excludes_processes_detached_from_the_main_process(self):
        # 40 was daemonized into the same cgroup and now belongs to systemd (1).
        self.assertEqual(process_tree(10, {10: 1, 20: 10, 30: 20, 40: 1}), {10, 20, 30})


class ResultTest(unittest.TestCase):
    def build(self, value):
        metrics = [{"name": "memory", "unit": "MiB", "value": value}]
        return build_result("1.0.0", {"displays": 3}, metrics, {"memory": 100}, "{memory} MiB on {displays} displays")

    def test_limits_decide_the_result(self):
        self.assertTrue(self.build(100)["passed"])
        self.assertFalse(self.build(101)["passed"])
        self.assertEqual(self.build(100)["summary"], "100 MiB on 3 displays")


if __name__ == "__main__":
    unittest.main()
