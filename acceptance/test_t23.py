import unittest
from acceptance.rust import check


class Gate(unittest.TestCase):
    def test_paired(self):
        check(self, "hexel-engine")

    def test_duration(self):
        check(self, "hexel-engine")

    def test_negative(self):
        check(self, "hexel-engine")

    def test_blind(self):
        check(self, "hexel-engine")
