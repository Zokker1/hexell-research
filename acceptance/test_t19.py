import unittest
from acceptance.rust import check


class Gate(unittest.TestCase):
    def test_replay(self):
        check(self, "hexel-experiments")

    def test_math(self):
        check(self, "hexel-experiments")

    def test_artifacts(self):
        check(self, "hexel-experiments")
