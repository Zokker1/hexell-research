import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_long_run(self):
        check(self, "hexel-core")

    def test_malformed(self):
        check(self, "hexel-core")

    def test_stalled(self):
        check(self, "hexel-core")
