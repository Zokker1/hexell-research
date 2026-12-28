import subprocess
import unittest
from acceptance.proof import observe


class Gate(unittest.TestCase):
    def verify(self, test_name, expected):
        cmd = [
            "cargo",
            "test",
            "--locked",
            "-p",
            "hexel-compute",
            "--test",
            "compute",
            "--",
            "--exact",
            test_name,
            "--nocapture",
        ]
        r = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
        self.assertEqual(r.returncode, 0, r.stdout[-2000:].decode("utf8", "replace"))
        self.assertIn(b"1 passed; 0 failed", r.stdout)
        self.assertIn(test_name.encode(), r.stdout)
        observe(
            self,
            stimulus=test_name,
            expected=expected,
            observed=r.stdout.decode("utf8", "replace")[-1200:],
            method=" ".join(cmd),
            files={"compute.log": r.stdout},
        )

    def test_deny(self):
        self.verify("deny", "sandbox blocks network, host secret read, env leak, and writes outside output")

    def test_kill(self):
        self.verify("kill", "cancel and resource limits kill entire process tree; missing isolation blocks start")

    def test_run(self):
        self.verify("run", "real sandboxed Python computation yields only allowed artifacts and isolation proof")
