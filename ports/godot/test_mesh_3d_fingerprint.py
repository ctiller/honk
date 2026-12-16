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
                    self.assertEqual(compare(scene, ref, rounded, iris), (0, 0, 0, 1))


if __name__ == "__main__":
    unittest.main()
