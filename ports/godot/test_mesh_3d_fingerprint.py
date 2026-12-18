"""Mutation tests for the mobile highlight comparison."""
import unittest

if __package__:
    from .mesh_3d_fingerprint import SIZE, compare
else:
    from mesh_3d_fingerprint import SIZE, compare


class HighlightTest(unittest.TestCase):
    def test_saturation_mask(self):
        scene = ["material-mirror-edge"]
        for iris, count in ((True, 1068), (False, 1074)):
            ref = b"\xff" * (4 * count) + bytes((141, 141, 141, 255)) * (SIZE // 4 - count)
            for channel in range(3):
                with self.subTest(iris=iris, channel=channel):
                    dim = bytearray(ref)
                    dim[channel:4 * count:4] = b"\xfe" * count
                    with self.assertRaises(AssertionError):
                        compare(scene, ref, dim, iris)
                    with self.assertRaises(AssertionError):
                        compare(scene, dim, ref, iris)
                    # Moving the highlight preserves its count but changes its shape.
                    left = bytearray(ref)
                    left[4 + channel] = 254
                    right = left.copy()
                    right[channel], right[4 + channel] = 254, 255
                    with self.assertRaises(AssertionError):
                        compare(scene, left, right, iris)
                    rounded = bytearray(ref)
                    rounded[4 * count + channel] = 140
                    self.assertEqual(compare(scene, ref, rounded, iris), (0, 0, 1, 0, 0, 0, 0, 0, 0))

    def test_detail_limits(self):
        ref = bytes((100, 100, 100, 255)) * (SIZE // 4)
        step = bytes((101, 101, 101, 255))
        allowed = step * 6 + ref[24:]
        scene = ["detail-seam"]
        self.assertEqual(compare(scene, ref, allowed, True), (0, 0, 0, 0, 0, 6, 0, 0, 0))
        for damaged in (step * 7 + ref[28:], bytes((101, 100, 100, 255)) + ref[4:],
                        bytes((102, 102, 102, 255)) + ref[4:], bytes((100, 100, 100, 254)) + ref[4:]):
            with self.assertRaises(AssertionError):
                compare(scene, ref, damaged, True)
        with self.assertRaises(AssertionError):
            compare(scene, ref, allowed, False)
        with self.assertRaises(AssertionError):
            compare(["detail-gloss"], ref, allowed, True)

    def test_rear_highlight(self):
        dark = bytes((0, 0, 0, 255)) * (SIZE // 4)
        first = bytes((6, 6, 6, 255))
        scene = ["diffuse-rear-ggx"]
        self.assertEqual(compare(scene, dark, first + dark[4:], False)[-3], 1)
        for iris in (False, True):
            for label in ("rear-ggx", "rear-shared", "depth-rear-base-1"):
                for pixel in (b"\xff" * 4, bytes((0, 0, 0, 254)), first * 2):
                    with self.assertRaises(AssertionError):
                        compare(["diffuse-" + label], dark, pixel + dark[len(pixel):], iris)
        with self.assertRaises(AssertionError):
            compare(scene, dark, first + dark[4:], True)
        with self.assertRaises(AssertionError):
            compare(["diffuse-depth-rear-base-1"], dark, first + dark[4:], False)

    def test_rim_steps(self):
        ref = bytes((0, 0, 0, 255)) * (SIZE // 4)
        step = bytes((6, 6, 6, 255))
        scene = ["diffuse-rim-low"]
        self.assertEqual(compare(scene, ref, step + ref[4:], True)[-3], 1)
        for damaged in (step * 2 + ref[8:], bytes((0, 0, 0, 254)) + ref[4:],
                        bytes((6, 0, 0, 255)) + ref[4:], bytes((5, 5, 5, 255)) + ref[4:]):
            with self.assertRaises(AssertionError):
                compare(scene, ref, damaged, True)
        with self.assertRaises(AssertionError):
            compare(scene, ref, step + ref[4:], False)
        with self.assertRaises(AssertionError):
            compare(["diffuse-back-grid"], ref, step + ref[4:], True)

    def test_environment_limits(self):
        ref = bytes((191, 191, 191, 255)) * (SIZE // 4)
        step = bytes((190, 190, 190, 255))
        for iris, limit in ((False, 25), (True, 38)):
            allowed = step * limit + ref[4 * limit:]
            self.assertEqual(compare(["env-gloss"], ref, allowed, iris)[-1], limit)
            for label in ("gloss", "sphere", "alpha-color", "solid-color", "opt-out"):
                for pixel in (bytes((192, 191, 191, 255)), bytes((193, 193, 193, 255)),
                              bytes((191, 191, 191, 254)), step * (limit + 1)):
                    with self.assertRaises(AssertionError):
                        compare(["env-" + label], ref, pixel + ref[len(pixel):], iris)
                if label != "gloss":
                    with self.assertRaises(AssertionError):
                        compare(["env-" + label], ref, step + ref[4:], iris)
            for v in (0, 177, 240, 254):
                before = bytes((v, v, v, 255)) + ref[4:]
                after = bytes((v + 1, v + 1, v + 1, 255)) + ref[4:]
                with self.assertRaises(AssertionError):
                    compare(["env-gloss"], before, after, iris)

    def test_coat_steps(self):
        def change(label, iris, before, after, count=1):
            ref = bytes((before, before, before, 255)) * (SIZE // 4)
            pixel = bytes((after, after, after, 255)) if isinstance(after, int) else bytes(after)
            return compare(["coat-" + label], ref, pixel * count + ref[4 * count:], iris)[-2]

        self.assertEqual(change("default", True, 22, 25, 16), 16)
        self.assertEqual(change("rg", False, 6, 0), 1)
        self.assertEqual(change("spec-0-1", True, 254, 255, 2), 2)
        for args in (("default", True, 22, 25, 17), ("default", False, 22, 25),
                     ("default", True, 22, 23), ("default", True, 6, 18),
                     ("default", False, 99, 100, 23), ("default", False, 99, (99, 99, 99, 254)),
                     ("default", False, 99, (99, 99, 100, 255)), ("disabled", True, 99, 100),
                     ("rg", True, 6, 0), ("rg", False, 0, 6), ("rg", False, 6, 0, 2),
                     ("spec-0-1", True, 254, 255, 3), ("spec-0-1", True, 255, 254),
                     ("red", True, 99, 100), ("tinted", True, 95, 97)):
            with self.subTest(args=args), self.assertRaises(AssertionError):
                change(*args)


if __name__ == "__main__":
    unittest.main()
