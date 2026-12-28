import unittest
from acceptance.rust import check


class Gate(unittest.TestCase):
    def test_statistics(self):
        check(self, "hexel-tools")

    def test_market(self):
        check(self, "hexel-tools")

    def test_connectors(self):
        check(self, "hexel-tools")
