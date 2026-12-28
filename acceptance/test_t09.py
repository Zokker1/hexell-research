import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_search(self):
        check(self, "hexel-tools")

    def test_read(self):
        check(self, "hexel-tools")

    def test_lineage(self):
        check(self, "hexel-tools")

    def test_retention(self):
        check(self, "hexel-tools")
