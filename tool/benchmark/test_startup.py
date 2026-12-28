"""Wayland frame detection for the shared startup benchmark."""

import unittest

from startup import Trace


class TraceTest(unittest.TestCase):
    def setUp(self):
        self.trace = Trace("overlay")

    def feed(self, *messages):
        for message in messages:
            self.trace.feed(f"[00:00:01.500000] {message}")

    def test_async_buffers_are_matched_to_the_request_and_final_size(self):
        self.feed(
            "wl_compositor#1.create_surface(new id wl_surface#2)",
            "wl_compositor#1.create_surface(new id wl_surface#3)",
            'zwlr_layer_shell_v1#4.get_layer_surface(new id zwlr_layer_surface_v1#5, wl_surface#2, wl_output#6, 3, "overlay")',
            "zwlr_layer_surface_v1#5.configure(1, 1600, 1000)",
            "wl_subcompositor#7.get_subsurface(new id wl_subsurface#8, wl_surface#3, wl_surface#2)",
            "wl_surface#3.set_buffer_scale(2)",
            "wl_surface#2.attach(wl_buffer#9, 0, 0)",
            "wl_surface#2.commit()",
            " -> zwp_linux_buffer_params_v1#10.create(400, 400, 875713089, 0)",
            " -> zwp_linux_buffer_params_v1#11.create(3200, 2000, 875713089, 0)",
            "zwp_linux_buffer_params_v1#11.created(new id wl_buffer#4278190081)",
            "zwp_linux_buffer_params_v1#11.destroy()",
            "zwp_linux_buffer_params_v1#10.created(new id wl_buffer#4278190080)",
            "wl_surface#3.attach(wl_buffer#4278190080, 0, 0)",
            "wl_surface#3.commit()",
        )
        self.assertIsNone(self.trace.layers[0]["shown"])
        self.feed("wl_surface#3.attach(wl_buffer#4278190081, 0, 0)", "wl_surface#3.commit()")
        self.assertEqual(self.trace.layers[0]["shown"], 1.5)

    def test_failed_allocation_does_not_leave_stale_dimensions(self):
        self.feed(
            "zwp_linux_buffer_params_v1#10.create(400, 400, 875713089, 0)",
            "zwp_linux_buffer_params_v1#10.failed()",
            "zwp_linux_buffer_params_v1#10.create_immed(new id wl_buffer#9, 600, 500, 875713089, 0)",
        )
        self.assertFalse(self.trace.pending_buffers)
        self.assertEqual(self.trace.buffers["9"], (600, 500))

    def test_direct_layer_requires_a_new_full_size_dmabuf_at_final_scale(self):
        self.trace = Trace("overlay", direct_layer=True)
        self.feed(
            "wl_compositor#1.create_surface(new id wl_surface#2)",
            'zwlr_layer_shell_v1#4.get_layer_surface(new id zwlr_layer_surface_v1#5, wl_surface#2, wl_output#6, 3, "overlay")',
            "wp_fractional_scale_manager_v1#7.get_fractional_scale(new id wp_fractional_scale_v1#8, wl_surface#2)",
            "wp_viewporter#9.get_viewport(new id wp_viewport#10, wl_surface#2)",
            "zwlr_layer_surface_v1#5.configure(1, 1600, 1000)",
            "wl_surface#2.commit()",
            "wp_fractional_scale_v1#8.preferred_scale(192)",
            "wp_viewport#10.set_destination(1600, 1000)",
            "zwp_linux_buffer_params_v1#11.create_immed(new id wl_buffer#12, 1600, 1000, 875713089, 0)",
            "wl_surface#2.attach(wl_buffer#12, 0, 0)",
            "wl_surface#2.commit()",
            "wp_viewport#10.set_destination(800, 500)",
            "zwp_linux_buffer_params_v1#13.create_immed(new id wl_buffer#14, 2560, 1600, 875713089, 0)",
            "wl_surface#2.attach(wl_buffer#14, 0, 0)",
            "wl_surface#2.commit()",
            "wp_viewport#10.set_destination(1600, 1000)",
            "wl_surface#2.commit()",
        )
        self.assertIsNone(self.trace.layers[0]["shown"])
        self.feed("wl_surface#2.attach(wl_buffer#14, 0, 0)", "wl_surface#2.commit()")
        self.assertEqual(self.trace.layers[0]["shown"], 1.5)
