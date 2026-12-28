import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_policy(self):
        check(self, "hexel-tools")

    def test_registry(self):
        check(self, "hexel-tools")

    def test_injection(self):
        check(self, "hexel-tools")
