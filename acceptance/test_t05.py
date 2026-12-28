import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_reserve(self):
        check(self, "hexel-storage")

    def test_price(self):
        check(self, "hexel-storage")

    def test_resume(self):
        check(self, "hexel-storage")

    def test_late_charge(self):
        check(self, "hexel-storage")

    def test_crash(self):
        check(self, "hexel-storage")
