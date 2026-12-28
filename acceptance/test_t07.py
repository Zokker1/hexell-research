import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_wire(self):
        check(self, "hexel-providers")

    def test_errors(self):
        check(self, "hexel-providers")

    def test_credentials(self):
        check(self, "hexel-providers")

    def test_stream_cancel(self):
        check(self, "hexel-providers")
