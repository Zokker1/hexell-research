import unittest
from acceptance.rust import check

class Gate(unittest.TestCase):
    def test_reopen(self):
        check(self, "hexel-storage")

    def test_rollback(self):
        check(self, "hexel-storage")

    def test_duplicates(self):
        check(self, "hexel-storage")

    def test_migration(self):
        check(self, "hexel-storage")
