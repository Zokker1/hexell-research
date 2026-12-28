import unittest
from acceptance.rust import check


class Gate(unittest.TestCase):
    def test_citation(self):
        check(self, "hexel-tools")

    def test_withdrawn(self):
        check(self, "hexel-tools")

    def test_sources(self):
        check(self, "hexel-tools")
