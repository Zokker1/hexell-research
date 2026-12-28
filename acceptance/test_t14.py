import unittest,subprocess
from acceptance.proof import observe

class Gate(unittest.TestCase):
    def contracts(self,names):
        files={}
        for name in names:
            cmd=['cargo','test','--locked','-p','hexel-providers','--lib','--','--exact','contracts::'+name,'--nocapture']
            p=subprocess.run(cmd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=900)
            self.assertEqual(p.returncode,0,p.stdout[-1800:])
            self.assertIn(b'1 passed; 0 failed',p.stdout)
            self.assertIn(('contracts::'+name).encode(),p.stdout)
            files[name+'.log']=p.stdout
        observe(self,stimulus=' '.join(names),expected='Each named protocol contract passes',observed='Passed '+', '.join(names),method='cargo test --locked -p hexel-providers --lib -- --exact contracts::<name> --nocapture',files=files)

    def test_matrix(self):
        self.contracts(["ollama","lm_studio","openrouter","mistral","custom","openai","anthropic","gemini","deepseek"])
    def test_tools(self):
        self.contracts(['tools'])
    def test_local(self):
        self.contracts(['local'])
