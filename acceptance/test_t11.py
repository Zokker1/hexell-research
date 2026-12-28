import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_compaction(self):
        check(self, "hexel-engine")

    def test_disk(self):
        check(self, "hexel-engine")

    def test_switch(self):
        check(self, "hexel-engine")
