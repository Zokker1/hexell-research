import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_parallel(self):
        check(self, "hexel-engine")

    def test_isolation(self):
        check(self, "hexel-engine")

    def test_dag(self):
        check(self, "hexel-engine")

    def test_fairness(self):
        check(self, "hexel-engine")
