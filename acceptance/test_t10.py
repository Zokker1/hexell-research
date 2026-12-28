import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_premature(self):
        check(self, "hexel-engine")

    def test_easy(self):
        check(self, "hexel-engine")

    def test_conflict(self):
        check(self, "hexel-engine")

    def test_unsupported(self):
        check(self, "hexel-engine")
