import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_deadline(self):
        check(self, "hexel-engine")

    def test_cancel(self):
        check(self, "hexel-engine")

    def test_steer(self):
        check(self, "hexel-engine")

    def test_pause(self):
        check(self, "hexel-engine")

    def test_priority(self):
        check(self, "hexel-engine")
